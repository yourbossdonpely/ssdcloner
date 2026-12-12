# 02 — Feature matrix (Hasleo ∪ O&O DiskImage → SSD Cloner)

Legend: ✅ working now · 🔶 planned/gated (Phase 2+) · UI = screen exists,
engine pending. Nothing marked ✅ is a stub.

## From O&O DiskImage (primary look)

| Feature | SSD Cloner |
| --- | --- |
| Home with backup-health status card, Data/System badges, "run now" | ✅ |
| Back up your PC / Back up drives (drive & partition cards w/ free-space bars) | ✅ UI + enumeration + `.scimg` image engine (files/disks/partitions/system) |
| Clone & migrate (one-to-one copy to larger/faster drive) | ✅ Validation + dry-run + real raw clone engine (typed CLONE, admin) |
| Prepare recovery (bootable media) | ✅ Recovery-kit builder + boot-test checklist; WinPE creation itself needs MS ADK (detected + guided) |
| One-click imaging | ✅ |
| Jobs & Reports | ✅ job history, export |
| Hardware-independent restore | ✅ Raw-entry restore to any target device/file |
| VHD / VHDX images | ✅ Fixed VHD + dynamic VHDX (via Windows Convert-VHD / Linux qemu-img; elevation may be required) |
| Cloud destination | ✅ Sync-folder/network path destinations; native provider APIs 🔶 |
| Fortress/isolated recovery environment | 🔶 Isolated verify-then-write restore now; vendor-style isolated OS env not cloned |

## From Hasleo Backup Suite

| Feature | SSD Cloner |
| --- | --- |
| System / disk / partition / file backup | ✅ All four via file-manifest or `.scimg` raw image engine |
| Full / incremental / differential | ✅ Files (manifest) and images (`.scimg` chains onto a base image, with deletions) |
| Compression / encryption / splitting | ✅ zlib levels, AES-256-GCM+PBKDF2, `.partNNN` splitting |
| Schedule + retention; drop old versions when storage low | ✅ In-app scheduler (while open) + retention planner |
| Check image integrity | ✅ SHA-256 verify (manifest + .scimg) |
| Mount image | ✅ Browse/extract preview for `.scimg`; OS-level mount for VHD/VHDX/ISO via Windows Mount-DiskImage (elevated app) |
| WinPE emergency media | ✅ Recovery kit + ADK detection/guidance; bootable WinPE build needs external ADK |
| Cloud destination | ✅ WebDAV HTTPS upload (Nextcloud/generic) + sync-folder/network paths; native provider SDKs 🔶 |
| System/disk/partition clone, delta clone/restore | ✅ Disk + partition raw clone incl. delta (changed-block) mode |
| Image protection (block tampering) | ✅ read-only lock on backup files |
| Reusable templates | ✅ save/load named configs (+ schedule) |
| CLI task inspection (`/a tasks`, `/a run`) | ✅ `ssdcloner-cli` (list-disks/backup/image/clone/verify/mount/cloud/shadow), now bundled in installers as a sidecar |

## SSD Cloner originals

- Golden-white theme with generated multi-colour PNG icons. Installers: Windows NSIS (perMachine, elevated; offline WebView2), MSI/macOS DMG/Linux DEB+AppImage via CI matrix.
- In-app signed updates via Tauri updater (GitHub Releases `latest.json`) — wired + automatic; activates when the maintainer sets the signing pubkey (guide/04).
- Dry-run clone plans with serial/capacity safety checks before any write.
- SHA-256 manifest per backup set — portable across Windows/macOS/Linux.
