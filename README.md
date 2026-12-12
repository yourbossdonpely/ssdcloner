# SSD Cloner by Don PELY

<p align="center">
  <img src="app/app-icon.png" alt="SSD Cloner by Don PELY logo — gold external drive with a clock face, pink second hand, transparent background" width="220" />
</p>
<p align="center"><strong>Backup · Imaging · Cloning · Migration — on time, every time.</strong></p>

Cross-platform desktop app for backup, disk imaging, cloning and migration —
built with **Tauri 2** (Rust host + React UI), released under **GPL-3.0**.

Inspired by the feature sets of Hasleo Backup Suite and O&O DiskImage
(reference look: O&O-style sidebar home), implemented as an original
clean-room codebase. See `guide/01-vision-and-clean-room.md` for the exact
boundaries — no proprietary source, screenshots, or artwork from those
products are included.

## ⚠️ Development rule — 100x first, always

**Nothing in this project is built without going through the 100x system.**
Every code change, fix, redesign, or release must run under the vendored
100x Engineer skill (`tools/100x-engineer-skill/`, invoked as `/100x-solo`
in this repo — solo mode: the coding model builds and judges itself):

1. Pre-flight brief + must-not-break properties recorded first.
2. Logic changes follow test-first development; safety properties are
   registered in the verify ledger (`verify/ledger.tsv`) and must hold.
3. UI changes are screenshot-QA'd against `theme-design/` before release.
4. `100x solo check` + full test suites must pass before any release.

This is notarized here as a standing project rule. Workflow detail:
`guide/10-100x-workflow.md`. Design language for all UI work:
[`theme-design/`](theme-design/README.md).

## Screenshots

<p align="center">
  <img src="docs/screenshots/home.png" alt="SSD Cloner Home — frosted-glass dashboard with mirrored backup activity chart and Summary rail" width="760" />
</p>
<p align="center">
  <img src="docs/screenshots/backup.png" alt="Backup page with health banner, segmented controls and GUI pickers" width="760" />
</p>
<p align="center">
  <img src="docs/screenshots/clone.png" alt="Clone and migrate page with partition picker cards and Smart/Byte-by-byte methods" width="760" />
</p>
<p align="center">
  <img src="docs/screenshots/settings.png" alt="Settings with iOS-style switches and blue primary action" width="760" />
</p>

## Menu & all features

The sidebar has **7 main tabs + About + Settings (9 items, 9 pages)** — permanent, no Collapse.
**25 features** gathered from Hasleo Backup Suite + O&O DiskImage (+ our originals),
tracked row-by-row in `guide/02-feature-matrix.md`:

| Tab | Features on it |
| --- | --- |
| **Home** | Mirrored activity chart at the top, action cards, Summary rail (last backup, scheduled, storage) |
| **Backup** | Health banner, System / Disk / Partition / File scopes; Full, Incremental, Differential; compression, encryption, splitting; schedule; destination; templates |
| **Clone & migrate** | Disk + partition clone with resizable target size, Smart/Byte-by-byte methods, wipe-warning popup, serial verification, dry-run |
| **Restore** | Restore from manifests and `.scimg` images, raw-entry restore, integrity check before restore |
| **Reports** | Job history, status, export report |
| **Recovery** | Recovery kit builder, boot-test checklist |
| **Tools** | Check image (SHA-256), templates, image protection, retention planner, VHD/VHDX export |
| **Settings** | Automatic updates (on launch + every 6h), manual check, notifications, theme |
| **About** | App name, version, GPL-3.0 licence |

Still pending (honest list in guide/02): OS-driver image mounting, native
cloud-provider APIs, delta clone optimisation, VSS-snapshot imaging.

## Features (status — honest, verified)

| Feature | Status |
| --- | --- |
| Home dashboard (backup health, run-now, action cards) | ✅ Implemented |
| Disk / partition enumeration (Windows `Get-Disk`, Linux `lsblk`, macOS `diskutil`) | ✅ Implemented (macOS live-device test pending) |
| File & folder backup (full / incremental / differential, SHA-256 manifest) | ✅ Implemented + tested |
| Disk / partition / system image backup (`.scimg`, compression, AES-256 encryption, splitting) | ✅ Implemented + tested |
| Restore files from a backup manifest (with checksum verification) | ✅ Implemented + tested |
| Restore image files / raw disk entry to any target device (hardware-independent) | ✅ Implemented + tested |
| Check / verify backup image integrity (SHA-256) | ✅ Implemented + tested |
| Browse image entries (mount preview) | ✅ Implemented (OS-level driver mount 🔶) |
| Clone & migrate — safety validation + dry-run plan | ✅ Implemented + tested |
| Raw disk-to-disk and partition-to-partition clone (typed `CLONE` confirmation, admin required) | ✅ Implemented + tested (file-level + dry-run on real disks; physical boot test still advised) |
| Resizable partition clone (shrink to fit a smaller target, ≥ used space) + Smart/Byte-by-byte modes | ✅ Implemented + tested (CLI smoke: refusal below used space, smart & exact resized clones byte-verified) |
| Native folder/file picker dialogs (destinations, manifests, images) | ✅ Implemented (Tauri dialog plugin; desktop app) |
| Scheduling & retention (incl. remove-old-when-low) | ✅ In-app scheduler (while app open) + retention logic, tested |
| Templates, image protection (read-only lock), reports/export | ✅ Implemented |
| Recovery kit builder (portable app copy + manifest + WinPE/ADK guidance & detection) | ✅ Implemented |
| Export disk to fixed VHD | ✅ Implemented + tested |
| Export disk to dynamic VHDX (Windows Convert-VHD / Linux qemu-img) | ✅ Implemented (elevation required on Windows; graceful error otherwise) |
| Desktop notifications on job completion (opt-in, Settings) | ✅ Implemented + tested |
| Disk enumeration on macOS (`diskutil list -plist` parser) | ✅ Parser implemented + unit-tested with fixture (live Mac test pending) |
| Delta (changed-block) clone | ✅ Implemented + tested |
| Incremental/differential `.scimg` image chains (with deletions) | ✅ Implemented + tested |
| CLI (`ssdcloner-cli`: list-disks, backup, image create/verify/restore, clone) | ✅ Implemented + smoke-tested |
| Network/cloud-folder destinations (SMB path, OneDrive/Google Drive sync folder as destination) | ✅ Works as destination path; native cloud-provider APIs 🔶 |
| In-app updates (check → download → install, Tauri updater plugin) | ✅ Automatic on launch + every 6h (Settings toggle); needs one-time maintainer signing key, zero effort for users |
| Installers: Windows NSIS/MSI, macOS DMG, Linux DEB/AppImage | ✅ Tauri bundler configured; CI matrix in `guide/04-...` |

