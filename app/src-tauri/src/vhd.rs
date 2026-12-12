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

/// Export a dynamic VHDX using the host OS tooling:
/// Windows via the built-in `Convert-VHD` PowerShell cmdlet (Storage or
/// Hyper-V variant; requires elevation — failure is reported verbatim),
/// Linux via `qemu-img` when present. Our fixed-VHD writer provides the
/// intermediate, so this works without linking any external library.
pub fn export_dynamic_vhdx(source_path: &str, dest_path: &str) -> Result<u64, String> {
    if let Some(parent) = Path::new(dest_path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
        }
    }
    #[cfg(windows)]
    {
        let tmp = format!("{}.tmp-fixed.vhd", dest_path);
        let written = export_fixed_vhd(source_path, &tmp)?;
        let script = r#"
$src = $env:SSDCLONER_VHD_SRC
$dst = $env:SSDCLONER_VHD_DST
$cmd = Get-Command Convert-VHD -ErrorAction Stop
if ($cmd.Parameters.ContainsKey('SourcePath')) {
  Convert-VHD -SourcePath $src -DestinationPath $dst -VHDType Dynamic -ErrorAction Stop
} else {
  Convert-VHD -Path $src -DestinationPath $dst -VHDType Dynamic -ErrorAction Stop
}
"#;
        let output = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("SSDCLONER_VHD_SRC", std::fs::canonicalize(&tmp).map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|_| tmp.clone()))
            .env("SSDCLONER_VHD_DST", dest_path)
            .output()
            .map_err(|e| format!("Failed to run PowerShell Convert-VHD: {e}"))?;
        let _ = std::fs::remove_file(&tmp);
        if !output.status.success() {
            return Err(format!(
                "VHDX conversion failed. Convert-VHD requires administrator rights — run SSD Cloner as administrator and retry. Details: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        if !Path::new(dest_path).exists() {
            return Err("VHDX conversion reported success but the destination file was not created.".to_string());
        }
        return Ok(written);
    }
    #[cfg(target_os = "linux")]
    {
        let size = crate::clone_engine::source_size(source_path).unwrap_or(0);
        let output = std::process::Command::new("qemu-img")
            .args(["convert", "-f", "raw", "-O", "vhdx", source_path, dest_path])
            .output()
            .map_err(|e| format!("Failed to run qemu-img (install qemu-utils for VHDX export on Linux): {e}"))?;
        if !output.status.success() {
            return Err(format!("qemu-img VHDX conversion failed: {}", String::from_utf8_lossy(&output.stderr).trim()));
        }
        return Ok(size);
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (source_path, dest_path);
        Err("VHDX export is supported on Windows (Convert-VHD) and Linux (qemu-img) hosts.".to_string())
    }
}

