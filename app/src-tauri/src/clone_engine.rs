//! Raw clone engine (disk-to-disk and partition-to-partition).
//!
//! The copy itself (`clone_contents`) is plain streaming I/O over two paths,
//! so it is unit-testable with regular files. Disk/partition commands resolve
//! OS device paths first (`resolve_disk_device` / partition `device_path`
//! from enumeration), re-run the safety validation, and require the typed
//! confirmation "CLONE" before anything is opened for writing. Opening a
//! physical drive for writing without administrator/root rights simply fails
//! with access-denied, which is surfaced to the user verbatim.

use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};

pub const CLONE_CONFIRMATION: &str = "CLONE";

fn paths_equal(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// OS device path for a whole physical disk, given the enumeration id.
/// Windows: numeric id -> `\\.\PhysicalDriveN`. Linux/macOS: name -> `/dev/<name>`
/// (macOS raw device uses rdisk, filled in by enumeration when it lands).
pub fn resolve_disk_device(disk_id: &str) -> String {
    #[cfg(windows)]
    {
        format!(r"\\.\PhysicalDrive{}", disk_id)
    }
    #[cfg(target_os = "linux")]
    {
        format!("/dev/{}", disk_id)
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        format!("/dev/{}", disk_id)
    }
}

/// Stream-copy every byte from source to target. Returns bytes copied.
/// Works identically for regular files (tests) and device paths (real clones).
pub fn clone_contents(source_path: &str, target_path: &str) -> Result<u64, String> {
    if paths_equal(source_path, target_path) {
        return Err("Source and target are the same device/file. Refusing to clone a disk onto itself.".to_string());
    }
    let mut src = std::fs::File::open(source_path)
        .map_err(|e| format!("Cannot open source {} for reading: {e}", source_path))?;
    let mut dst = OpenOptions::new()
        .write(true)
        .create(false)
        .truncate(false)
        .open(target_path)
        .map_err(|e| format!("Cannot open target {} for writing (administrator/root rights are required for physical disks): {e}", target_path))?;

    let mut copied: u64 = 0;
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = src.read(&mut buf).map_err(|e| format!("Read error from {}: {e}", source_path))?;
        if n == 0 {
            break;
        }
        dst.write_all(&buf[..n]).map_err(|e| format!("Write error to {}: {e}", target_path))?;
        copied += n as u64;
    }
    dst.flush().map_err(|e| format!("Flush failed on {}: {e}", target_path))?;
    dst.sync_all().map_err(|e| format!("Sync failed on {}: {e}", target_path))?;
    Ok(copied)
}

/// Size of a file or device (physical drives report 0 via metadata on some
/// OSes; seeking to the end works for devices and files alike).
pub fn source_size(path: &str) -> Result<u64, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("Cannot open {}: {e}", path))?;
    let size = f.seek(SeekFrom::End(0)).map_err(|e| format!("Cannot size {}: {e}", path))?;
    Ok(size)
}

/// Guard used by every destructive command: typed confirmation must match.
pub fn require_confirmation(confirm: &str) -> Result<(), String> {
    if confirm.trim().eq_ignore_ascii_case(CLONE_CONFIRMATION) {
        Ok(())
    } else {
        Err(format!(
            "Type {} to confirm overwriting the target. Nothing was written.",
            CLONE_CONFIRMATION
        ))
    }
}

/// Summary of a delta (changed-block) clone.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeltaCloneSummary {
    pub bytes_copied: u64,
    pub blocks_total: u64,
    pub blocks_copied: u64,
    pub blocks_skipped_unchanged: u64,
}

