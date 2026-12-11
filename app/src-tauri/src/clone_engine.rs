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
    pub blocks_skipped_zero: u64,
}

/// Unified clone execution summary for every clone mode.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloneExecSummary {
    pub bytes_copied: u64,
    pub blocks_total: u64,
    pub blocks_copied: u64,
    pub blocks_skipped_unchanged: u64,
    pub blocks_skipped_zero: u64,
}

/// Partition-resize validation (mirrors validatePartitionClonePlan in the UI).
/// `resized` must fit the target and must not drop below the used space.
pub fn validate_partition_clone(source_size: u64, source_used: u64, target_size: u64, resized: u64) -> Vec<String> {
    let mut errors = Vec::new();
    if resized == 0 {
        errors.push("Choose a target size for the cloned partition.".to_string());
        return errors;
    }
    if resized > source_size {
        errors.push("Cloned partition cannot be larger than the source partition in this resize mode.".to_string());
    }
    if resized > target_size {
        errors.push("Resized partition is larger than the target partition. Shrink it further or choose a larger target.".to_string());
    }
    if resized < source_used {
        errors.push(format!(
            "Resized partition ({} bytes) is smaller than the {} bytes actually used on the source — data would be lost. Free up space on the source or increase the target size.",
            resized, source_used
        ));
    }
    errors
}

/// Core block engine behind every clone mode. Streams 1 MiB blocks from
/// source to target up to `limit` bytes (0 = to end of source).
/// - skip_identical: don't rewrite blocks already equal on the target (delta)
/// - skip_zero: don't write all-zero blocks (seek past them — sparse/fast)
pub fn clone_blocks(source_path: &str, target_path: &str, limit: u64, skip_identical: bool, skip_zero: bool) -> Result<CloneExecSummary, String> {
    if paths_equal(source_path, target_path) {
        return Err("Source and target are the same device/file. Refusing to clone a disk onto itself.".to_string());
    }
    let mut src = std::fs::File::open(source_path)
        .map_err(|e| format!("Cannot open source {} for reading: {e}", source_path))?;
    let mut dst = OpenOptions::new().read(true).write(true).open(target_path)
        .map_err(|e| format!("Cannot open target {} (administrator/root rights are required for physical disks): {e}", target_path))?;

    let effective_limit = if limit == 0 { u64::MAX } else { limit };
    let mut buf_src = vec![0u8; 1024 * 1024];
    let mut buf_dst = vec![0u8; 1024 * 1024];
    let (mut total, mut copied_blocks, mut skipped, mut skipped_zero, mut bytes_copied) = (0u64, 0u64, 0u64, 0u64, 0u64);
    let mut src_offset: u64 = 0;
    loop {
        if src_offset >= effective_limit {
            break;
        }
        let want = ((effective_limit - src_offset).min(buf_src.len() as u64)) as usize;
        let mut filled = 0usize;
        while filled < want {
            let n = src.read(&mut buf_src[filled..want]).map_err(|e| format!("Read error from {}: {e}", source_path))?;
            if n == 0 {
                break;
            }
            filled += n;
        }
        if filled == 0 {
            break;
        }
        total += 1;
        let next_offset = src_offset + filled as u64;
        let block = &buf_src[..filled];

        let src_zero = block.iter().all(|b| *b == 0);
        // Read the matching target block when skipping is enabled: a block may
        // only be skipped if the target already holds identical bytes. In
        // particular an all-zero source block is NOT skipped over non-zero
        // target bytes — that would leave stale data behind (correctness first).
        let unchanged = if skip_identical || skip_zero {
            let mut dst_filled = 0usize;
            while dst_filled < filled {
                let n = dst.read(&mut buf_dst[dst_filled..filled]).map_err(|e| format!("Read error from target {}: {e}", target_path))?;
                if n == 0 {
                    break;
                }
                dst_filled += n;
            }
            dst_filled == filled && &buf_dst[..filled] == block
        } else {
            false
        };

        if skip_zero && src_zero && unchanged {
            dst.seek(SeekFrom::Start(next_offset)).map_err(|e| format!("Seek failed on {}: {e}", target_path))?;
            skipped_zero += 1;
            src_offset = next_offset;
            continue;
        }

        if unchanged {
            skipped += 1;
        } else {
            dst.seek(SeekFrom::Start(src_offset)).map_err(|e| format!("Seek failed on {}: {e}", target_path))?;
            dst.write_all(block).map_err(|e| format!("Write error to {}: {e}", target_path))?;
            copied_blocks += 1;
            bytes_copied += filled as u64;
            dst.seek(SeekFrom::Start(next_offset)).map_err(|e| format!("Seek failed on {}: {e}", target_path))?;
        }
        src_offset = next_offset;
    }
    dst.flush().map_err(|e| format!("Flush failed on {}: {e}", target_path))?;
    dst.sync_all().map_err(|e| format!("Sync failed on {}: {e}", target_path))?;
    Ok(CloneExecSummary {
        bytes_copied,
        blocks_total: total,
        blocks_copied: copied_blocks,
        blocks_skipped_unchanged: skipped,
        blocks_skipped_zero: skipped_zero,
    })
}

