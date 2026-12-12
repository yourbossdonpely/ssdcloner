use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use tauri::Manager;

pub mod clone_engine;
pub mod cloud;
pub mod crypto;
pub mod image;
pub mod macos;
pub mod vhd;

// ---------- shared types (mirror src/lib/*.ts) ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartitionInfo {
    pub name: String,
    pub size_bytes: u64,
    pub free_bytes: u64,
    pub drive_letter: Option<String>,
    pub is_system: bool,
    /// OS device path for raw partition cloning/imaging when known
    /// (Windows `\\.\C:`, Linux `/dev/sda1`); None when the OS did not expose one.
    #[serde(default)]
    pub device_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskInfo {
    pub id: String,
    pub name: String,
    pub size_bytes: u64,
    pub used_bytes: u64,
    pub is_system: bool,
    pub serial: Option<String>,
    pub partitions: Vec<PartitionInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManifestEntry {
    pub relative_path: String,
    pub size: u64,
    pub mtime_ms: i64,
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub app: String,
    pub version: String,
    pub created_at_ms: i64,
    pub mode: String,
    pub entries: Vec<ManifestEntry>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSummary {
    pub files_copied: usize,
    pub files_skipped: usize,
    pub bytes_copied: u64,
    pub manifest_path: String,
    pub dest: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyReport {
    pub checked: usize,
    pub ok: usize,
    pub missing: Vec<String>,
    pub mismatched: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreSummary {
    pub restored: usize,
    pub skipped_existing: usize,
    pub bytes_restored: u64,
}

// ---------- pure safety/decision logic (unit-tested) ----------

/// Clone-plan safety rules. Keep in sync with `validateClonePlan` in src/lib/clonePlan.ts.
pub fn validate_clone_plan(source: &DiskInfo, target: &DiskInfo) -> Vec<String> {
    let mut errors = Vec::new();
    if source.id == target.id {
        errors.push("Source and target are the same disk. Choose a different target disk.".to_string());
    }
    if target.size_bytes < source.size_bytes {
        errors.push(format!(
            "Target capacity is smaller than the source disk ({} < {}). A one-to-one clone needs a target at least as large as the source.",
            target.name, source.name
        ));
    }
    if target.is_system {
        errors.push("Target is the running system disk. The OS cannot overwrite the disk it booted from.".to_string());
    }
    errors
}

/// Incremental/differential skip decision: unchanged means same size AND same mtime.
pub fn is_unchanged(prev: Option<&ManifestEntry>, size: u64, mtime_ms: i64) -> bool {
    match prev {
        Some(e) => e.size == size && e.mtime_ms == mtime_ms,
        None => false,
    }
}

/// True if `child` is `parent` itself or underneath it (component-aware).
pub fn path_is_inside(parent: &Path, child: &Path) -> bool {
    child.starts_with(parent)
}

// ---------- helpers ----------

fn sha256_of_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
    sha256_of_reader(&mut file)
}

fn sha256_of_reader(reader: &mut impl Read) -> Result<String, String> {
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Read error: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn mtime_ms(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| (d.as_millis()) as i64)
        .unwrap_or(0)
}

fn collect_files(path: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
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
        for entry in entries {
            collect_files(&entry, out)?;
        }
    }
    Ok(())
}

fn load_manifest(path: &Path) -> Result<Manifest, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("Cannot read manifest {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("Invalid manifest {}: {e}", path.display()))
}

// ---------- commands ----------

#[tauri::command]
fn app_info() -> serde_json::Value {
    serde_json::json!({
        "name": "SSD Cloner by Don PELY",
        "version": env!("CARGO_PKG_VERSION"),
        "platform": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
    })
}

#[cfg(windows)]
fn list_disks_windows() -> Result<Vec<DiskInfo>, String> {
    let script = r#"
$sys = $env:SystemDrive.TrimEnd(':')
$vols = @{}
Get-Volume -ErrorAction SilentlyContinue | ForEach-Object { if ($_.DriveLetter) { $vols[[string]$_.DriveLetter] = [uint64]$_.SizeRemaining } }
$result = @(
  Get-Disk | ForEach-Object {
    $d = $_
    $parts = @(
      Get-Partition -DiskNumber $d.Number -ErrorAction SilentlyContinue | ForEach-Object {
        $letter = if ($_.DriveLetter) { [string]$_.DriveLetter } else { $null }
        $free = if ($letter -and $vols.ContainsKey($letter)) { $vols[$letter] } else { 0 }
        $dev = if ($letter) { "\\.\" + $letter + ":" } else { $null }
        @{
          name = [string]$_.Type
          sizeBytes = [uint64]$_.Size
          freeBytes = [uint64]$free
          driveLetter = $letter
          isSystem = ($letter -eq $sys)
          devicePath = $dev
        }
      }
    )
    $freeTotal = 0
    foreach ($p in $parts) { $freeTotal += [uint64]$p.freeBytes }
    $used = if ([uint64]$d.Size -gt $freeTotal) { [uint64]$d.Size - $freeTotal } else { [uint64]0 }
    @{
      id = [string]$d.Number
      name = [string]$d.FriendlyName
      sizeBytes = [uint64]$d.Size
      usedBytes = [uint64]$used
      isSystem = @( $parts | Where-Object { $_.isSystem } ).Count -gt 0
      serial = [string]$d.SerialNumber
      partitions = $parts
    }
  }
)
ConvertTo-Json -InputObject $result -Depth 4
"#;
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|e| format!("Failed to run PowerShell Get-Disk: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "PowerShell disk enumeration failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str::<Vec<DiskInfo>>(&text)
        .map_err(|e| format!("Cannot parse disk list: {e}. Raw: {}", &text[..text.len().min(300)]))
}

#[cfg(target_os = "linux")]
fn parse_lsblk_size(s: &serde_json::Value) -> u64 {
    s.as_u64().unwrap_or(0)
}

#[cfg(target_os = "linux")]
fn list_disks_linux() -> Result<Vec<DiskInfo>, String> {
    let output = std::process::Command::new("lsblk")
        .args(["-J", "-b", "-o", "NAME,SIZE,TYPE,MOUNTPOINT,SERIAL"])
        .output()
        .map_err(|e| format!("Failed to run lsblk: {e}"))?;
    if !output.status.success() {
        return Err(format!("lsblk failed: {}", String::from_utf8_lossy(&output.stderr)));
    }
    let v: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|e| format!("Cannot parse lsblk output: {e}"))?;
    let mut disks = Vec::new();
    if let Some(devices) = v.get("blockdevices").and_then(|b| b.as_array()) {
        for dev in devices {
            if dev.get("type").and_then(|t| t.as_str()) != Some("disk") {
                continue;
            }
            let name = dev.get("name").and_then(|n| n.as_str()).unwrap_or("disk").to_string();
            let mut partitions = Vec::new();
            let mut is_system = dev.get("mountpoint").and_then(|m| m.as_str()) == Some("/");
            if let Some(children) = dev.get("children").and_then(|c| c.as_array()) {
                for child in children {
                    let cname = child.get("name").and_then(|n| n.as_str()).unwrap_or("partition").to_string();
                    let cmp = child.get("mountpoint").and_then(|m| m.as_str()).unwrap_or("");
                    if cmp == "/" {
                        is_system = true;
                    }
                    partitions.push(PartitionInfo {
                        name: cname.clone(),
                        size_bytes: child.get("size").map(parse_lsblk_size).unwrap_or(0),
                        free_bytes: 0,
                        drive_letter: None,
                        is_system: cmp == "/",
                        device_path: Some(format!("/dev/{}", cname)),
                    });
                }
            }
            disks.push(DiskInfo {
                id: name.clone(),
                name,
                size_bytes: dev.get("size").map(parse_lsblk_size).unwrap_or(0),
                used_bytes: 0,
                is_system,
                serial: dev.get("serial").and_then(|s| s.as_str()).map(|s| s.to_string()),
                partitions,
            });
        }
    }
    Ok(disks)
}

#[tauri::command]
fn list_disks() -> Result<Vec<DiskInfo>, String> {
    #[cfg(windows)]
    {
        list_disks_windows()
    }
    #[cfg(target_os = "linux")]
    {
        list_disks_linux()
    }
    #[cfg(target_os = "macos")]
    {
        macos::list_disks_macos()
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        Err("Disk enumeration is not implemented for this platform yet. File backup/restore works everywhere.".to_string())
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileBackupRequest {
    pub sources: Vec<String>,
    pub dest: String,
    pub mode: String,
    pub previous_manifest: Option<String>,
}

#[tauri::command]
fn run_file_backup(req: FileBackupRequest) -> Result<BackupSummary, String> {
    let started = Instant::now();
    let dest_root = PathBuf::from(&req.dest);
    std::fs::create_dir_all(&dest_root).map_err(|e| format!("Cannot create destination {}: {e}", dest_root.display()))?;

    let prev: HashMap<String, ManifestEntry> = match &req.previous_manifest {
        Some(p) => load_manifest(Path::new(p))?.entries.into_iter().map(|e| (e.relative_path.clone(), e)).collect(),
        None => HashMap::new(),
    };

    let mut entries: Vec<ManifestEntry> = Vec::new();
    let (mut copied, mut skipped, mut bytes_copied) = (0usize, 0usize, 0u64);

    for source_str in &req.sources {
        let source = PathBuf::from(source_str);
        if path_is_inside(&source, &dest_root) {
            return Err(format!(
                "Destination {} is inside source {}. Backing up a folder into itself would copy forever — choose a destination outside the source.",
                dest_root.display(),
                source.display()
            ));
        }
        let leaf = source
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "backup".to_string());

        let mut files = Vec::new();
        collect_files(&source, &mut files)?;
        for file in files {
            let rel = if source.is_file() {
                leaf.clone()
            } else {
                let inside = file.strip_prefix(&source).unwrap_or(&file);
                format!("{}/{}", leaf, inside.to_string_lossy().replace('\\', "/"))
            };
            let meta = std::fs::metadata(&file).map_err(|e| format!("Cannot stat {}: {e}", file.display()))?;
            let (size, mtime) = (meta.len(), mtime_ms(&file));
            let target = dest_root.join(&rel);

            let prev_entry = prev.get(&rel);
            let dest_matches = target.exists() && std::fs::metadata(&target).map(|m| m.len() == size).unwrap_or(false);
            if req.mode != "full" && dest_matches && is_unchanged(prev_entry, size, mtime) {
                entries.push(prev_entry.unwrap().clone());
                skipped += 1;
                continue;
            }

            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
            }
            std::fs::copy(&file, &target).map_err(|e| format!("Cannot copy {} -> {}: {e}", file.display(), target.display()))?;
            let hash = sha256_of_file(&file)?;
            entries.push(ManifestEntry { relative_path: rel, size, mtime_ms: mtime, sha256: hash });
            copied += 1;
            bytes_copied += size;
        }
    }

    let manifest = Manifest {
        app: "SSD Cloner by Don PELY".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        created_at_ms: SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0),
        mode: req.mode.clone(),
        entries,
    };
    let manifest_path = dest_root.join("manifest.json");
    let text = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;
    std::fs::write(&manifest_path, text).map_err(|e| format!("Cannot write manifest: {e}"))?;

    let _ = started; // duration kept internal; manifest records created_at
    Ok(BackupSummary {
        files_copied: copied,
        files_skipped: skipped,
        bytes_copied,
        manifest_path: manifest_path.to_string_lossy().to_string(),
        dest: dest_root.to_string_lossy().to_string(),
    })
}

#[tauri::command]
fn verify_backup(manifest_path: String) -> Result<VerifyReport, String> {
    let manifest_file = PathBuf::from(&manifest_path);
    let manifest = load_manifest(&manifest_file)?;
    let base = manifest_file.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    let (mut ok, mut missing, mut mismatched) = (0usize, Vec::new(), Vec::new());
    for entry in &manifest.entries {
        let path = base.join(&entry.relative_path);
        if !path.exists() {
            missing.push(entry.relative_path.clone());
            continue;
        }
        match sha256_of_file(&path) {
            Ok(h) if h == entry.sha256 => ok += 1,
            _ => mismatched.push(entry.relative_path.clone()),
        }
    }
    Ok(VerifyReport { checked: manifest.entries.len(), ok, missing, mismatched })
}

#[tauri::command]
fn restore_files(manifest_path: String, target_dir: String, overwrite: bool) -> Result<RestoreSummary, String> {
    let manifest_file = PathBuf::from(&manifest_path);
    let manifest = load_manifest(&manifest_file)?;
    let base = manifest_file.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
    let target_root = PathBuf::from(&target_dir);
    let (mut restored, mut skipped_existing, mut bytes_restored) = (0usize, 0usize, 0u64);
    for entry in &manifest.entries {
        let from = base.join(&entry.relative_path);
        let to = target_root.join(&entry.relative_path);
        if to.exists() && !overwrite {
            skipped_existing += 1;
            continue;
        }
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
        }
        std::fs::copy(&from, &to).map_err(|e| format!("Cannot restore {}: {e}", from.display()))?;
        restored += 1;
        bytes_restored += entry.size;
    }
    Ok(RestoreSummary { restored, skipped_existing, bytes_restored })
}

#[tauri::command]
fn protect_backup(path: String, protect: bool) -> Result<usize, String> {
    let root = PathBuf::from(&path);
    let mut files = Vec::new();
    collect_files(&root, &mut files)?;
    for file in &files {
        let mut perms = std::fs::metadata(file).map_err(|e| e.to_string())?.permissions();
        perms.set_readonly(protect);
        std::fs::set_permissions(file, perms).map_err(|e| format!("Cannot set permissions on {}: {e}", file.display()))?;
    }
    Ok(files.len())
}

#[tauri::command]
fn validate_clone_plan_cmd(source: DiskInfo, target: DiskInfo) -> Vec<String> {
    validate_clone_plan(&source, &target)
}

/// Real raw disk clone: validates the plan, requires the typed "CLONE"
/// confirmation, then streams source → target device bytes in the chosen
/// mode ("exact" = byte-by-byte every block, "smart" = skip unchanged and
/// all-zero blocks). Physical-drive writes fail with access-denied unless
/// the app runs as administrator/root (surfaced verbatim).
/// Shared by the GUI command and the CLI binary.
pub fn do_execute_disk_clone_mode(source: &DiskInfo, target: &DiskInfo, confirm: &str, mode: &str) -> Result<clone_engine::CloneExecSummary, String> {
    clone_engine::require_confirmation(confirm)?;
    let errors = validate_clone_plan(source, target);
    if !errors.is_empty() {
        return Err(format!("Clone plan is unsafe: {}", errors.join(" ")));
    }
    let src = clone_engine::resolve_disk_device(&source.id);
    let dst = clone_engine::resolve_disk_device(&target.id);
    match mode {
        "smart" | "delta" => clone_engine::clone_smart_contents(&src, &dst, 0),
        "exact" | "full" => clone_engine::clone_contents_range(&src, &dst, 0),
        other => Err(format!("Unknown clone mode '{other}' (expected smart or exact).")),
    }
}

pub fn do_execute_disk_clone(source: &DiskInfo, target: &DiskInfo, confirm: &str) -> Result<u64, String> {
    Ok(do_execute_disk_clone_mode(source, target, confirm, "exact")?.bytes_copied)
}

#[tauri::command]
fn execute_disk_clone(source: DiskInfo, target: DiskInfo, confirm: String, mode: String) -> Result<clone_engine::CloneExecSummary, String> {
    do_execute_disk_clone_mode(&source, &target, &confirm, &mode)
}

/// Partition-to-partition raw clone between two device paths
/// (Windows `\\.\C:` volumes, Linux `/dev/sda1`, …). Typed confirmation required.
pub fn do_clone_partition(source_device: &str, target_device: &str, confirm: &str) -> Result<u64, String> {
    clone_engine::require_confirmation(confirm)?;
    clone_engine::clone_contents(source_device, target_device)
}

/// Partition clone with mode + optional resize.
/// `resized_bytes` 0 = full source size. `source_used`/`target_size` may be
/// 0 when unknown: target size is then measured from the device itself and
/// used space conservatively defaults to the full source size (no shrink).
pub fn do_clone_partition_ex(
    source_device: &str,
    target_device: &str,
    confirm: &str,
    mode: &str,
    resized_bytes: u64,
    source_used: u64,
    target_size: u64,
) -> Result<clone_engine::CloneExecSummary, String> {
    clone_engine::require_confirmation(confirm)?;
    let src_size = clone_engine::source_size(source_device).unwrap_or(0);
    let effective = if resized_bytes == 0 { src_size } else { resized_bytes };
    let tgt_size = if target_size > 0 { target_size } else { clone_engine::source_size(target_device).unwrap_or(0) };
    let used = if source_used > 0 { source_used } else { src_size };
    if src_size > 0 && tgt_size > 0 {
        let errors = clone_engine::validate_partition_clone(src_size, used, tgt_size, effective);
        if !errors.is_empty() {
            return Err(format!("Partition clone plan is unsafe: {}", errors.join(" ")));
        }
    }
    match mode {
        "smart" | "delta" => clone_engine::clone_smart_contents(source_device, target_device, effective),
        "exact" | "full" => clone_engine::clone_contents_range(source_device, target_device, effective),
        other => Err(format!("Unknown clone mode '{other}' (expected smart or exact).")),
    }
}

#[tauri::command]
fn clone_partition(
    source_device: String,
    target_device: String,
    confirm: String,
    mode: String,
    resized_bytes: u64,
    source_used: u64,
    target_size: u64,
) -> Result<clone_engine::CloneExecSummary, String> {
    do_clone_partition_ex(&source_device, &target_device, &confirm, &mode, resized_bytes, source_used, target_size)
}

/// Delta disk clone: only changed 1 MiB blocks are written to the target.
pub fn do_clone_disk_delta(source: &DiskInfo, target: &DiskInfo, confirm: &str) -> Result<clone_engine::DeltaCloneSummary, String> {
    clone_engine::require_confirmation(confirm)?;
    let errors = validate_clone_plan(source, target);
    if !errors.is_empty() {
        return Err(format!("Clone plan is unsafe: {}", errors.join(" ")));
    }
    let src = clone_engine::resolve_disk_device(&source.id);
    let dst = clone_engine::resolve_disk_device(&target.id);
    clone_engine::clone_delta_contents(&src, &dst)
}

#[tauri::command]
fn clone_disk_delta(source: DiskInfo, target: DiskInfo, confirm: String) -> Result<clone_engine::DeltaCloneSummary, String> {
    do_clone_disk_delta(&source, &target, &confirm)
}

// ---------- image engine commands ----------

#[tauri::command]
fn create_image_cmd(req: image::CreateImageRequest) -> Result<image::ImageSummary, String> {
    image::create_image(req)
}

#[tauri::command]
fn verify_image_cmd(path: String, password: Option<String>) -> Result<image::ImageVerifyReport, String> {
    image::verify_image(&path, password.as_deref())
}

#[tauri::command]
fn list_image_cmd(path: String) -> Result<image::ImageHeader, String> {
    image::list_image_chain(&path)
}

#[tauri::command]
fn extract_image_cmd(path: String, password: Option<String>, target_dir: String, only_entry: Option<String>, overwrite: bool) -> Result<image::ExtractSummary, String> {
    image::extract_image(&path, password.as_deref(), &target_dir, only_entry.as_deref(), overwrite)
}

/// Restore one raw disk/partition entry from an image onto a target file/device.
#[tauri::command]
fn restore_raw_cmd(path: String, password: Option<String>, entry_path: String, target_path: String, confirm: String) -> Result<u64, String> {
    clone_engine::require_confirmation(&confirm)?;
    image::restore_raw_entry(&path, password.as_deref(), &entry_path, &target_path)
}

// ---------- VHD export commands ----------

#[tauri::command]
fn export_vhd_from_disk(disk_id: String, dest_path: String) -> Result<u64, String> {
    let src = clone_engine::resolve_disk_device(&disk_id);
    vhd::export_fixed_vhd(&src, &dest_path)
}

#[tauri::command]
fn export_vhd_from_path(source_path: String, dest_path: String) -> Result<u64, String> {
    vhd::export_fixed_vhd(&source_path, &dest_path)
}

#[tauri::command]
fn export_vhdx_from_disk(disk_id: String, dest_path: String) -> Result<u64, String> {
    let src = clone_engine::resolve_disk_device(&disk_id);
    vhd::export_dynamic_vhdx(&src, &dest_path)
}

#[tauri::command]
fn export_vhdx_from_path(source_path: String, dest_path: String) -> Result<u64, String> {
    vhd::export_dynamic_vhdx(&source_path, &dest_path)
}

/// Mount a VHD/VHDX/ISO with the OS; returns assigned drive letters.
#[tauri::command]
fn mount_image(path: String) -> Result<Vec<String>, String> {
    vhd::mount_vhd(&path)
}

/// Dismount a previously mounted OS image.
#[tauri::command]
fn dismount_image(path: String) -> Result<(), String> {
    vhd::dismount_vhd(&path)
}

/// Upload one file to a WebDAV cloud destination (PUT + basic auth).
#[tauri::command]
fn upload_cloud(url: String, username: String, password: String, file_path: String) -> Result<u64, String> {
    cloud::upload_file_webdav(&url, &username, &password, &file_path)
}

/// Create a VSS shadow copy of a volume (Windows, elevated app).
#[tauri::command]
fn create_shadow_copy(volume: String) -> Result<String, String> {
    vhd::create_shadow_copy(&volume)
}

// ---------- recovery kit ----------

/// Build a portable recovery kit folder: a copy of this app binary, a
/// SHA-256 manifest, per-OS boot-media instructions, and (where the
/// Microsoft ADK is installed) a note that WinPE media can be built from
/// it. This is an honest, usable offline rescue kit — it does not pretend
/// to create bootable media without the OS toolkit.
#[tauri::command]
fn build_recovery_kit(dest: String) -> Result<serde_json::Value, String> {
    let dest_dir = PathBuf::from(&dest);
    std::fs::create_dir_all(&dest_dir).map_err(|e| format!("Cannot create kit folder {}: {e}", dest_dir.display()))?;
    let exe = std::env::current_exe().map_err(|e| format!("Cannot locate app executable: {e}"))?;
    let exe_name = exe.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "ssd-cloner.exe".into());
    let exe_dest = dest_dir.join(&exe_name);
    std::fs::copy(&exe, &exe_dest).map_err(|e| format!("Cannot copy app into kit: {e}"))?;

    // Include the CLI sibling next to the app when present (installed builds ship it).
    let cli_dest: Option<PathBuf> = exe.parent().and_then(|dir| {
        let name = if cfg!(windows) { "ssdcloner-cli.exe" } else { "ssdcloner-cli" };
        let src = dir.join(name);
        if src.exists() {
            let dst = dest_dir.join(name);
            std::fs::copy(&src, &dst).ok().map(|_| dst)
        } else {
            None
        }
    });

    let adk_present = {
        let pf = std::env::var("ProgramFiles(x86)").unwrap_or_default();
        !pf.is_empty() && Path::new(&pf).join("Windows Kits").join("10").join("Assessment and Deployment Kit").exists()
    };

    let readme = format!(
        "SSD CLONER BY DON PELY — RECOVERY KIT\n\
         ======================================\n\n\
         Contents:\n  * {exe_name} — SSD Cloner by Don PELY (copy this whole folder to your rescue USB)\n  \
         * manifest.json — SHA-256 of kit files (verify nothing was corrupted in copying)\n\n\
         HOW TO RECOVER WHEN THE OS WILL NOT START\n\
         1) Windows: build bootable WinPE media with the Microsoft ADK (Deployment and Imaging Tools Environment, 'makewinpemedia'), \
         boot the PC from it, then copy this kit + your .scimg image onto the WinPE desktop and run the app / ssdcloner-cli from there.\n   \
         ADK detected on this machine: {adk_present} (if false, download Windows ADK from Microsoft — it is a free external prerequisite, not bundled).\n\
         2) Linux: write a Clonezilla Live / any bootable Linux USB, boot it, mount this kit, run the Linux build of SSD Cloner or ssdcloner-cli.\n\
         3) macOS: boot macOS Recovery / installer media, open Terminal, mount this kit and your backup volume, run the macOS build.\n\n\
         Always: verify your image first (Check image), test-restore one file, and keep the target confirmation 'CLONE' only for disks you mean to overwrite.\n",
        exe_name = exe_name,
        adk_present = adk_present
    );
    let readme_path = dest_dir.join("README-RECOVERY.txt");
    std::fs::write(&readme_path, readme).map_err(|e| format!("Cannot write kit README: {e}"))?;

    let mut files = Vec::new();
    for p in [Some(&exe_dest), cli_dest.as_ref(), Some(&readme_path)].into_iter().flatten() {
        let hash = sha256_of_file(p).unwrap_or_default();
        let size = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        files.push(serde_json::json!({
            "file": p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            "size": size,
            "sha256": hash,
        }));
    }
    let manifest = serde_json::json!({
        "app": "SSD Cloner by Don PELY",
        "version": env!("CARGO_PKG_VERSION"),
        "adkPresent": adk_present,
        "files": files,
    });
    std::fs::write(dest_dir.join("manifest.json"), serde_json::to_string_pretty(&manifest).unwrap())
        .map_err(|e| format!("Cannot write kit manifest: {e}"))?;

    Ok(serde_json::json!({
        "kitPath": dest_dir.to_string_lossy(),
        "exeCopied": exe_dest.to_string_lossy(),
        "adkPresent": adk_present,
        "files": files.len(),
    }))
}

