//! ssdcloner-cli — command-line front-end to the SSD Cloner engines
//! (same Rust code as the desktop app: backup, imaging, clone, verify).
//!
//!   ssdcloner-cli list-disks
//!   ssdcloner-cli backup --dest D:\Backups\docs --mode full C:\Docs
//!   ssdcloner-cli image create --dest backup.scimg --compression standard --password pw --split 700 D:\Docs
//!   ssdcloner-cli image verify backup.scimg --password pw
//!   ssdcloner-cli image list backup.scimg
//!   ssdcloner-cli image restore backup.scimg --target D:\Restored --password pw
//!   ssdcloner-cli clone --source 0 --target 1 --dry-run
//!   ssdcloner-cli clone --source 0 --target 1 --confirm CLONE
//!   ssdcloner-cli clone-partition --source '\\.\D:' --target '\\.\E:' --confirm CLONE
//!   ssdcloner-cli vhd export-disk 1 D:\disk.vhd

use ssd_cloner_lib::{clone_engine, image, vhd, DiskInfo, FileBackupRequest};

const USAGE: &str = "\
SSD Cloner by Don PELY — CLI
Commands:
  list-disks
  backup --dest DIR [--mode full|incremental|differential] [--prev manifest.json] SOURCE...
  image create --dest FILE.scimg [--compression none|fast|standard|maximum] [--password PW] [--split MB] [--raw DEVICE]... SOURCE...
  image verify FILE [--password PW]
  image list FILE
  image restore FILE --target DIR [--password PW] [--entry PATH] [--overwrite]
  image restore-raw FILE --entry PATH --target-device DEV --confirm CLONE [--password PW]
  clone --source ID --target ID [--dry-run | --confirm CLONE] [--mode smart|exact] [--delta=smart]
  clone-partition --source DEV --target DEV --confirm CLONE [--mode smart|exact] [--resize-gib N] [--used-gib N] [--target-gib N]
  vhd export-disk DISK_ID DEST.vhd
  vhd export-path SOURCE DEST.vhd
  vhd export-vhdx-disk DISK_ID DEST.vhdx
  vhd export-vhdx-path SOURCE DEST.vhdx
  mount IMAGE_PATH            (Windows: Mount-DiskImage, admin required)
  unmount IMAGE_PATH
  cloud upload --url URL --user USER --pass PASS --file PATH   (WebDAV PUT)
  shadow VOLUME                (Windows VSS snapshot, admin required)
  version";

fn value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == flag).map(|w| w[1].clone())
}
fn flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}
fn positional_after(args: &[String], cmd: &str) -> Vec<String> {
    // everything after the subcommand token(s) that is not a --flag value
    let start = args.iter().position(|a| a == cmd).map(|i| i + 1).unwrap_or(args.len());
    let mut out = Vec::new();
    let mut i = start;
    while i < args.len() {
        let a = &args[i];
        if a.starts_with("--") {
            if !a.contains('=') && i + 1 < args.len() && !args[i + 1].starts_with("--") {
                i += 2; // skip flag value
                continue;
            }
            i += 1;
            continue;
        }
        out.push(a.clone());
        i += 1;
    }
    out
}
fn all_values(args: &[String], flag_name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 1 < args.len() {
        if args[i] == flag_name {
            out.push(args[i + 1].clone());
            i += 2;
        } else {
            i += 1;
        }
    }
    out
}

fn find_disk(id: &str) -> Result<DiskInfo, String> {
    let disks = ssd_cloner_lib::list_disks_impl()?;
    disks.into_iter().find(|d| d.id == id).ok_or_else(|| format!("Disk id '{id}' not found. Run: ssdcloner-cli list-disks"))
}

fn gib(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / 1024f64.powi(3))
}