/// Delta clone: stream both source and target block-by-block (1 MiB) and
/// only write blocks that differ. Identical blocks are skipped, which is
/// the classic "delta clone" optimisation for repeat migrations.
/// Returns exact counts; the resulting target bytes equal the source bytes
/// up to the source length.
pub fn clone_delta_contents(source_path: &str, target_path: &str) -> Result<DeltaCloneSummary, String> {
    if paths_equal(source_path, target_path) {
        return Err("Source and target are the same device/file. Refusing to clone a disk onto itself.".to_string());
    }
    let mut src = std::fs::File::open(source_path)
        .map_err(|e| format!("Cannot open source {} for reading: {e}", source_path))?;
    let mut dst = OpenOptions::new().read(true).write(true).open(target_path)
        .map_err(|e| format!("Cannot open target {} (administrator/root rights are required for physical disks): {e}", target_path))?;

    let mut buf_src = vec![0u8; 1024 * 1024];
    let mut buf_dst = vec![0u8; 1024 * 1024];
    let (mut total, mut copied_blocks, mut skipped, mut bytes_copied) = (0u64, 0u64, 0u64, 0u64);
    loop {
        // Read one source block (handles a short final block).
        let mut filled = 0usize;
        while filled < buf_src.len() {
            let n = src.read(&mut buf_src[filled..]).map_err(|e| format!("Read error from {}: {e}", source_path))?;
            if n == 0 {
                break;
            }
            filled += n;
        }
        if filled == 0 {
            break;
        }
        total += 1;
        let block = &buf_src[..filled];
        // Read the matching target block; a short/absent target block counts as different.
        let mut dst_filled = 0usize;
        while dst_filled < filled {
            let n = dst.read(&mut buf_dst[dst_filled..filled]).map_err(|e| format!("Read error from target {}: {e}", target_path))?;
            if n == 0 {
                break;
            }
            dst_filled += n;
        }
        let unchanged = dst_filled == filled && &buf_dst[..filled] == block;
        if unchanged {
            skipped += 1;
        } else {
            // Rewind target cursor to this block's offset before writing.
            let offset = (total - 1) * (buf_src.len() as u64);
            dst.seek(SeekFrom::Start(offset)).map_err(|e| format!("Seek failed on {}: {e}", target_path))?;
            dst.write_all(block).map_err(|e| format!("Write error to {}: {e}", target_path))?;
            copied_blocks += 1;
            bytes_copied += filled as u64;
            // Restore target read cursor to just past this block for the next compare.
            dst.seek(SeekFrom::Start(offset + filled as u64)).map_err(|e| format!("Seek failed on {}: {e}", target_path))?;
        }
    }
    dst.flush().map_err(|e| format!("Flush failed on {}: {e}", target_path))?;
    dst.sync_all().map_err(|e| format!("Sync failed on {}: {e}", target_path))?;
    Ok(DeltaCloneSummary {
        bytes_copied,
        blocks_total: total,
        blocks_copied: copied_blocks,
        blocks_skipped_unchanged: skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn clone_contents_copies_files_verbatim() {
        let dir = std::env::temp_dir().join(format!("ssdcloner-clone-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.bin");
        let dst = dir.join("dst.bin");
        let mut data = Vec::new();
        for i in 0..2_500_000u32 {
            data.push((i % 251) as u8); // >2 chunks, exercises the loop
        }
        std::fs::write(&src, &data).unwrap();
        std::fs::write(&dst, vec![0u8; data.len()]).unwrap();
        let copied = clone_contents(src.to_str().unwrap(), dst.to_str().unwrap()).unwrap();
        assert_eq!(copied as usize, data.len());
        assert_eq!(std::fs::read(&dst).unwrap(), data);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn clone_refuses_same_path_and_bad_confirmation() {
        assert!(clone_contents("/tmp/a", "/tmp/A").is_err());
        assert!(require_confirmation("yes").is_err());
        assert!(require_confirmation(" clone ").is_ok());
    }

    #[test]
    fn delta_clone_only_writes_changed_blocks() {
        let dir = std::env::temp_dir().join(format!("ssdcloner-delta-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.bin");
        let dst = dir.join("dst.bin");
        let block = 1024 * 1024;
        let mut data = Vec::new();
        for i in 0..(3 * block + 12345) {
            data.push((i % 251) as u8);
        }
        std::fs::write(&src, &data).unwrap();
        // Target: identical except block 2 flipped, and truncated tail.
        let mut existing = data.clone();
        for b in existing.iter_mut().skip(2 * block).take(block) {
            *b = b.wrapping_add(1);
        }
        existing.truncate(3 * block);
        std::fs::write(&dst, &existing).unwrap();
        let s = clone_delta_contents(src.to_str().unwrap(), dst.to_str().unwrap()).unwrap();
        assert_eq!(s.blocks_total, 4);
        assert_eq!(s.blocks_skipped_unchanged, 2); // blocks 1 and 3 identical
        assert_eq!(s.blocks_copied, 2); // changed block 2 + missing tail block 4
        assert_eq!(s.bytes_copied, (block + 12345) as u64);
        let result = std::fs::read(&dst).unwrap();
        assert_eq!(&result[..data.len()], &data[..]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolves_windows_and_linux_device_paths() {
        let _ = Path::new("x"); // keep import used on all platforms
        #[cfg(windows)]
        assert_eq!(resolve_disk_device("2"), r"\\.\PhysicalDrive2");
        #[cfg(target_os = "linux")]
        assert_eq!(resolve_disk_device("sdb"), "/dev/sdb");
    }
}
