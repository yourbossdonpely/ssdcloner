# 08 — Project log

## 2026-12-10 — Kick-off

- Audited `maryrobi3277/hasleo-backup-suite`: docs + proprietary
  screenshots + incomplete Partclone autotools skeleton (no `src/`,
  no LICENSE). Cannot build; nothing copyable.
- Audited `O-O-DiskImage-Premium/O-O-DiskImage`: docs + screenshots of
  O&O DiskImage 23/17 + GPL-2.0 Clonezilla reference scripts. User chose
  this as the **primary look**, gold-on-black.
- Decision (see `01-vision-and-clean-room.md`): Tauri 2 clean-room rebuild,
  merged Hasleo + O&O feature sets, GPL-3.0, in-app signed updates,
  layout `/app`, `/guide`, `/tools`, root `README.md`.
- Machine check: Node 22.23.4, npm 10.9.9, Rust 1.99 (targets:
  x86_64-pc-windows-msvc, aarch64-apple-darwin), Docker 29.10.1,
  Python 3.15.1, gh logged in as `yourbossdonpely` (repo+workflow scopes),
  WebView2 present, ~136 GB free on C:.
- Scaffolded `app/` with create-tauri-app (react-ts), installed
  `@tauri-apps/plugin-updater`, `@tauri-apps/cli@2`, `vitest@3`.
- Repo name: folder/app are "ssdcloner"; dictation said "ssdcleaner" —
  created GitHub repo `yourbossdonpely/ssdcloner` (flagged in README).
- Owner confirmed direction after the limits review: **phased clean-room**
  (layout 1:1, feature coverage phased, unfinished engines gated, no
  copied proprietary code/assets, no fake success).
- Owner requirement added: **self-contained installers + automatic updates**.
  Windows NSIS uses embedded offline WebView2 (`offlineInstaller`,
  per-user install) so the user only runs setup → license → folder →
  Install. Updates auto-check on launch + every 6h (Settings toggle,
  default ON) and install in-app; only a restart prompt remains.
  Maintainer-side: one-time updater signing key (`guide/04`).
- Brand icon: owner supplied `photo1.png` (drive-with-clock screenshot)
  as design reference. Created original gold+pink clock-drive icon
  (transparent, mac-style gloss) via `tools/make_icon.py`; generated
  Windows/macOS/Linux icon set with `tauri icon`. Reference screenshot
  stays local only (git-ignored). Details: `guide/09-brand-and-icon.md`.
- TDD core (frontend): wrote failing Vitest suites first (4 files red),
  then implemented `format.ts`, `clonePlan.ts`, `backupJob.ts`,
  `updater.ts` — 27/27 green. Rust host written with mirrored safety
  logic + unit tests (clone-plan rules, unchanged-skip, dest-inside-source,
  SHA-256 known vector).
- Rust host commands: `app_info`, `list_disks` (Windows PowerShell
  Get-Disk/Get-Partition/Get-Volume JSON; Linux lsblk; macOS Phase-2
  error), `run_file_backup` (SHA-256 manifest, incremental skip,
  dest-inside-source guard), `verify_backup`, `restore_files`,
  `protect_backup`, `validate_clone_plan_cmd`, gated `execute_disk_clone`.
- UI (gold-on-black, O&O-style layout): Home status card + action cards,
  Backup (scope/mode/destination, real file engine, image plan for
  system/disk/partition), Restore+verify, Clone & migrate dry-run,
  Reports/export, Recovery checklist, Tools (templates, image
  protection, retention planner), Settings (auto-update toggle), About.
  Browser preview uses clearly-labelled sample disks; desktop app uses
  real host data.
- Verification: frontend 27/27 Vitest green + production build clean.
  First `cargo test` run caught a real config bug — Tauri requires
  `webviewInstallMode` as an object (`{"type":"offlineInstaller"}`),
  not a bare string. Fixed in tauri.conf.json; reran cargo test.
- Build method clarification: the Windows installer is built **natively
  on Windows** (Node + Rust/MSVC + WebView2), not in Docker — a Windows
  GUI installer cannot be produced inside a Linux container. Docker is
  available on the dev machine and remains an option for future Linux
  builds; cross-platform release builds use a CI matrix (guide/04).