fn run() -> Result<i32, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" || args[0] == "help" {
        println!("{USAGE}");
        return Ok(0);
    }
    match args[0].as_str() {
        "version" => {
            println!("SSD Cloner by Don PELY CLI {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        "list-disks" => {
            for d in ssd_cloner_lib::list_disks_impl()? {
                println!(
                    "disk {}  {}  {}  serial={}  system={}",
                    d.id, d.name, gib(d.size_bytes), d.serial.as_deref().unwrap_or("-"), d.is_system
                );
                for p in &d.partitions {
                    println!(
                        "  partition {}  {}  free={}  device={}",
                        p.name, gib(p.size_bytes), gib(p.free_bytes), p.device_path.as_deref().unwrap_or("-")
                    );
                }
            }
            Ok(0)
        }
        "backup" => {
            let dest = value(&args, "--dest").ok_or("backup requires --dest DIR")?;
            let mode = value(&args, "--mode").unwrap_or_else(|| "full".into());
            let sources = positional_after(&args, "backup");
            if sources.is_empty() {
                return Err("backup requires at least one SOURCE path".into());
            }
            let s = ssd_cloner_lib::run_file_backup_impl(FileBackupRequest {
                sources,
                dest,
                mode,
                previous_manifest: value(&args, "--prev"),
            })?;
            println!("copied {} file(s) ({}), skipped {} unchanged. Manifest: {}", s.files_copied, gib(s.bytes_copied), s.files_skipped, s.manifest_path);
            Ok(0)
        }
        "image" if args.get(1).map(|s| s.as_str()) == Some("create") => {
            let dest = value(&args, "--dest").ok_or("image create requires --dest FILE.scimg")?;
            let sources = positional_after(&args, "create");
            let summary = image::create_image(image::CreateImageRequest {
                sources,
                raw_sources: all_values(&args, "--raw"),
                dest,
                compression: value(&args, "--compression").unwrap_or_else(|| "none".into()),
                password: value(&args, "--password"),
                split_mb: value(&args, "--split").and_then(|v| v.parse().ok()).unwrap_or(0),
                mode: value(&args, "--mode").unwrap_or_else(|| "full".into()),
                base_image: value(&args, "--base"),
            })?;
            println!("image created: {} entr{} ({} plain -> {} stored)", summary.entries, if summary.entries == 1 { "y" } else { "ies" }, gib(summary.bytes_plain), gib(summary.bytes_stored));
            for p in &summary.parts {
                println!("  part: {p}");
            }
            Ok(0)
        }
        "image" if args.get(1).map(|s| s.as_str()) == Some("verify") => {
            let file = positional_after(&args, "verify").into_iter().next().ok_or("image verify requires FILE")?;
            let r = image::verify_image(&file, value(&args, "--password").as_deref())?;
            println!("verified {}/{} entries ({} checked), failed: {:?}", r.ok_entries, r.entries, gib(r.bytes_checked), r.failed_entries);
            if r.failed_entries.is_empty() { Ok(0) } else { Ok(1) }
        }
        "image" if args.get(1).map(|s| s.as_str()) == Some("list") => {
            let file = positional_after(&args, "list").into_iter().next().ok_or("image list requires FILE")?;
            let h = image::open_image(&file)?.header;
            println!("compression={} encrypted={} entries={}", h.compression, h.encrypted, h.entries.len());
            for e in &h.entries {
                println!("  {} [{}] {} sha256={}", e.path, e.kind, gib(e.size), &e.sha256[..12.min(e.sha256.len())]);
            }
            Ok(0)
        }
        "image" if args.get(1).map(|s| s.as_str()) == Some("restore") => {
            let file = positional_after(&args, "restore").into_iter().next().ok_or("image restore requires FILE")?;
            let target = value(&args, "--target").ok_or("image restore requires --target DIR")?;
            let r = image::extract_image(&file, value(&args, "--password").as_deref(), &target, value(&args, "--entry").as_deref(), flag(&args, "--overwrite"))?;
            println!("restored {} entries ({}), skipped {} existing.", r.written, gib(r.bytes_written), r.skipped_existing);
            Ok(0)
        }
        "image" if args.get(1).map(|s| s.as_str()) == Some("restore-raw") => {
            let file = positional_after(&args, "restore-raw").into_iter().next().ok_or("image restore-raw requires FILE")?;
            let entry = value(&args, "--entry").ok_or("image restore-raw requires --entry PATH")?;
            let dev = value(&args, "--target-device").ok_or("image restore-raw requires --target-device DEV")?;
            clone_engine::require_confirmation(&value(&args, "--confirm").unwrap_or_default())?;
            let n = image::restore_raw_entry(&file, value(&args, "--password").as_deref(), &entry, &dev)?;
            println!("raw entry restored: {} written to {}", gib(n), dev);
            Ok(0)
        }
        "clone" => {
            let source_id = value(&args, "--source").ok_or("clone requires --source ID")?;
            let target_id = value(&args, "--target").ok_or("clone requires --target ID")?;
            let source = find_disk(&source_id)?;
            let target = find_disk(&target_id)?;
            let errors = ssd_cloner_lib::validate_clone_plan(&source, &target);
            if flag(&args, "--dry-run") {
                if errors.is_empty() {
                    println!("dry-run OK: {} ({}) -> {} ({})", source.name, gib(source.size_bytes), target.name, gib(target.size_bytes));
                    return Ok(0);
                }
                for e in &errors {
                    println!("unsafe: {e}");
                }
                return Ok(1);
            }
            let confirm = value(&args, "--confirm").unwrap_or_default();
            let mode_owned = value(&args, "--mode").unwrap_or_else(|| if flag(&args, "--delta") { "smart".into() } else { "exact".into() });
            let s = ssd_cloner_lib::do_execute_disk_clone_mode(&source, &target, &confirm, &mode_owned)?;
            println!("{} clone: {} copied, {}/{} blocks written ({} unchanged skipped, {} zero skipped)", mode_owned, gib(s.bytes_copied), s.blocks_copied, s.blocks_total, s.blocks_skipped_unchanged, s.blocks_skipped_zero);
            Ok(0)
        }
        "clone-partition" => {
            let source = value(&args, "--source").ok_or("clone-partition requires --source DEV")?;
            let target = value(&args, "--target").ok_or("clone-partition requires --target DEV")?;
            let confirm = value(&args, "--confirm").unwrap_or_default();
            let mode_owned = value(&args, "--mode").unwrap_or_else(|| if flag(&args, "--delta") { "smart".into() } else { "exact".into() });
            let gib_bytes = |flag_name: &str| -> u64 {
                value(&args, flag_name).and_then(|v| v.parse::<f64>().ok()).map(|g| (g * 1024f64.powi(3)) as u64).unwrap_or(0)
            };
            let s = ssd_cloner_lib::do_clone_partition_ex(
                &source, &target, &confirm, &mode_owned,
                gib_bytes("--resize-gib"), gib_bytes("--used-gib"), gib_bytes("--target-gib"),
            )?;
            println!("{} partition clone: {} copied, {}/{} blocks written ({} unchanged skipped, {} zero skipped) ({} -> {})", mode_owned, gib(s.bytes_copied), s.blocks_copied, s.blocks_total, s.blocks_skipped_unchanged, s.blocks_skipped_zero, source, target);
            Ok(0)
        }
        "vhd" if args.get(1).map(|s| s.as_str()) == Some("export-disk") => {
            let rest = positional_after(&args, "export-disk");
            if rest.len() < 2 {
                return Err("usage: vhd export-disk DISK_ID DEST.vhd".into());
            }
            let src = clone_engine::resolve_disk_device(&rest[0]);
            let n = vhd::export_fixed_vhd(&src, &rest[1])?;
            println!("fixed VHD written: {} ({} raw bytes + footer)", rest[1], gib(n));
            Ok(0)
        }
        "vhd" if args.get(1).map(|s| s.as_str()) == Some("export-path") => {
            let rest = positional_after(&args, "export-path");
            if rest.len() < 2 {
                return Err("usage: vhd export-path SOURCE DEST.vhd".into());
            }
            let n = vhd::export_fixed_vhd(&rest[0], &rest[1])?;
            println!("fixed VHD written: {} ({} raw bytes + footer)", rest[1], gib(n));
            Ok(0)
        }
        "vhd" if args.get(1).map(|s| s.as_str()) == Some("export-vhdx-disk") => {
            let rest = positional_after(&args, "export-vhdx-disk");
            if rest.len() < 2 {
                return Err("usage: vhd export-vhdx-disk DISK_ID DEST.vhdx".into());
            }
            let src = clone_engine::resolve_disk_device(&rest[0]);
            let n = vhd::export_dynamic_vhdx(&src, &rest[1])?;
            println!("dynamic VHDX written: {} ({} raw bytes)", rest[1], gib(n));
            Ok(0)
        }
        "vhd" if args.get(1).map(|s| s.as_str()) == Some("export-vhdx-path") => {
            let rest = positional_after(&args, "export-vhdx-path");
            if rest.len() < 2 {
                return Err("usage: vhd export-vhdx-path SOURCE DEST.vhdx".into());
            }
            let n = vhd::export_dynamic_vhdx(&rest[0], &rest[1])?;
            println!("dynamic VHDX written: {} ({} raw bytes)", rest[1], gib(n));
            Ok(0)
        }
        "mount" => {
            let path = positional_after(&args, "mount").into_iter().next().ok_or("mount requires IMAGE_PATH")?;
            let letters = vhd::mount_vhd(&path)?;
            println!("mounted {} -> drive(s): {}", path, if letters.is_empty() { "(no letter assigned)".to_string() } else { letters.join(", ") });
            Ok(0)
        }
        "unmount" => {
            let path = positional_after(&args, "unmount").into_iter().next().ok_or("unmount requires IMAGE_PATH")?;
            vhd::dismount_vhd(&path)?;
            println!("dismounted {path}");
            Ok(0)
        }
        "cloud" if args.get(1).map(|s| s.as_str()) == Some("upload") => {
            let url = value(&args, "--url").ok_or("cloud upload requires --url")?;
            let file = value(&args, "--file").ok_or("cloud upload requires --file PATH")?;
            let n = ssd_cloner_lib::cloud::upload_file_webdav(
                &url,
                &value(&args, "--user").unwrap_or_default(),
                &value(&args, "--pass").unwrap_or_default(),
                &file,
            )?;
            println!("uploaded {} to {}", gib(n), url);
            Ok(0)
        }
        "shadow" => {
            let volume = positional_after(&args, "shadow").into_iter().next().ok_or("shadow requires VOLUME (e.g. C:)")?;
            let path = vhd::create_shadow_copy(&volume)?;
            println!("shadow copy created: {path}");
            Ok(0)
        }
        _ => {
            eprintln!("{USAGE}");
            Err(format!("Unknown command: {}", args.join(" ")))
        }
    }
}

fn main() {
    match run() {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