/// Mount a VHD/VHDX/ISO image with the OS (Windows: Mount-DiskImage).
/// Returns the assigned drive letters (e.g. ["E"]) so the user can browse
/// the mounted volume in Explorer. Requires administrator rights on Windows.
pub fn mount_vhd(path: &str) -> Result<Vec<String>, String> {
    #[cfg(windows)]
    {
        let script = r#"
$img = Mount-DiskImage -ImagePath $env:SSDCLONER_MOUNT_IMG -PassThru -ErrorAction Stop
$letters = @()
foreach ($part in ($img | Get-Disk | Get-Partition)) {
  if ($part.DriveLetter) { $letters += [string]$part.DriveLetter }
}
ConvertTo-Json -InputObject @($letters)
"#;
        let output = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("SSDCLONER_MOUNT_IMG", path)
            .output()
            .map_err(|e| format!("Failed to run PowerShell Mount-DiskImage: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "Mount failed (administrator rights are required): {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let letters: Vec<String> = serde_json::from_str(&text).unwrap_or_default();
        return Ok(letters);
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("OS-level image mounting is implemented for Windows (Mount-DiskImage); on Linux/macOS mount the exported VHD with your OS tools (losetup / hdiutil).".to_string())
    }
}

/// Parse the shadow-copy volume path out of `vssadmin create shadow` output.
pub fn parse_shadow_volume(output: &str) -> Option<String> {
    for line in output.lines() {
        if let Some((_, value)) = line.split_once(':') {
            let value = value.trim();
            if value.starts_with(r"\\?\Volume") {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// Create a VSS shadow copy of a volume (Windows `vssadmin`, administrator
/// required) and return its device path, e.g.
/// `\\?\Volume{...}\` — usable as a quiesced source for imaging/cloning
/// while the live volume keeps changing.
pub fn create_shadow_copy(volume: &str) -> Result<String, String> {
    #[cfg(windows)]
    {
        let output = std::process::Command::new("vssadmin")
            .args(["create", "shadow", &format!("/for={}", volume.trim_end_matches('\\'))])
            .output()
            .map_err(|e| format!("Failed to run vssadmin: {e}"))?;
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        if !output.status.success() {
            return Err(format!(
                "Shadow copy creation failed (administrator rights are required): {}",
                text.trim()
            ));
        }
        return parse_shadow_volume(&text)
            .ok_or_else(|| format!("vssadmin succeeded but no shadow volume was found in its output: {text}"));
    }
    #[cfg(not(windows))]
    {
        let _ = volume;
        Err("VSS shadow copies are a Windows facility; use filesystem snapshots (LVM/ZFS/btrfs) on Linux or APFS snapshots on macOS.".to_string())
    }
}

/// Dismount a previously mounted image (Windows: Dismount-DiskImage).
pub fn dismount_vhd(path: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        let script = "Dismount-DiskImage -ImagePath $env:SSDCLONER_MOUNT_IMG -ErrorAction Stop | Out-Null; Write-Output 'ok'";
        let output = std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .env("SSDCLONER_MOUNT_IMG", path)
            .output()
            .map_err(|e| format!("Failed to run PowerShell Dismount-DiskImage: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "Dismount failed (administrator rights are required): {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("OS-level image dismounting is implemented for Windows (Dismount-DiskImage).".to_string())
    }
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
    fn parses_shadow_volume_from_vssadmin_output() {
        let sample = "vssadmin 1.1 - Volume Shadow Copy Service administrative command-line tool\n\
                      Successfully created shadow copy for 'C:\\'\n\
                      Shadow Copy ID: {11111111-2222-3333-4444-555555555555}\n\
                      Shadow Copy Volume Name: \\\\?\\Volume{aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee}\\\n";
        assert_eq!(
            parse_shadow_volume(sample).as_deref(),
            Some(r"\\?\Volume{aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee}\")
        );
        assert!(parse_shadow_volume("no shadow here").is_none());
    }

    #[test]
    fn footer_roundtrip_checksum_and_size() {
        let footer = build_footer(2 * 1024 * 1024 * 1024, &[9u8; 16]);
        assert_eq!(verify_footer(&footer).unwrap(), 2 * 1024 * 1024 * 1024);
        let mut bad = footer;
        bad[40] ^= 0xFF;
        assert!(verify_footer(&bad).is_err());
    }

    #[test]
    #[cfg(windows)]
    fn vhdx_export_is_graceful() {
        // Convert-VHD needs elevation on most machines: accept either a real
        // conversion (elevated) or a clear, honest error (not elevated) —
        // but never a silent fake success without a file.
        let dir = std::env::temp_dir().join(format!("ssdcloner-vhdx-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("raw.img");
        let dest = dir.join("out.vhdx");
        std::fs::write(&src, vec![42u8; 300_000]).unwrap();
        match export_dynamic_vhdx(src.to_str().unwrap(), dest.to_str().unwrap()) {
            Ok(n) => {
                assert_eq!(n, 300_000);
                assert!(dest.exists());
            }
            Err(e) => assert!(e.contains("VHDX") || e.contains("Convert"), "unexpected error: {e}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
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
