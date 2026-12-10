# 02 — Feature matrix (Hasleo ∪ O&O DiskImage → SSD Cloner)

Legend: ✅ working now · 🔶 planned/gated (Phase 2+) · UI = screen exists,
engine pending. Nothing marked ✅ is a stub.

## From O&O DiskImage (primary look)

| Feature | SSD Cloner |
| --- | --- |
| Home with backup-health status card, Data/System badges, "run now" | ✅ |
| Back up your PC / Back up drives (drive & partition cards w/ free-space bars) | ✅ UI + disk enumeration; file-scope engine ✅, image engine 🔶 |
| Clone & migrate (one-to-one copy to larger/faster drive) | ✅ validation + dry-run plan; raw engine 🔶 gated |
| Prepare recovery (bootable media) | ✅ guidance + boot-test checklist; media builder 🔶 |
| One-click imaging | ✅ UI; executes file backup now, image 🔶 |
| Jobs & Reports | ✅ job history, export |
| Hardware-independent restore | 🔶 Phase 2 (driver injection is OS-specific) |
| VHD / VHDX images | 🔶 Phase 2+ |
| Cloud destination | 🔶 Phase 2+ (destination field exists) |
| Fortress/isolated recovery environment | 🔶 Phase 2+ |

## From Hasleo Backup Suite

| Feature | SSD Cloner |
| --- | --- |
| System / disk / partition / file backup | ✅ files; 🔶 system/disk/partition image engine |
| Full / incremental / differential | ✅ (manifest-based change detection) |
| Compression / encryption / splitting | 🔶 Phase 2 (fields + plan shown; not silently faked) |
| Schedule + retention; drop old versions when storage low | ✅ retention logic + UI |
| Check image integrity | ✅ SHA-256 verify |
| Mount image | 🔶 Phase 2+ |
| WinPE emergency media | ✅ Windows guidance/checklist; builder 🔶 |
| System/disk/partition clone, delta clone/restore | 🔶 validation now; engine 🔶 |
| Image protection (block tampering) | ✅ read-only lock on backup files |
| Reusable templates | ✅ save/load named configs |
| CLI task inspection (`/a tasks`, `/a run`) | 🔶 Phase 2 (Tauri commands are the internal API) |

## SSD Cloner originals

- Gold-on-black theme, Tauri 2 cross-platform installers (NSIS/MSI, DMG, DEB/AppImage).
- In-app signed updates via Tauri updater (GitHub Releases `latest.json`).
- Dry-run clone plans with serial/capacity safety checks before any write.
- SHA-256 manifest per backup set — portable across Windows/macOS/Linux.
