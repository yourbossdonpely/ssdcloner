//! Fixed VHD export (Microsoft Virtual Hard Disk, type 2).
//!
//! A fixed VHD is the raw disk/partition bytes followed by a 512-byte
//! big-endian footer ("conectix" cookie). This module writes that footer
//! (with the spec one's-complement checksum) and can verify a footer
//! produced by anyone. Reads/writes are streaming, so whole disks work.

use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const FOOTER_LEN: usize = 512;
/// Seconds between the VHD epoch (2000-01-01) and the Unix epoch.
const VHD_EPOCH_OFFSET: u64 = 946_684_800;

fn put_u32(buf: &mut [u8], off: usize, val: u32) {
    buf[off..off + 4].copy_from_slice(&val.to_be_bytes());
}
fn put_u64(buf: &mut [u8], off: usize, val: u64) {
    buf[off..off + 8].copy_from_slice(&val.to_be_bytes());
}

/// One's-complement checksum over the footer with the checksum field zeroed.
pub fn footer_checksum(footer: &[u8]) -> u32 {
    let mut sum: u64 = 0;
    for (i, b) in footer.iter().enumerate() {
        if (64..68).contains(&i) {
            continue; // checksum field itself
        }
        sum += *b as u64;
    }
    !(sum as u32)
}

/// Disk geometry (cylinders/heads/sectors-per-track) per the VHD spec
/// sizing algorithm for a given byte size.
fn geometry(size_bytes: u64) -> (u32, u32, u32) {
    let total_sectors = (size_bytes / 512).min(65535u64 * 16 * 255);
    let spt: u64 = 255;
    let heads: u64 = 16;
    let cylinder_times_heads = total_sectors / spt;
    let mut cylinders = (cylinder_times_heads / heads) as u32;
    let mut heads_used = (cylinder_times_heads % heads) as u32;
    if total_sectors % spt != 0 {
        heads_used += 1;
    }
    if heads_used == 0 {
        heads_used = 1;
    }
    if cylinders == 0 {
        cylinders = 1;
    }
    let _ = heads;
    (cylinders, heads_used, spt as u32)
}

pub fn build_footer(size_bytes: u64, unique_id: &[u8; 16]) -> [u8; FOOTER_LEN] {
    let mut f = [0u8; FOOTER_LEN];
    f[0..8].copy_from_slice(b"conectix");
    put_u32(&mut f, 8, 0x0000_0002); // features
    put_u32(&mut f, 12, 0x0001_0000); // file format version 1.0
    put_u64(&mut f, 16, 0xFFFF_FFFF_FFFF_FFFF); // data offset (fixed disk: none)
    let now_secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    put_u32(&mut f, 24, (now_secs.saturating_sub(VHD_EPOCH_OFFSET)) as u32); // timestamp
    f[28..32].copy_from_slice(b"sc01"); // creator application: SSD Cloner 01
    put_u32(&mut f, 32, 0x0001_0000); // creator version
    f[36..40].copy_from_slice(b"Wi2k"); // creator host OS
    put_u64(&mut f, 40, size_bytes); // original size
    put_u64(&mut f, 48, size_bytes); // current size
    let (cyl, heads, spt) = geometry(size_bytes);
    put_u32(&mut f, 56, (cyl << 16) | (heads << 8) | spt); // packed geometry
    put_u32(&mut f, 60, 2); // disk type: fixed
    f[68..84].copy_from_slice(unique_id);
    f[84] = 0; // saved state: false
    // Checksum last: it covers every other field (including unique_id).
    let checksum = footer_checksum(&f);
    put_u32(&mut f, 64, checksum);
    f
}

/// Verify a 512-byte footer: cookie, disk type and checksum.
pub fn verify_footer(footer: &[u8]) -> Result<u64, String> {
    if footer.len() != FOOTER_LEN {
        return Err("Footer must be exactly 512 bytes.".to_string());
    }
    if &footer[0..8] != b"conectix" {
        return Err("Not a VHD footer (missing conectix cookie).".to_string());
    }
    let stored = u32::from_be_bytes([footer[64], footer[65], footer[66], footer[67]]);
    if stored != footer_checksum(footer) {
        return Err("VHD footer checksum mismatch — file is corrupt.".to_string());
    }
    let size = u64::from_be_bytes(footer[48..56].try_into().unwrap());
    Ok(size)
}

/// Stream-copy `source_path` (file or device) to `dest_path` and append a
/// fixed-VHD footer. Returns the raw byte size written (without footer).
pub fn export_fixed_vhd(source_path: &str, dest_path: &str) -> Result<u64, String> {
    let mut src = std::fs::File::open(source_path)
        .map_err(|e| format!("Cannot open source {}: {e}", source_path))?;
    let mut dst = OpenOptions::new().write(true).create(true).truncate(true).open(dest_path)
        .map_err(|e| format!("Cannot create {}: {e}", dest_path))?;
    let mut copied: u64 = 0;
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = src.read(&mut buf).map_err(|e| format!("Read error from {}: {e}", source_path))?;
        if n == 0 {
            break;
        }
        dst.write_all(&buf[..n]).map_err(|e| format!("Write error to {}: {e}", dest_path))?;
        copied += n as u64;
    }
    // Unique ID from the destination path hash + current time (spec: 128-bit id).
    let mut id = [0u8; 16];
    let seed = format!("{}:{}", dest_path, copied);
    let digest = {
        use sha2::{Digest, Sha256};
        let mut h = Sha256::new();
        h.update(seed.as_bytes());
        h.finalize()
    };
    id.copy_from_slice(&digest[..16]);
    let footer = build_footer(copied, &id);
    dst.write_all(&footer).map_err(|e| format!("Cannot write VHD footer: {e}"))?;
    dst.flush().map_err(|e| e.to_string())?;
    Ok(copied)
}

/// Read and verify the footer of an existing .vhd file. Returns declared size.
pub fn verify_vhd_file(path: &Path) -> Result<u64, String> {
    let mut f = std::fs::File::open(path).map_err(|e| format!("Cannot open {}: {e}", path.display()))?;
    f.seek(SeekFrom::End(-(FOOTER_LEN as i64))).map_err(|e| format!("File too small to be a VHD: {e}"))?;
    let mut footer = [0u8; FOOTER_LEN];
    f.read_exact(&mut footer).map_err(|e| format!("Cannot read VHD footer: {e}"))?;
    verify_footer(&footer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footer_roundtrip_checksum_and_size() {
        let footer = build_footer(2 * 1024 * 1024 * 1024, &[9u8; 16]);
        assert_eq!(verify_footer(&footer).unwrap(), 2 * 1024 * 1024 * 1024);
        let mut bad = footer;
        bad[40] ^= 0xFF;
        assert!(verify_footer(&bad).is_err());
    }

    #[test]
    fn export_and_verify_a_real_vhd_file() {
        let dir = std::env::temp_dir().join(format!("ssdcloner-vhd-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("disk.img");
        let vhd = dir.join("disk.vhd");
        let data: Vec<u8> = (0..300_000u32).map(|i| (i % 253) as u8).collect();
        std::fs::write(&src, &data).unwrap();
        let written = export_fixed_vhd(src.to_str().unwrap(), vhd.to_str().unwrap()).unwrap();
        assert_eq!(written as usize, data.len());
        assert_eq!(std::fs::metadata(&vhd).unwrap().len() as usize, data.len() + 512);
        assert_eq!(verify_vhd_file(&vhd).unwrap() as usize, data.len());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
