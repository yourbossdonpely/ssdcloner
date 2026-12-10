# SSD Cloner by Don PELY (app/)

Tauri 2 desktop app: React UI (`src/`) + Rust host (`src-tauri/`).
Root README (`../README.md`) is the project tracker; build/test commands:

```powershell
npm install
npm test                                  # Vitest (src/lib)
npm run build                             # production frontend build
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri dev
npm run tauri build
```