- Branding pass: logo added to root README (top, centered), app sidebar
  and About page; repo topics (tags) set on GitHub; git tag + GitHub
  Release `v0.1.0` created. Menu inventory: 7 main tabs (Home, Backup,
  Restore, Clone & migrate, Reports, Recovery, Tools) + About + Settings
  + Collapse = 10 sidebar items / 9 pages; 25 tracked features
  (10 from O&O list + 11 from Hasleo list + 4 SSD Cloner originals).
- Owner asked to implement **all** missing features. Done in this pass:
  raw clone engine (disk + partition, typed `CLONE`), `.scimg` image
  engine (chunked zlib standard/fast/maximum, AES-256-GCM + PBKDF2
  210k, `.partNNN` splitting, corrupt/wrong-password detection),
  image verify/browse/extract/raw-restore, fixed-VHD export, recovery-kit
  builder with ADK detection, `ssdcloner-cli` binary, in-app daily/weekly
  scheduler (tested `isScheduleDue`). Stale pre-feature installer build
  was stopped and will be rebuilt from this code.
- Bugs found & fixed by tests/smoke tests: VHD checksum computed before
  unique-id field; split-image `read_range` not advancing across part
  boundaries; PowerShell enumeration `Measure-Object` on hashtables +
  Int32 overflow on 2 TB disks (initially returned an empty disk list);
  PBKDF2 test vector corrected to RFC 7914. Tauri `#[command]` functions
  must stay private — CLI uses public `*_impl` wrappers.
- Verification: Rust **16/16** cargo tests; frontend **31/31** Vitest;
  `tsc` + production build clean. CLI smoke-tested on this machine:
  real 2×2 TB disk enumeration, encrypted+compressed+split image
  round-trip with SHA-256 match after restore, wrong-password verify
  exits 1, clone dry-runs enforce capacity + system-disk rules both ways.
- Still genuinely pending (needs hardware/external tools, not faked):
  macOS disk enumeration, VHDX writing, OS-driver image mounting,
  changed-block delta clone, bootable WinPE creation (needs MS ADK),
  physical spare-disk boot tests before trusting cloned disks to boot,
  and bundling `ssdcloner-cli` as an installer sidecar (it builds and
  runs from source/cargo today; the NSIS installer ships the GUI).
- Installer build #1 failed: adding `src/bin/ssdcloner-cli.rs` made the
  main binary ambiguous — fixed with `default-run = "ssd-cloner"` in
  Cargo.toml; rebuilt.
- Installer build #2 succeeded: `SSD Cloner by Don PELY_0.1.0_x64-setup.exe`
  (287.24 MiB, offline WebView2 embedded) attached to GitHub Release
  v0.1.0. NSIS is per-user (`currentUser`) — normal setup flow, no
  prerequisites, works fully offline.
