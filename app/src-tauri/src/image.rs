//! SSD Cloner image format (`.scimg`) — our own open container:
//!
//! `MAGIC(8) | header_len u32 LE | header JSON | data section`
//!
//! The header lists every entry (file or raw device) with its SHA-256 and a
//! chunk table (offset/stored-size/plain-size per ≤1 MiB chunk). Chunks are
//! optionally zlib-compressed and/or AES-256-GCM encrypted (PBKDF2 key from
//! the user's password, per-image salt, per-chunk random nonce). Images can
//! be split into `.part001…` pieces of a chosen size; any part (or the single
//! file) opens the whole logical image. Verify = decrypt/decompress + hash
//! every chunk. Restore streams chunks back to files or raw devices.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::crypto;
use crate::clone_engine::source_size;

pub const MAGIC: &[u8; 8] = b"SSDCLNR1";
pub const CHUNK_SIZE: usize = 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChunkInfo {
    pub offset: u64, // from start of data section
    pub stored: u64,
    pub plain: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageEntry {
    pub path: String,
    pub kind: String, // "file" | "raw"
    pub size: u64,
    pub sha256: String,
    pub mtime_ms: i64,
    pub chunks: Vec<ChunkInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageHeader {
    pub version: u32,
    pub app: String,
    pub created_ms: i64,
    pub compression: String, // "none" | "fast" | "standard" | "maximum"
    pub encrypted: bool,
    pub salt_hex: Option<String>,
    pub entries: Vec<ImageEntry>,
    /// Base image this incremental/differential image chains onto (path as given at creation).
    #[serde(default)]
    pub base: Option<String>,
    /// True when this image only holds changes relative to `base`.
    #[serde(default)]
    pub incremental: bool,
    /// File entries present in the base but deleted at this point in the chain.
    #[serde(default)]
    pub deleted: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateImageRequest {
    pub sources: Vec<String>,
    pub raw_sources: Vec<String>,
    pub dest: String,
    pub compression: String,
    pub password: Option<String>,
    pub split_mb: u64,
    /// "full" (default) | "incremental" | "differential"
    #[serde(default)]
    pub mode: String,
    /// Base image path (required for incremental/differential). Chain members
    /// should share the same password so one password unlocks the whole chain.
    #[serde(default)]
    pub base_image: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageSummary {
    pub image_path: String,
    pub parts: Vec<String>,
    pub entries: usize,
    pub bytes_plain: u64,
    pub bytes_stored: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageVerifyReport {
    pub entries: usize,
    pub ok_entries: usize,
    pub failed_entries: Vec<String>,
    pub bytes_checked: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractSummary {
    pub written: usize,
    pub skipped_existing: usize,
    pub bytes_written: u64,
    /// Files removed at the target by incremental-chain deletions.
    #[serde(default)]
    pub deleted: usize,
}

fn compression_level(name: &str) -> Result<Option<u32>, String> {
    match name {
        "none" => Ok(None),
        "fast" => Ok(Some(1)),
        "standard" => Ok(Some(6)),
        "maximum" => Ok(Some(9)),
        other => Err(format!("Unknown compression level '{other}' (expected none/fast/standard/maximum).")),
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 {
        return Err("Corrupt image salt.".to_string());
    }
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).map_err(|_| "Corrupt image salt.".to_string()))
        .collect()
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn mtime_ms(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn walk_files(path: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Cannot stat {}: {e}", path.display()))?;
    if meta.is_file() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    if meta.is_dir() {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(path)
            .map_err(|e| format!("Cannot read {}: {e}", path.display()))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| !p.is_symlink())
            .collect();
        entries.sort();
        for e in entries {
            walk_files(&e, out)?;
        }
    }
    Ok(())
}

fn read_plain_chunk<R: Read>(reader: &mut R) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; CHUNK_SIZE];
    let mut filled = 0usize;
    while filled < CHUNK_SIZE {
        let n = reader.read(&mut buf[filled..]).map_err(|e| format!("Read error: {e}"))?;
        if n == 0 {
            break;
        }
        filled += n;
    }
    buf.truncate(filled);
    Ok(buf)
}

fn transform_chunk(plain: &[u8], level: Option<u32>, key: Option<&[u8; 32]>) -> Result<Vec<u8>, String> {
    let mut data: Vec<u8> = plain.to_vec();
    if let Some(l) = level {
        let mut enc = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::new(l));
        enc.write_all(&data).map_err(|e| e.to_string())?;
        data = enc.finish().map_err(|e| e.to_string())?;
    }
    if let Some(k) = key {
        let mut nonce = [0u8; 12];
        use rand::RngCore;
        rand::thread_rng().fill_bytes(&mut nonce);
        data = crypto::encrypt_blob(k, &nonce, &data)?;
    }
    Ok(data)
}

fn untransform_chunk(stored: &[u8], level: Option<u32>, key: Option<&[u8; 32]>) -> Result<Vec<u8>, String> {
    let mut data: Vec<u8> = stored.to_vec();
    if let Some(k) = key {
        data = crypto::decrypt_blob(k, &data)?;
    }
    if level.is_some() {
        let mut dec = flate2::read::ZlibDecoder::new(&data[..]);
        let mut out = Vec::new();
        dec.read_to_end(&mut out).map_err(|e| format!("Decompression failed (corrupt image?): {e}"))?;
        data = out;
    }
    Ok(data)
}

/// Resolve an image path to its ordered part files (single file or .partNNN set).
pub fn detect_parts(path: &str) -> Vec<PathBuf> {
    if let Some(idx) = path.rfind(".part") {
        let prefix = &path[..idx];
        let first = format!("{prefix}.part001");
        if Path::new(&first).exists() {
            let mut parts = Vec::new();
            let mut i = 1u32;
            loop {
                let p = format!("{prefix}.part{i:03}");
                if Path::new(&p).exists() {
                    parts.push(PathBuf::from(p));
                    i += 1;
                } else {
                    break;
                }
            }
            return parts;
        }
    }
    vec![PathBuf::from(path)]
}

fn read_range(parts: &[PathBuf], data_start: u64, offset: u64, len: usize) -> Result<Vec<u8>, String> {
    let absolute = data_start + offset;
    let mut out: Vec<u8> = Vec::with_capacity(len);
    let mut part_begin: u64 = 0;
    for part in parts {
        let part_len = std::fs::metadata(part).map_err(|e| format!("Cannot stat {}: {e}", part.display()))?.len();
        let part_end = part_begin + part_len;
        let pos = absolute + out.len() as u64; // advancing read position (spans parts)
        if pos >= part_begin && pos < part_end && (out.len() as u64) < len as u64 {
            let within = pos - part_begin;
            let can_read = (part_end - part_begin - within).min(len as u64 - out.len() as u64) as usize;
            let mut f = std::fs::File::open(part).map_err(|e| format!("Cannot open {}: {e}", part.display()))?;
            f.seek(SeekFrom::Start(within)).map_err(|e| e.to_string())?;
            let before = out.len();
            out.resize(before + can_read, 0);
            f.read_exact(&mut out[before..]).map_err(|e| format!("Cannot read {}: {e}", part.display()))?;
        }
        part_begin = part_end;
        if out.len() >= len {
            break;
        }
    }
    if out.len() != len {
        return Err("Image is truncated (missing part files?)".to_string());
    }
    Ok(out)
}

pub struct OpenedImage {
    pub header: ImageHeader,
    pub parts: Vec<PathBuf>,
    pub data_start: u64,
}

pub fn open_image(path: &str) -> Result<OpenedImage, String> {
    let parts = detect_parts(path);
    // Read magic + header length from (possibly multiple) parts logically.
    let head = read_range(&parts, 0, 0, 12)?;
    if &head[0..8] != MAGIC {
        return Err("Not an SSD Cloner image (bad magic).".to_string());
    }
    let header_len = u32::from_le_bytes([head[8], head[9], head[10], head[11]]) as usize;
    let header_bytes = read_range(&parts, 0, 12, header_len)?;
    let header: ImageHeader = serde_json::from_slice(&header_bytes)
        .map_err(|e| format!("Corrupt image header: {e}"))?;
    Ok(OpenedImage { header, parts, data_start: 12 + header_len as u64 })
}

/// Open an image plus its whole base chain: [this image, base, base's base, …].
pub fn open_chain(path: &str) -> Result<Vec<OpenedImage>, String> {
    let mut chain = Vec::new();
    let mut current = path.to_string();
    for _ in 0..32 {
        let opened = open_image(&current)?;
        let base = opened.header.base.clone();
        let first_part = opened.parts.first().cloned().unwrap_or_else(|| PathBuf::from(&current));
        chain.push(opened);
        let Some(base_ref) = base else { break };
        // Resolve relative base paths next to the current image first.
        let as_is = PathBuf::from(&base_ref);
        if as_is.exists() {
            current = base_ref;
        } else if let Some(dir) = first_part.parent() {
            current = dir.join(&base_ref).to_string_lossy().to_string();
        } else {
            current = base_ref;
        }
    }
    Ok(chain)
}

/// Merge chain entries oldest→newest: newer layers override same-path older
/// entries; layer deletions remove paths (a later re-add clears the deletion).
/// Returns (layer_index, entry) pairs sorted by path, plus the deleted path set.
pub fn merged_entries(chain: &[OpenedImage]) -> (Vec<(usize, ImageEntry)>, Vec<String>) {
    let mut map: std::collections::BTreeMap<String, (usize, ImageEntry)> = std::collections::BTreeMap::new();
    let mut deleted: Vec<String> = Vec::new();
    for layer_idx in (0..chain.len()).rev() {
        let header = &chain[layer_idx].header;
        for d in &header.deleted {
            map.remove(d);
            if !deleted.contains(d) {
                deleted.push(d.clone());
            }
        }
        for entry in &header.entries {
            deleted.retain(|d| d != &entry.path);
            map.insert(entry.path.clone(), (layer_idx, entry.clone()));
        }
    }
    (map.into_values().collect(), deleted)
}

/// Merged listing of a whole chain (newest wins), for browse/list UIs.
pub fn list_image_chain(path: &str) -> Result<ImageHeader, String> {
    let chain = open_chain(path)?;
    let (merged, deleted) = merged_entries(&chain);
    let mut header = chain[0].header.clone();
    header.entries = merged.into_iter().map(|(_, e)| e).collect();
    header.deleted = deleted;
    // Entries live in different layers; callers needing bytes must use the
    // chain-aware verify/extract functions in this module.
    Ok(header)
}

fn image_key(header: &ImageHeader, password: Option<&str>) -> Result<Option<[u8; 32]>, String> {
    if !header.encrypted {
        return Ok(None);
    }
    let pw = password.filter(|p| !p.is_empty()).ok_or_else(|| "This image is encrypted — enter its password.".to_string())?;
    let salt_hex = header.salt_hex.clone().ok_or_else(|| "Corrupt image: missing salt.".to_string())?;
    let salt = hex_decode(&salt_hex)?;
    Ok(Some(crypto::derive_key(pw, &salt)))
}

fn entry_plain_chunks(img: &OpenedImage, entry: &ImageEntry, key: Option<&[u8; 32]>) -> Result<Vec<Vec<u8>>, String> {
    let level = compression_level(&img.header.compression)?;
    let mut chunks = Vec::with_capacity(entry.chunks.len());
    for c in &entry.chunks {
        let stored = read_range(&img.parts, img.data_start, c.offset, c.stored as usize)?;
        let plain = untransform_chunk(&stored, level, key)?;
        if plain.len() as u64 != c.plain {
            return Err(format!("Chunk size mismatch in entry {}", entry.path));
        }
        chunks.push(plain);
    }
    Ok(chunks)
}

pub fn create_image(req: CreateImageRequest) -> Result<ImageSummary, String> {
    let level = compression_level(&req.compression)?;
    let dest = PathBuf::from(&req.dest);
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
        }
    }
    let password = req.password.clone().filter(|p| !p.is_empty());
    let (key, salt_hex) = match &password {
        Some(pw) => {
            let mut salt = [0u8; 16];
            use rand::RngCore;
            rand::thread_rng().fill_bytes(&mut salt);
            (Some(crypto::derive_key(pw, &salt)), Some(hex_encode(&salt)))
        }
        None => (None, None),
    };

    // Gather inputs: (entry_path, kind, source_path)
    let mut inputs: Vec<(String, String, PathBuf)> = Vec::new();
    for src in &req.sources {
        let source = PathBuf::from(src);
        let leaf = source.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "backup".into());
        let mut files = Vec::new();
        walk_files(&source, &mut files)?;
        for f in files {
            let entry_path = if source.is_file() {
                leaf.clone()
            } else {
                let inside = f.strip_prefix(&source).unwrap_or(&f);
                format!("{}/{}", leaf, inside.to_string_lossy().replace('\\', "/"))
            };
            inputs.push((entry_path, "file".to_string(), f));
        }
    }
    for raw in &req.raw_sources {
        inputs.push((raw.clone(), "raw".to_string(), PathBuf::from(raw)));
    }

    // Incremental/differential: keep only files changed vs the base chain,
    // and record base files that no longer exist as deletions.
    // Raw device entries always stay (a raw snapshot is inherently full).
    let mode_lower = req.mode.to_lowercase();
    let incremental = mode_lower == "incremental" || mode_lower == "differential";
    let (mut header_base, mut header_deleted): (Option<String>, Vec<String>) = (None, Vec::new());
    if incremental {
        let base_path = req.base_image.clone().unwrap_or_default();
        if base_path.is_empty() {
            return Err(format!("{mode_lower} image backup requires a base image (--base / base image field)."));
        }
        header_base = Some(base_path.clone());
        let chain = open_chain(&base_path)?;
        let (merged, _) = merged_entries(&chain);
        let base_map: std::collections::HashMap<String, ImageEntry> =
            merged.into_iter().map(|(_, e)| (e.path.clone(), e)).collect();
        let current_paths: Vec<String> = inputs.iter().map(|(p, _, _)| p.clone()).collect();
        inputs.retain(|(entry_path, kind, source_path)| {
            if kind == "raw" {
                return true;
            }
            match base_map.get(entry_path) {
                None => true,
                Some(prev) => {
                    let meta_len = std::fs::metadata(source_path).map(|m| m.len()).unwrap_or(0);
                    prev.size != meta_len || prev.mtime_ms != mtime_ms(source_path)
                }
            }
        });
        header_deleted = base_map
            .values()
            .filter(|e| e.kind == "file" && !current_paths.contains(&e.path))
            .map(|e| e.path.clone())
            .collect();
    }
    if inputs.is_empty() && !incremental {
        return Err("Nothing to back up: no source files or disks selected.".to_string());
    }

    // Pass 1: stream every source through transform into a temp data file,
    // recording hashes, sizes and chunk offsets.
    let tmp_data = dest.with_extension("scimg-data.tmp");
    let mut tmp = std::fs::File::create(&tmp_data)
        .map_err(|e| format!("Cannot create temp data file {}: {e}", tmp_data.display()))?;
    let mut entries: Vec<ImageEntry> = Vec::new();
    let mut offset: u64 = 0;
    let (mut total_plain, mut total_stored) = (0u64, 0u64);
    for (entry_path, kind, source_path) in &inputs {
        let mut reader = std::fs::File::open(source_path)
            .map_err(|e| format!("Cannot open {}: {e}", source_path.display()))?;
        let size = if kind == "raw" {
            source_size(&source_path.to_string_lossy()).unwrap_or(0)
        } else {
            std::fs::metadata(source_path).map(|m| m.len()).unwrap_or(0)
        };
        let mut hasher = Sha256::new();
        let mut chunks = Vec::new();
        let mut entry_plain: u64 = 0;
        loop {
            let plain = read_plain_chunk(&mut reader)?;
            if plain.is_empty() {
                break;
            }
            hasher.update(&plain);
            let stored = transform_chunk(&plain, level, key.as_ref())?;
            tmp.write_all(&stored).map_err(|e| format!("Cannot write image data: {e}"))?;
            chunks.push(ChunkInfo { offset, stored: stored.len() as u64, plain: plain.len() as u64 });
            offset += stored.len() as u64;
            entry_plain += plain.len() as u64;
            total_stored += stored.len() as u64;
        }
        total_plain += entry_plain;
        entries.push(ImageEntry {
            path: entry_path.clone(),
            kind: kind.clone(),
            size: if kind == "raw" && size > 0 { size } else { entry_plain },
            sha256: hex_encode(&hasher.finalize()),
            mtime_ms: mtime_ms(source_path),
            chunks,
        });
    }
    drop(tmp);

    let header = ImageHeader {
        version: 1,
        app: "SSD Cloner by Don PELY".to_string(),
        created_ms: now_ms(),
        compression: req.compression.clone(),
        encrypted: key.is_some(),
        salt_hex,
        entries,
        base: header_base,
        incremental,
        deleted: header_deleted,
    };
    let header_bytes = serde_json::to_vec(&header).map_err(|e| e.to_string())?;

    let mut out = std::fs::File::create(&dest)
        .map_err(|e| format!("Cannot create image {}: {e}", dest.display()))?;
    out.write_all(MAGIC).map_err(|e| e.to_string())?;
    out.write_all(&(header_bytes.len() as u32).to_le_bytes()).map_err(|e| e.to_string())?;
    out.write_all(&header_bytes).map_err(|e| e.to_string())?;
    let mut tmp_read = std::fs::File::open(&tmp_data).map_err(|e| e.to_string())?;
    std::io::copy(&mut tmp_read, &mut out).map_err(|e| format!("Cannot finish image: {e}"))?;
    out.flush().map_err(|e| e.to_string())?;
    drop(out);
    drop(tmp_read);
    let _ = std::fs::remove_file(&tmp_data);

    // Optional splitting into .partNNN pieces.
    let parts = if req.split_mb > 0 {
        split_file(&dest, req.split_mb * 1024 * 1024)?
    } else {
        vec![dest.to_string_lossy().to_string()]
    };

    Ok(ImageSummary {
        image_path: parts.first().cloned().unwrap_or_default(),
        parts,
        entries: header.entries.len(),
        bytes_plain: total_plain,
        bytes_stored: total_stored,
    })
}

