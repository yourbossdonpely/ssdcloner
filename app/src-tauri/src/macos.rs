//! macOS disk enumeration via `diskutil list -plist`.
//!
//! The plist parsing itself is platform-independent and unit-tested with a
//! captured-shape fixture (this dev machine is Windows, so the live
//! `diskutil` invocation is cfg-gated to macOS and exercised there).

use std::io::Cursor;

use crate::{DiskInfo, PartitionInfo};

type Dict = plist::Dictionary;

fn get_str<'a>(d: &'a Dict, key: &str) -> Option<&'a str> {
    match d.get(key) {
        Some(plist::Value::String(s)) => Some(s.as_str()),
        _ => None,
    }
}

fn get_u64(d: &Dict, key: &str) -> u64 {
    match d.get(key) {
        Some(plist::Value::Integer(i)) => i.as_unsigned().or_else(|| i.as_signed().map(|v| v as u64)).unwrap_or(0),
        Some(plist::Value::Real(r)) => *r as u64,
        _ => 0,
    }
}

fn get_arr<'a>(d: &'a Dict, key: &str) -> &'a [plist::Value] {
    match d.get(key) {
        Some(plist::Value::Array(a)) => a.as_slice(),
        _ => &[],
    }
}

fn as_dict(v: &plist::Value) -> Option<&Dict> {
    match v {
        plist::Value::Dictionary(d) => Some(d),
        _ => None,
    }
}

/// Parse `diskutil list -plist` output into DiskInfos.
/// Raw device paths use the rdisk naming (`/dev/rdisk0s1`) for imaging/cloning.
pub fn parse_diskutil_plist(xml: &str) -> Result<Vec<DiskInfo>, String> {
    let value: plist::Value =
        plist::Value::from_reader(Cursor::new(xml.as_bytes())).map_err(|e| format!("Cannot parse diskutil plist: {e}"))?;
    let root = as_dict(&value).ok_or_else(|| "Unexpected diskutil plist (root is not a dictionary)".to_string())?;

    let mut disks = Vec::new();
    for disk_val in get_arr(root, "AllDisksAndPartitions") {
        let Some(disk) = as_dict(disk_val) else { continue };
        let id = get_str(disk, "DeviceIdentifier").unwrap_or("").to_string();
        if id.is_empty() {
            continue;
        }
        let mut partitions = Vec::new();
        let mut is_system = false;
        for part_val in get_arr(disk, "Partitions") {
            let Some(part) = as_dict(part_val) else { continue };
            let part_id = get_str(part, "DeviceIdentifier").unwrap_or("").to_string();
            let mount = get_str(part, "MountPoint").unwrap_or("");
            if mount == "/" {
                is_system = true;
            }
            partitions.push(PartitionInfo {
                name: {
                    let name = get_str(part, "VolumeName").unwrap_or("");
                    if name.is_empty() {
                        get_str(part, "Content").unwrap_or("Partition").to_string()
                    } else {
                        name.to_string()
                    }
                },
                size_bytes: get_u64(part, "Size"),
                free_bytes: 0, // diskutil list does not report free space
                drive_letter: None,
                is_system: mount == "/",
                device_path: if part_id.is_empty() {
                    None
                } else {
                    Some(format!("/dev/r{}", part_id))
                },
            });
        }
        let content = get_str(disk, "Content").unwrap_or("");
        disks.push(DiskInfo {
            name: if content.is_empty() {
                format!("Disk {}", id)
            } else {
                format!("{} ({})", id, content)
            },
            id,
            size_bytes: get_u64(disk, "Size"),
            used_bytes: 0,
            is_system,
            serial: None,
            partitions,
        });
    }
    Ok(disks)
}

#[cfg(target_os = "macos")]
pub fn list_disks_macos() -> Result<Vec<DiskInfo>, String> {
    let output = std::process::Command::new("diskutil")
        .args(["list", "-plist"])
        .output()
        .map_err(|e| format!("Failed to run diskutil: {e}"))?;
    if !output.status.success() {
        return Err(format!("diskutil failed: {}", String::from_utf8_lossy(&output.stderr)));
    }
    let xml = String::from_utf8_lossy(&output.stdout);
    parse_diskutil_plist(&xml)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Shape-accurate excerpt of `diskutil list -plist` output.
    const FIXTURE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
 <key>AllDisksAndPartitions</key>
 <array>
  <dict>
   <key>Content</key><string>GUID_partition_scheme</string>
   <key>DeviceIdentifier</key><string>disk0</string>
   <key>Size</key><integer>500106813440</integer>
   <key>Partitions</key>
   <array>
    <dict>
     <key>Content</key><string>EFI</string>
     <key>DeviceIdentifier</key><string>disk0s1</string>
     <key>Size</key><integer>209715200</integer>
    </dict>
    <dict>
     <key>Content</key><string>APFS</string>
     <key>DeviceIdentifier</key><string>disk0s2</string>
     <key>MountPoint</key><string>/</string>
     <key>Size</key><integer>494921359360</integer>
     <key>VolumeName</key><string>Macintosh HD</string>
    </dict>
   </array>
  </dict>
  <dict>
   <key>Content</key><string>GUID_partition_scheme</string>
   <key>DeviceIdentifier</key><string>disk2</string>
   <key>Size</key><integer>2000398934016</integer>
   <key>Partitions</key>
   <array>
    <dict>
     <key>Content</key><string>Microsoft Basic Data</string>
     <key>DeviceIdentifier</key><string>disk2s1</string>
     <key>MountPoint</key><string>/Volumes/Backup</string>
     <key>Size</key><integer>2000397729792</integer>
     <key>VolumeName</key><string>Backup</string>
    </dict>
   </array>
  </dict>
 </array>
</dict>
</plist>"#;

    #[test]
    fn parses_diskutil_plist_fixture() {
        let disks = parse_diskutil_plist(FIXTURE).unwrap();
        assert_eq!(disks.len(), 2);
        assert_eq!(disks[0].id, "disk0");
        assert_eq!(disks[0].size_bytes, 500_106_813_440);
        assert!(disks[0].is_system);
        assert_eq!(disks[0].partitions.len(), 2);
        assert_eq!(disks[0].partitions[1].name, "Macintosh HD");
        assert_eq!(disks[0].partitions[1].device_path.as_deref(), Some("/dev/rdisk0s2"));
        assert!(!disks[1].is_system);
        assert_eq!(disks[1].partitions[0].size_bytes, 2_000_397_729_792);
    }

    #[test]
    fn rejects_garbage_plist() {
        assert!(parse_diskutil_plist("not a plist").is_err());
    }
}