## Download / install

Latest builds are published on the **Releases** page of this repository.
Windows: run the `SSD Cloner by Don PELY` setup (`.exe` NSIS or `.msi`) —
a normal installer (license → install folder → Install → Finish) with the
WebView2 runtime embedded, so it works fully offline and needs no other
installs. The app then **updates itself automatically** (checks on launch
and every 6 hours, installs signed updates in the background) — users
never download updates manually. macOS: `.dmg`. Linux: `.deb` / `.AppImage`.

## In-app updates

The app checks the GitHub Releases `latest.json` through the Tauri updater
plugin: **Settings → Check for updates** downloads and installs signed
updates in-app. Maintainers: generate the signing keypair once with
`tools/generate-updater-key.ps1`, put the public key in
`app/src-tauri/tauri.conf.json` (`plugins.updater.pubkey`, set
`active: true`), keep the private key **outside git** forever, and sign
release bundles with `TAURI_SIGNING_PRIVATE_KEY`. Full steps in
`guide/04-installers-and-updates.md`.

## Build from source

Prerequisites: Node 22+, Rust stable, plus Tauri 2 platform deps
(Windows: WebView2 + MSVC; macOS: Xcode CLT; Linux: `webkit2gtk-4.1`,
`libsoup-3.0`, `librsvg2`, etc. — see Tauri docs).

```powershell
cd app
npm install
npm test            # frontend unit tests (Vitest)
npm run build       # frontend production build
cargo test --manifest-path src-tauri/Cargo.toml   # Rust unit tests
npm run tauri dev   # run the desktop app
npm run tauri build # produce installers (.exe/.msi/.dmg/.deb/AppImage per OS)
```

Verify your machine first: `python tools/check_env.py`

## Project layout

```
README.md   ← you are here (tracker + log)
LICENSE     ← GPL-3.0
app/        ← the Tauri 2 app (React UI + Rust host)
guide/      ← design, architecture, feature matrix, safety, release docs
tools/      ← dev/maintainer scripts (env check, updater key, version bump, icon)
             └─ 100x-engineer-skill/ — vendored 100x Engineer harness (MIT, entire repo)
```

## Safety first

Disk operations can destroy data. Clone/restore/disk-write features require
explicit confirmation, validate source ≠ target and target capacity, and
the raw-disk engine stays disabled until it passes physical-device testing.
Read `guide/05-safety-disk-operations.md` before touching that code.

## License

GPL-3.0-only. Copyright (C) 2026 SSD Cloner by Don PELY contributors.
No AGPL/MIT mixing; bundled reference material from other projects is
**not** included in this repository.

## Project log

- 2026-12-10 — Created from scratch in an empty folder. Audited both
  inspiration repos: neither contains the commercial app's source (they are
  docs/screenshots + GPL Clonezilla/Partclone reference skeletons; Hasleo
  repo has no LICENSE, O&O repo is GPL-2.0 Clonezilla material). Decision:
  clean-room reimplementation, O&O-style layout in gold-on-black, Hasleo +
  O&O feature sets merged (`guide/01…`, `guide/02…`).
- 2026-12-10 — Toolchain verified: Node 22.23.4, Rust 1.99, Docker 29,
  gh authenticated as `yourbossdonpely`, WebView2 present.
- 2026-12-10 — Tauri 2 + React + TS scaffold in `app/`, gold-on-black UI,
  TDD core libs (formatting, clone-plan safety, backup health/retention,
  version compare), Rust host commands (disk enumeration, file backup,
  verify, restore), updater plugin wired. Repository name note: folder is
  `ssdcloner`; GitHub repo created as `yourbossdonpely/ssdcloner`.
- 2026-12-10 — Owner decisions logged as made: phased clean-room direction
  confirmed; **self-contained installers** (offline-embedded WebView2,
  normal Windows setup flow, nothing external for the user to install)
  and **automatic in-app updates** (on launch + every 6h); gold clock-drive
  app icon (transparent, gold+pink, Win/macOS/Linux set) generated by
  `tools/make_icon.py` from an original design — reference screenshot kept
  out of git. See `guide/04`, `guide/08`, `guide/09`.
- Detailed day logs live in `guide/08-project-log.md`.