fn split_file(path: &Path, part_size: u64) -> Result<Vec<String>, String> {
    let mut src = std::fs::File::open(path).map_err(|e| format!("Cannot reopen image {}: {e}", path.display()))?;
    let total = src.metadata().map(|m| m.len()).unwrap_or(0);
    let base = path.to_string_lossy().to_string();
    let mut parts = Vec::new();
    let mut written: u64 = 0;
    let mut idx = 1u32;
    while written < total {
        let part_path = format!("{base}.part{idx:03}");
        let mut part = std::fs::File::create(&part_path)
            .map_err(|e| format!("Cannot create part {}: {e}", part_path))?;
        let to_write = (total - written).min(part_size);
        let mut remaining = to_write;
        let mut buf = vec![0u8; 1024 * 1024];
        while remaining > 0 {
            let want = (remaining.min(buf.len() as u64)) as usize;
            let n = src.read(&mut buf[..want]).map_err(|e| e.to_string())?;
            if n == 0 {
                return Err("Image changed size during splitting.".to_string());
            }
            part.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            remaining -= n as u64;
            written += n as u64;
        }
        part.flush().map_err(|e| e.to_string())?;
        parts.push(part_path);
        idx += 1;
    }
    std::fs::remove_file(path).map_err(|e| format!("Cannot remove unsplit image {}: {e}", path.display()))?;
    Ok(parts)
}

