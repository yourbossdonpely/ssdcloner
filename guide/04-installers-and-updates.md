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
manual `workflow_dispatch` with a tag name) it builds NSIS
(Windows), DMG+app (macOS), and DEB+AppImage (Linux), then uploads
all assets to the matching GitHub Release with `--clobber`. If the
updater signing secrets (`TAURI_SIGNING_PRIVATE_KEY*`) are set, bundles
are signed automatically; until then installers are unsigned (macOS:
right-click → Open on first launch).

Note: MSI and RPM bundles are deliberately not built — Tauri's WiX/RPM
bundlers reject the CLI sidecar (`externalBin`) with duplicate-entry
errors (ICE30 / duplicate /usr/bin entry, hit in v1.2.0 CI). NSIS,
DEB, and AppImage carry the sidecar correctly and cover all three OSes.

## In-app updates — automatic for the user

Plugin: `tauri-plugin-updater` (JS `@tauri-apps/plugin-updater`).

**User experience: fully automatic.** On launch (and then every 6 hours,
toggleable in Settings → Updates, default ON) the app silently checks the
signed feed, downloads and installs any newer version in the background,
and only prompts the user to restart the app. No manual downloads, no
re-running installers. The manual "Check for updates now" button remains
as a fallback.

Feed: `https://github.com/yourbossdonpely/ssdcloner/releases/latest/download/latest.json`

### One-time maintainer setup — DONE 2026-12-12 (v1.1.3)

1. Keypair generated on the maintainer PC at
   `~/.tauri/ssdcloner-updater.key` (no password) via
   `npx tauri signer generate -w … -p ""`. **Back this file up in a
   password manager now** — if it is lost, already-installed apps can
   never be updated again and users must reinstall manually. Never
   commit it (`*.key` is git-ignored; it lives outside the repo).
2. Public key is in `app/src-tauri/tauri.conf.json`
   (`plugins.updater.pubkey`) and the updater is `active: true`.
3. CI secret `TAURI_SIGNING_PRIVATE_KEY` is set on the GitHub repo
   (passwordless key, so no password secret is needed). The release
   workflow signs bundles and generates `latest.json` with
   `tools/make_latest_json.py` in its release job, then uploads it
   alongside the assets.
4. On release: tag `vX.Y.Z`, create the GitHub Release first, push the
   tag (workflow builds all OSes, signs, generates latest.json,
   uploads everything). Verify afterwards:
   `curl https://github.com/yourbossdonpely/ssdcloner/releases/latest/download/latest.json`
   must return the new version with per-platform signatures.

To rotate the key later: generate a new pair, update the pubkey +
secret together, and ship one manual reinstall release — old installs
pinned to the old pubkey cannot auto-update across the rotation.