/// Delta clone: only write blocks that differ from the target.
pub fn clone_delta_contents(source_path: &str, target_path: &str) -> Result<DeltaCloneSummary, String> {
    let s = clone_blocks(source_path, target_path, 0, true, false)?;
    Ok(DeltaCloneSummary {
        bytes_copied: s.bytes_copied,
        blocks_total: s.blocks_total,
        blocks_copied: s.blocks_copied,
        blocks_skipped_unchanged: s.blocks_skipped_unchanged,
        blocks_skipped_zero: s.blocks_skipped_zero,
    })
}

/// Byte-by-byte clone limited to `limit` bytes (0 = whole source):
/// every byte is written exactly, block by block. This is the user-visible
/// "byte-by-byte" mode. For a resized partition the caller passes the
/// resized size — note a raw truncated copy may leave the target
/// filesystem needing an OS check/repair, which the UI warns about.
pub fn clone_contents_range(source_path: &str, target_path: &str, limit: u64) -> Result<CloneExecSummary, String> {
    clone_blocks(source_path, target_path, limit, false, false)
}

/// Smart clone (the faster option): up to `limit` bytes, skipping blocks
/// that are already identical on the target and all-zero blocks entirely.
pub fn clone_smart_contents(source_path: &str, target_path: &str, limit: u64) -> Result<CloneExecSummary, String> {
    clone_blocks(source_path, target_path, limit, true, true)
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
    fn smart_clone_resized_skips_zero_and_identical_blocks() {
        let dir = std::env::temp_dir().join(format!("ssdcloner-smart-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.bin");
        let dst = dir.join("dst.bin");
        let block = 1024 * 1024;
        let mut data = Vec::new();
        data.extend(vec![7u8; block]); // block 1: pattern
        data.extend(vec![0u8; block]); // block 2: all zero
        data.extend(vec![9u8; block]); // block 3: pattern (beyond resize limit)
        std::fs::write(&src, &data).unwrap();
        std::fs::write(&dst, vec![0u8; 2 * block]).unwrap(); // wiped (zeroed) target partition
        // Smart clone resized to 2 MiB: block 1 written, block 2 (zero, target already zero) skipped.
        let s = clone_smart_contents(src.to_str().unwrap(), dst.to_str().unwrap(), (2 * block) as u64).unwrap();
        assert_eq!(s.blocks_total, 2);
        assert_eq!(s.blocks_copied, 1);
        assert_eq!(s.blocks_skipped_zero, 1);
        assert_eq!(s.bytes_copied, block as u64);
        let result = std::fs::read(&dst).unwrap();
        assert_eq!(&result[..2 * block], &data[..2 * block]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn exact_range_clone_writes_every_byte_up_to_limit() {
        let dir = std::env::temp_dir().join(format!("ssdcloner-range-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.bin");
        let dst = dir.join("dst.bin");
        let data: Vec<u8> = (0..2_500_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&src, &data).unwrap();
        std::fs::write(&dst, vec![0u8; data.len()]).unwrap();
        let limit = 1_500_000u64;
        let s = clone_contents_range(src.to_str().unwrap(), dst.to_str().unwrap(), limit).unwrap();
        assert_eq!(s.bytes_copied, limit);
        assert_eq!(s.blocks_copied, s.blocks_total);
        let result = std::fs::read(&dst).unwrap();
        assert_eq!(&result[..limit as usize], &data[..limit as usize]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn partition_resize_validation_rules() {
        // 703 GiB source, 400 GiB used, 500 GiB target, resize to 450 GiB: OK.
        let gib = 1024u64 * 1024 * 1024;
        assert!(validate_partition_clone(703 * gib, 400 * gib, 500 * gib, 450 * gib).is_empty());
        // Resize beyond target: rejected.
        assert!(!validate_partition_clone(703 * gib, 400 * gib, 500 * gib, 600 * gib).is_empty());
        // Resize below used space: rejected.
        assert!(validate_partition_clone(703 * gib, 400 * gib, 500 * gib, 300 * gib).iter().any(|e| e.contains("actually used")));
        // Zero size: rejected.
        assert!(!validate_partition_clone(703 * gib, 400 * gib, 500 * gib, 0).is_empty());
    }

    #[test]
    fn smart_clone_zeroes_blocks_over_nonzero_target() {
        // Regression: an all-zero source block must NOT be skipped over
        // non-zero target bytes — the target must end up zero there.
        let dir = std::env::temp_dir().join(format!("ssdcloner-smartzero-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.bin");
        let dst = dir.join("dst.bin");
        std::fs::write(&src, vec![0u8; 1024 * 1024]).unwrap();
        std::fs::write(&dst, vec![0xFFu8; 1024 * 1024]).unwrap();
        let s = clone_smart_contents(src.to_str().unwrap(), dst.to_str().unwrap(), 0).unwrap();
        assert_eq!(s.blocks_copied, 1);
        assert_eq!(s.blocks_skipped_zero, 0);
        assert_eq!(std::fs::read(&dst).unwrap(), vec![0u8; 1024 * 1024]);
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