pub fn verify_image(path: &str, password: Option<&str>) -> Result<ImageVerifyReport, String> {
    let chain = open_chain(path)?;
    let (merged, _) = merged_entries(&chain);
    let mut keys: std::collections::HashMap<usize, Option<[u8; 32]>> = std::collections::HashMap::new();
    let mut ok = 0usize;
    let mut failed = Vec::new();
    let mut bytes_checked: u64 = 0;
    for (layer_idx, entry) in &merged {
        if !keys.contains_key(layer_idx) {
            keys.insert(*layer_idx, image_key(&chain[*layer_idx].header, password)?);
        }
        let key = &keys[layer_idx];
        match entry_plain_chunks(&chain[*layer_idx], entry, key.as_ref()) {
            Ok(chunks) => {
                let mut hasher = Sha256::new();
                let mut len: u64 = 0;
                for c in &chunks {
                    hasher.update(c);
                    len += c.len() as u64;
                }
                bytes_checked += len;
                if hex_encode(&hasher.finalize()) == entry.sha256 && len == entry.size {
                    ok += 1;
                } else {
                    failed.push(entry.path.clone());
                }
            }
            Err(_) => failed.push(entry.path.clone()),
        }
    }
    Ok(ImageVerifyReport { entries: merged.len(), ok_entries: ok, failed_entries: failed, bytes_checked })
}