- Owner chose "finish the partials" batch. Implemented:
  macOS enumeration (`diskutil list -plist` parser in `macos.rs`,
  fixture-tested; live Mac still to verify), dynamic VHDX export via
  Convert-VHD (this machine: permission error without elevation, hence
  graceful-error unit test), delta clone (changed 1 MiB blocks only),
  incremental/differential `.scimg` chains with deletions
  (`open_chain`/`merged_entries`), and opt-in desktop notifications
  (tauri-plugin-notification; pure text helper TDD'd).
  Bugs found: plist 1.10 API (Dictionary struct, Read+Seek), a
  `</key>` typo in the test fixture XML, two compile typos.
  Verification: Rust **21/21**, frontend **33/33**; CLI smoke —
  incremental chain (1 changed entry, deletion applied), delta clone
  (1/3 blocks written, hashes match after).
- Multi-OS release workflow added (`.github/workflows/release.yml`):
  Windows NSIS+MSI, macOS DMG+app, Linux DEB+AppImage+RPM on
  windows/macos/ubuntu runners, assets uploaded to the GitHub Release.
  Triggered for v0.1.0 via workflow_dispatch (run 48661880927).
- **v0.1.0 installer fault report**: user download hit NSIS "Error
  opening file for writing" (per-user target locked/unwritable) and
  asked for the app to run as administrator out of the box. Fix in
  v0.1.1: NSIS `installMode: perMachine` (elevated machine-wide install)
  + embedded `requireAdministrator` manifest via Tauri's native
  `WindowsAttributes::app_manifest` (app.manifest keeps the Common-
  Controls dependency). Profile-gated: debug/test builds keep the
  default manifest (an elevated test binary fails with OS error 740);
  release builds verified to embed `requireAdministrator`. The queued
  v0.1.0 multi-OS run was cancelled and superseded by v0.1.1.
- **Radical UI redesign** (owner: "I don't like the UI at all"): golden-
  white theme, generated per-icon PNG tiles (`tools/make_nav_icons.py`,
  18 icons, different colour each, logo-matching gloss), animated
  flowing-gold sidebar selector (old corner-bar marker removed),
  version moved to sidebar bottom, visual Backup page (segmented
  scope/mode/compression/schedule controls, proportional partition
  layout bars, clickable partition tiles, destination/options cards,
  sticky action bar with live summary). All prior functionality and
  host commands preserved. Verified: frontend 33/33 + build, Rust
  21/21, release binary contains the admin manifest.
- **Functional debug + resize pass (v0.1.3)**: partition clone can now
  be resized down to the used space (e.g. 703 GiB/400 used → 450 GiB
  onto 500 GiB) with identical validation in UI + Rust; Smart (skip
  identical/zero-over-zero — zero-skip-over-stale-data bug found by
  test and fixed) vs Byte-by-byte modes; wipe-warning popup with typed
  CLONE before any clone executes; native folder/file dialogs added
  (tauri-plugin-dialog) on all path inputs. CLI smoke: resize below
  used refused with target untouched, smart/exact resized clones
  byte-verified, no-confirm refused. Browser QA of Clone partition
  page with resizer. Rust 25/25, frontend 33/33.
- **v0.1.3 multi-OS release completed** (run 48679852782, success):
  Windows NSIS (288.4 MB, elevated/perMachine) + MSI (286.3 MB),
  macOS aarch64 DMG (5.1 MB), Linux deb (5 MB) + AppImage (79.8 MB)
  + rpm (5 MB) — all attached to the v0.1.3 GitHub Release.
- **v1.0.0 major redesign** from owner-supplied frosted-glass dashboard
  references: translucent blur cards/sidebar over pastel field,
  mirrored pink↑/blue↓ activity chart fed by real job history
  (aggregateActivity, TDD'd; restores now recorded as jobs with byte
  counts — Rust RestoreSummary gained bytesRestored), Summary rail,
  iOS switches (overwrite/auto-update/notifications), macOS segmented
  styling. Browser-QA'd Home screenshot. 41 frontend + 25 Rust tests.
- **v1.0.0 multi-OS release completed** (run 48864361084, success):
  Windows NSIS (288.4 MB) + MSI (286.3 MB), macOS DMG (5.1 MB),
  Linux deb (5 MB) + AppImage (79.8 MB) + rpm (5 MB).
- **v1.0.1 single-screen layout**: topbar removed (continuous glass),
  scrollbars hidden everywhere (window never scrolls; page area keeps
  an invisible-scroll safety net), compact spacing, Backup/Restore
  two-column grids, Clone preview cards removed (pickers already show
  the details), default window 1440×900. Browser-QA screenshots of
  Home + Backup verified no visible scrollbar / top bar.
- **100x skill vendored + Home/Backup restructure (v1.0.2)**: upstream
  MIT skill copied to `.opencode/skills/100x/` (commit 0b4879f) and
  invoked this run; workflow adapted solo-style in guide/10 (CLI is
  owner-installed per upstream trust rules). Home: health/status card
  removed, mirrored chart now first at the top. Backup: health banner
  moved to the top of Backup. Screenshot-QA'd both pages.
- **v1.0.1 multi-OS release completed** (run 48906665434, success):
  Windows NSIS (288.4 MB) + MSI (286.3 MB), macOS DMG (5.1 MB),
  Linux deb (5 MB) + AppImage (79.8 MB) + rpm (5 MB).
- **v0.1.1 multi-OS release completed**: first CI run built all three
  OSes but its upload step failed (`gh release upload dist/*` hit
  nested artifact directories). Fixed workflow to upload recursively
  (`find dist -type f`), uploaded macOS/Linux assets from the first
  run directly, then re-ran the fixed workflow (48670404781) which
  completed cleanly. Final v0.1.1 assets: Windows NSIS setup (288 MB,
  perMachine/elevated) + MSI (286 MB), macOS aarch64 DMG (5 MB),
  Linux deb (4.9 MB) + AppImage (79.8 MB) + rpm (4.9 MB).
- **UI round 2 (v0.1.2)**: Collapse removed (permanent sidebar), native
  OS font stack + compact density, coloured disk-segment bars and
  partition top-borders removed, all `<select>` dropdowns replaced
  with GUI pickers (clone source/target disks + partitions, restore
  history, image contents, VHD source disk, clone mode) and Backup
  file sources became add/remove path rows. Page-transition/press/
  hover animations added with reduced-motion support. QA: browser
  screenshots of Home/Backup/Clone; fixed hardcoded VERSION (tool now
  syncs App.tsx) and sticky-bar scroll clearance. 33 frontend + 21
  Rust tests green.
- **v1.1.1 + v1.1.2**: NetMonitor theme-design language adopted
  (inset frosted panel, token palette, peak pills, exact iOS geometry);
  stale theme copy fixed from screenshot QA; bracketed GUI labels
  removed everywhere and buttons explicitly bold+centered; repo
  screenshots captured into docs/screenshots/ and embedded in README;
  standalone `theme-design/` knowledge folder created (README +
  DESIGN-SYSTEM + tokens.css + screenshots) so any AI can copy it to
  redesign another app in this exact style. README now notarizes the
  100x-first rule; AGENTS.md mirrors it for future agents.
- **v1.1.1 + v1.1.2 multi-OS releases completed** (runs 48996816468
  and 48998604067, both success): all six assets each attached
  (NSIS/MSI/DMG/deb/AppImage/rpm). Installers verified free of 100x
  code (bundle inputs are app/ only).
- **Engines batch (v1.2.0)**: OS image mounting (Windows
  Mount-DiskImage, elevation-aware), WebDAV cloud upload (byte-verified
  vs local stub), VSS shadow-copy creation (parser unit-tested;
  execution needs elevation), CLI bundled into installers as a Tauri
  sidecar (CI builds it first; recovery kit includes it when present).
  Solo loop pass-2 recorded in .100x/loops/pass-2/.
- **v1.2.0 release completed** (run 49040129636, success) after two
  bundler fixes: sidecar placeholder seeding (chicken-and-egg) and
  dropping MSI+RPM (Tauri duplicate-entry bundler bugs with
  externalBin). Assets: NSIS exe+sig, DMG + app.tar.gz+sig,
  deb, AppImage+sig, latest.json (feed verified live: v1.2.0,
  windows/linux/darwin-aarch64).
- **README screenshots refreshed**: fresh 1440x900 captures of the
  current UI (post bracket-cleanup) replace docs/screenshots/* and
  theme-design/screenshots/*. Note: Windows reserves ports
  1384-1583 (Hyper-V), so local preview/screenshot servers must avoid
  1420 in that range at times — use 5173.
- **v1.1.3 signed auto-updates live**: keypair generated on maintainer
  PC (private key stays at ~/.tauri/, never in repo), pubkey embedded
  + updater active, GitHub secret set, `createUpdaterArtifacts`
  enabled (local signed build verified .exe.sig), CI generates
  latest.json (tools/make_latest_json.py). Live feed verified:
  version 1.1.3, platforms windows-x86_64/linux-x86_64/darwin-aarch64.
  Fixes the reported "Could not fetch a valid release JSON" error.
  Pre-1.1.3 installs must install the 1.1.3 setup once (old pubkey
  was empty); updates are automatic from 1.1.3 onward.

- **Playwright in-project (dev-only)**: playwright@1.65.1 pinned devDependency + app/scripts/shoot.mjs (npm run shots) committed; browsers from the shared ms-playwright cache (also used by 100x). Never bundled into installers (devDependency + Tauri bundle inputs are app/dist only). Fresh 1440x900 screenshots recaptured for README/theme-design.
