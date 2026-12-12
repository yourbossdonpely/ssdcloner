# 06 — Development & TDD workflow

Stack: Tauri 2 · Rust (`cargo`) host · React 19 + TypeScript + Vite UI ·
Vitest · GPL-3.0.

## Commands (from `app/`)

```powershell
npm install
npm test                  # Vitest unit tests (src/lib)
npm run build             # tsc + vite production build
cargo test --manifest-path src-tauri/Cargo.toml
# CLI sidecar must exist before any cargo/tauri build (build script checks):
#   mkdir -p src-tauri/binaries && touch src-tauri/binaries/ssdcloner-cli-x86_64-pc-windows-msvc.exe
#   cargo build --bin ssdcloner-cli && cp target/debug/ssdcloner-cli.exe src-tauri/binaries/ssdcloner-cli-x86_64-pc-windows-msvc.exe
npm run tauri dev         # desktop app
npm run tauri build       # installers for the host OS
python ../tools/check_env.py   # verify the whole machine first
```

## TDD rules used in this project

1. **Red first**: write a failing test in `src/lib/*.test.ts` (or Rust
   `#[cfg(test)]`), run it, confirm it fails for the missing feature.
2. **Green**: minimal implementation to pass. No speculative features.
3. **Refactor** only with the suite green. Full suite (not just the new
   file) must pass before a change is called done.
4. Tests assert behaviour at public seams (pure functions, Tauri commands)
   with independently-known expected values — never "equals itself".
5. Safety validation exists in TypeScript (instant UI feedback) **and**
   Rust (authoritative). Any rule change must update both + both tests.

Generated scaffold code (create-tauri-app output) is exempt from
test-first; all behaviour we add follows the loop above.

## Layout reminders

- `README.md` (root) is the tracker — keep its status table and log honest.
- `guide/` holds lasting docs; `tools/` holds maintainer scripts.
- Private updater keys must never enter git (`*.key` ignored).