fn sanitized(entry_path: &str) -> String {
    entry_path
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/') { c } else { '_' })
        .collect()
}

pub fn extract_image(path: &str, password: Option<&str>, target_dir: &str, only_entry: Option<&str>, overwrite: bool) -> Result<ExtractSummary, String> {
    let chain = open_chain(path)?;
    let (merged, deleted_paths) = merged_entries(&chain);
    let mut keys: std::collections::HashMap<usize, Option<[u8; 32]>> = std::collections::HashMap::new();
    let target_root = PathBuf::from(target_dir);
    let (mut written, mut skipped, mut bytes_written) = (0usize, 0usize, 0u64);
    for (layer_idx, entry) in &merged {
        if let Some(only) = only_entry {
            if entry.path != only {
                continue;
            }
        }
        if !keys.contains_key(layer_idx) {
            keys.insert(*layer_idx, image_key(&chain[*layer_idx].header, password)?);
        }
        let key = &keys[layer_idx];
        let rel = if entry.kind == "raw" {
            format!("raw_{}", sanitized(&entry.path))
        } else {
            entry.path.clone()
        };
        let dest = target_root.join(&rel);
        if dest.exists() && !overwrite {
            skipped += 1;
            continue;
        }
        let chunks = entry_plain_chunks(&chain[*layer_idx], entry, key.as_ref())
            .map_err(|e| format!("Cannot read entry {}: {e}", entry.path))?;
        // Verify hash before writing anything for this entry.
        let mut hasher = Sha256::new();
        for c in &chunks {
            hasher.update(c);
        }
        if hex_encode(&hasher.finalize()) != entry.sha256 {
            return Err(format!("Integrity check failed for {} — refusing to write corrupt data.", entry.path));
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
        }
        let mut f = std::fs::File::create(&dest).map_err(|e| format!("Cannot create {}: {e}", dest.display()))?;
        for c in &chunks {
            f.write_all(c).map_err(|e| format!("Cannot write {}: {e}", dest.display()))?;
            bytes_written += c.len() as u64;
        }
        f.flush().map_err(|e| e.to_string())?;
        written += 1;
    }
    // Apply incremental deletions (only on a full-chain restore, not single-entry extracts).
    let mut deleted = 0usize;
    if only_entry.is_none() {
        for rel in &deleted_paths {
            let dest = target_root.join(rel);
            if dest.is_file() && std::fs::remove_file(&dest).is_ok() {
                deleted += 1;
            }
        }
    }
    Ok(ExtractSummary { written, skipped_existing: skipped, bytes_written, deleted })
}

