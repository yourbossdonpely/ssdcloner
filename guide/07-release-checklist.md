# 07 — Release checklist

## Maintainer one-time setup

- [ ] `python tools/check_env.py` passes on the release machine
- [ ] Updater keypair generated (`tools/generate-updater-key.ps1`),
      public key in `tauri.conf.json` (`active: true`), private key backed
      up outside git/CI-only
- [ ] Apple Developer ID arranged if notarized macOS builds are wanted

## Every release

- [ ] `python tools/bump_version.py X.Y.Z` (syncs app + Rust + tauri.conf)
- [ ] `npm test` green · `cargo test` green · `npm run build` clean
- [ ] `npm run tauri build` on Windows/macOS/Linux (CI matrix preferred)
- [ ] Smoke-test: install fresh, run a file backup, verify it (Check
      image), restore one file, check for updates from previous version
- [ ] Tag `vX.Y.Z`, create GitHub Release with installers + signed
      `latest.json`, update `README.md` log + feature status if changed
- [ ] Confirm the previous version's app offers the update in-app

## Never

- Ship a build where a Phase-2 gated feature reports success.
- Commit `*.key`, signing passwords, or user backup data.
- Enable raw disk writes without the `05-safety` gates + physical tests.