/// Public impl wrappers for the CLI binary (Tauri commands themselves stay private).
pub fn list_disks_impl() -> Result<Vec<DiskInfo>, String> {
    list_disks()
}

pub fn run_file_backup_impl(req: FileBackupRequest) -> Result<BackupSummary, String> {
    run_file_backup(req)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let _ = app.handle().path();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_disks,
            run_file_backup,
            verify_backup,
            restore_files,
            protect_backup,
            validate_clone_plan_cmd,
            execute_disk_clone,
            clone_partition,
            clone_disk_delta,
            create_image_cmd,
            verify_image_cmd,
            list_image_cmd,
            extract_image_cmd,
            restore_raw_cmd,
            export_vhd_from_disk,
            export_vhd_from_path,
            export_vhdx_from_disk,
            export_vhdx_from_path,
            mount_image,
            dismount_image,
            upload_cloud,
            create_shadow_copy,
            build_recovery_kit
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

// ---------- tests ----------

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(id: &str, name: &str, size_gib: u64, is_system: bool) -> DiskInfo {
        DiskInfo {
            id: id.to_string(),
            name: name.to_string(),
            size_bytes: size_gib * 1024 * 1024 * 1024,
            used_bytes: 0,
            is_system,
            serial: None,
            partitions: vec![],
        }
    }

    #[test]
    fn accepts_larger_non_system_target() {
        let s = disk("0", "Samsung", 512, true);
        let t = disk("1", "WD Black", 1024, false);
        assert!(validate_clone_plan(&s, &t).is_empty());
    }

    #[test]
    fn rejects_same_disk_smaller_target_and_system_target() {
        let s = disk("0", "Samsung", 512, true);
        assert!(!validate_clone_plan(&s, &s).is_empty());
        let small = disk("1", "Small", 256, false);
        assert!(validate_clone_plan(&s, &small).iter().any(|e| e.contains("smaller")));
        let sys = disk("2", "SystemDisk", 1024, true);
        assert!(validate_clone_plan(&s, &sys).iter().any(|e| e.contains("system")));
    }

    #[test]
    fn unchanged_requires_same_size_and_mtime() {
        let e = ManifestEntry { relative_path: "a.txt".into(), size: 5, mtime_ms: 100, sha256: "x".into() };
        assert!(is_unchanged(Some(&e), 5, 100));
        assert!(!is_unchanged(Some(&e), 6, 100));
        assert!(!is_unchanged(Some(&e), 5, 101));
        assert!(!is_unchanged(None, 5, 100));
    }

    #[test]
    fn dest_inside_source_is_detected() {
        assert!(path_is_inside(Path::new("/backups/src"), Path::new("/backups/src/out")));
        assert!(path_is_inside(Path::new("/backups/src"), Path::new("/backups/src")));
        assert!(!path_is_inside(Path::new("/backups/src"), Path::new("/backups/other")));
    }

    #[test]
    fn sha256_matches_known_vector() {
        // SHA-256 of "abc" is a well-known constant.
        let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(hex(&Sha256::digest(b"abc")), expected);
    }
}