/// Restore one raw entry (whole disk / partition image) onto a target
/// file or device path. Caller must have confirmed the overwrite.
pub fn restore_raw_entry(path: &str, password: Option<&str>, entry_path: &str, target_path: &str) -> Result<u64, String> {
    let chain = open_chain(path)?;
    let (merged, _) = merged_entries(&chain);
    let (layer_idx, entry) = merged.iter().find(|(_, e)| e.path == entry_path)
        .ok_or_else(|| format!("Entry {} not found in image chain.", entry_path))?;
    let key = image_key(&chain[*layer_idx].header, password)?;
    let chunks = entry_plain_chunks(&chain[*layer_idx], entry, key.as_ref())?;
    let mut hasher = Sha256::new();
    for c in &chunks {
        hasher.update(c);
    }
    if hex_encode(&hasher.finalize()) != entry.sha256 {
        return Err("Integrity check failed — refusing to write a corrupt raw image to the target device.".to_string());
    }
    let mut dst = std::fs::OpenOptions::new().write(true).open(target_path)
        .map_err(|e| format!("Cannot open target {} for writing (administrator/root rights required for devices): {e}", target_path))?;
    let mut written: u64 = 0;
    for c in &chunks {
        dst.write_all(c).map_err(|e| format!("Write error to {}: {e}", target_path))?;
        written += c.len() as u64;
    }
    dst.flush().map_err(|e| e.to_string())?;
    dst.sync_all().map_err(|e| format!("Sync failed on {}: {e}", target_path))?;
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ssdcloner-img-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn pattern_bytes(len: usize, seed: u32) -> Vec<u8> {
        // Deterministic pseudo-random bytes (incompressible-ish).
        let mut state = seed;
        let mut out = Vec::with_capacity(len);
        for _ in 0..len {
            state = state.wrapping_mul(1103515245).wrapping_add(12345);
            out.push((state >> 16) as u8);
        }
        out
    }

    fn make_source(dir: &Path) -> (PathBuf, Vec<u8>, Vec<u8>) {
        let src = dir.join("payload");
        std::fs::create_dir_all(src.join("sub")).unwrap();
        let a = pattern_bytes(1_500_000, 42); // spans 2 chunks
        let b = b"small text file".to_vec();
        std::fs::write(src.join("a.bin"), &a).unwrap();
        std::fs::write(src.join("sub").join("b.txt"), &b).unwrap();
        (src, a, b)
    }

    #[test]
    fn image_roundtrip_plain() {
        let dir = test_dir("plain");
        let (src, a, b) = make_source(&dir);
        let img = dir.join("backup.scimg");
        let summary = create_image(CreateImageRequest {
            sources: vec![src.to_string_lossy().to_string()],
            raw_sources: vec![],
            dest: img.to_string_lossy().to_string(),
            compression: "none".into(),
            password: None,
            split_mb: 0, mode: "full".into(), base_image: None,
        }).unwrap();
        assert_eq!(summary.entries, 2);
        let report = verify_image(img.to_str().unwrap(), None).unwrap();
        assert_eq!(report.ok_entries, 2);
        assert!(report.failed_entries.is_empty());
        let out = dir.join("out");
        let ex = extract_image(img.to_str().unwrap(), None, out.to_str().unwrap(), None, false).unwrap();
        assert_eq!(ex.written, 2);
        assert_eq!(std::fs::read(out.join("payload").join("a.bin")).unwrap(), a);
        assert_eq!(std::fs::read(out.join("payload").join("sub").join("b.txt")).unwrap(), b);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn image_roundtrip_encrypted_compressed_split() {
        let dir = test_dir("enc");
        let (src, a, _b) = make_source(&dir);
        let img = dir.join("backup.scimg");
        let summary = create_image(CreateImageRequest {
            sources: vec![src.to_string_lossy().to_string()],
            raw_sources: vec![],
            dest: img.to_string_lossy().to_string(),
            compression: "standard".into(),
            password: Some("secret123".into()),
            split_mb: 1, mode: "full".into(), base_image: None,
        }).unwrap();
        assert!(summary.parts.len() >= 2, "expected split parts, got {:?}", summary.parts);
        // Wrong password: every entry fails decryption (report, not panic).
        let wrong = verify_image(&summary.parts[0], Some("wrong")).unwrap();
        assert_eq!(wrong.ok_entries, 0);
        assert_eq!(wrong.failed_entries.len(), 2);
        let report = verify_image(&summary.parts[0], Some("secret123")).unwrap();
        assert_eq!(report.ok_entries, 2);
        let out = dir.join("out");
        extract_image(&summary.parts[0], Some("secret123"), out.to_str().unwrap(), None, false).unwrap();
        assert_eq!(std::fs::read(out.join("payload").join("a.bin")).unwrap(), a);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tampered_image_fails_verification() {
        let dir = test_dir("tamper");
        let (src, _a, _b) = make_source(&dir);
        let img = dir.join("backup.scimg");
        create_image(CreateImageRequest {
            sources: vec![src.to_string_lossy().to_string()],
            raw_sources: vec![],
            dest: img.to_string_lossy().to_string(),
            compression: "none".into(),
            password: None,
            split_mb: 0, mode: "full".into(), base_image: None,
        }).unwrap();
        let mut bytes = std::fs::read(&img).unwrap();
        let mid = bytes.len() / 2;
        bytes[mid] ^= 0xFF;
        std::fs::write(&img, &bytes).unwrap();
        let report = verify_image(img.to_str().unwrap(), None).unwrap();
        assert!(report.ok_entries < report.entries, "tampered image must not verify cleanly");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn incremental_chain_roundtrip_with_deletion() {
        let dir = test_dir("inc");
        let src = dir.join("payload");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("a.txt"), "version one").unwrap();
        std::fs::write(src.join("b.txt"), "unchanged").unwrap();
        std::fs::write(src.join("del.txt"), "to be deleted").unwrap();
        let base = dir.join("base.scimg");
        create_image(CreateImageRequest {
            sources: vec![src.to_string_lossy().to_string()], raw_sources: vec![],
            dest: base.to_string_lossy().to_string(), compression: "none".into(),
            password: None, split_mb: 0, mode: "full".into(), base_image: None,
        }).unwrap();

        std::thread::sleep(std::time::Duration::from_millis(5));
        std::fs::write(src.join("a.txt"), "version two is longer").unwrap();
        std::fs::remove_file(src.join("del.txt")).unwrap();

        let inc = dir.join("inc.scimg");
        create_image(CreateImageRequest {
            sources: vec![src.to_string_lossy().to_string()], raw_sources: vec![],
            dest: inc.to_string_lossy().to_string(), compression: "none".into(),
            password: None, split_mb: 0, mode: "incremental".into(),
            base_image: Some(base.to_string_lossy().to_string()),
        }).unwrap();

        // Incremental image itself holds only the changed file.
        let inc_header = open_image(inc.to_str().unwrap()).unwrap().header;
        assert!(inc_header.incremental);
        assert_eq!(inc_header.entries.len(), 1);
        assert_eq!(inc_header.entries[0].path, "payload/a.txt");
        assert_eq!(inc_header.deleted, vec!["payload/del.txt".to_string()]);

        // Chain verifies as the merged set (a + b), deletions excluded.
        let report = verify_image(inc.to_str().unwrap(), None).unwrap();
        assert_eq!(report.entries, 2);
        assert_eq!(report.ok_entries, 2);

        // Restore base, then chain-restore over it: deletion must apply.
        let out = dir.join("out");
        extract_image(base.to_str().unwrap(), None, out.to_str().unwrap(), None, false).unwrap();
        assert!(out.join("payload").join("del.txt").exists());
        let ex = extract_image(inc.to_str().unwrap(), None, out.to_str().unwrap(), None, true).unwrap();
        assert_eq!(ex.deleted, 1);
        assert_eq!(std::fs::read_to_string(out.join("payload").join("a.txt")).unwrap(), "version two is longer");
        assert_eq!(std::fs::read_to_string(out.join("payload").join("b.txt")).unwrap(), "unchanged");
        assert!(!out.join("payload").join("del.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn header_metadata_is_listable() {
        let dir = test_dir("list");
        let (src, _a, _b) = make_source(&dir);
        let img = dir.join("backup.scimg");
        create_image(CreateImageRequest {
            sources: vec![src.to_string_lossy().to_string()],
            raw_sources: vec![],
            dest: img.to_string_lossy().to_string(),
            compression: "fast".into(),
            password: None,
            split_mb: 0, mode: "full".into(), base_image: None,
        }).unwrap();
        let opened = open_image(img.to_str().unwrap()).unwrap();
        assert_eq!(opened.header.entries.len(), 2);
        assert_eq!(opened.header.compression, "fast");
        let paths: Vec<&str> = opened.header.entries.iter().map(|e| e.path.as_str()).collect();
        assert!(paths.contains(&"payload/a.bin"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
