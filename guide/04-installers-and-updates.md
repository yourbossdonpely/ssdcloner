# 04 — Installers and in-app updates

## Installers (Tauri bundler) — self-contained

**End-user promise: click the installer, accept the license, pick the
folder, Install, Finish. Nothing else to install, nothing to configure.**
Everything the app needs (UI runtime included) ships inside the installer:

- Windows: `bundle.windows.webviewInstallMode = "offlineInstaller"` embeds
  the full WebView2 runtime in the NSIS setup — the installer works fully
  offline and never downloads prerequisites. `nsis.installMode =
  "currentUser"` gives the normal per-user flow (no admin prompt, standard
  uninstall entry). The installed app is a single self-contained binary;
  file backup/restore/verify run from that binary with no external tools.
- macOS: `.dmg` containing the bundled `.app` (unsigned builds: right-click
  → Open; notarization needs an Apple Developer ID on the maintainer side).
- Linux: `.deb` / `.AppImage` (distro-agnostic default). Phase-2 disk
  engines will be implemented in the bundled Rust host rather than relying
  on user-installed external tools.

One config (`app/src-tauri/tauri.conf.json`, `bundle.active: true`,
`targets: "all"`) with per-OS outputs from `npm run tauri build`:

| OS | Artifacts | Notes |
| --- | --- | --- |
| Windows | NSIS `.exe` setup named **SSD Cloner by Don PELY** (WebView2 embedded offline), `.msi` | Normal installer wizard: license → location → install |
| macOS | `.dmg`, `.app` | Notarization needs an Apple Developer ID (maintainer-side) |
| Linux | `.deb`, `.AppImage`, (`.rpm` where tooling exists) | AppImage is the distro-agnostic default |

Recommended release path: GitHub Actions matrix (windows-latest,
macos-latest, ubuntu-latest) running `tauri-apps/tauri-action` on a
version tag — that is the only sane way to build all three OSes
(cross-compiling installers from one machine is not supported by Tauri
for macOS/Linux targets).

Implemented as `.github/workflows/release.yml`: on a `v*` tag push (or
manual `workflow_dispatch` with a tag name) it builds NSIS+MSI
(Windows), DMG+app (macOS), and DEB+AppImage+RPM (Linux), then uploads
all assets to the matching GitHub Release with `--clobber`. If the
updater signing secrets (`TAURI_SIGNING_PRIVATE_KEY*`) are set, bundles
are signed automatically; until then installers are unsigned (macOS:
right-click → Open on first launch).

## In-app updates — automatic for the user

Plugin: `tauri-plugin-updater` (JS `@tauri-apps/plugin-updater`).

**User experience: fully automatic.** On launch (and then every 6 hours,
toggleable in Settings → Updates, default ON) the app silently checks the
signed feed, downloads and installs any newer version in the background,
and only prompts the user to restart the app. No manual downloads, no
re-running installers. The manual "Check for updates now" button remains
as a fallback.

Feed: `https://github.com/yourbossdonpely/ssdcloner/releases/latest/download/latest.json`

### One-time maintainer setup (required before updates actually verify)

1. Run `tools/generate-updater-key.ps1` (creates a keypair outside the repo).
2. Copy the **public** key into `tauri.conf.json` → `plugins.updater.pubkey`
   and set `"active": true`.
3. Store the **private** key + password in your password manager / CI
   secrets (`TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`).
   **If it is lost, already-installed apps can never be updated again** —
   users must reinstall manually. Never commit it (`*.key` is git-ignored).
4. On release: build with the signing env set, publish the bundles plus a
   signed `latest.json` (tauri-action generates it) to a GitHub Release.

Until step 2 is done the updater UI reports "not configured yet" — it
never pretends an unsigned/unreachable update succeeded.
