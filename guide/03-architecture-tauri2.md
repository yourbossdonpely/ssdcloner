# 03 — Architecture (Tauri 2)

```
app/
  src/                 React 19 + TypeScript UI (Vite)
    lib/               Pure, unit-tested logic (no Tauri imports)
      format.ts        Byte formatting / size parsing
      clonePlan.ts     Clone safety validation (source≠target, capacity…)
      backupJob.ts     Health status, retention pruning decisions
      updater.ts       Version comparison + updater wiring helpers
    App.tsx            Pages: Home, Backup, Restore, Clone & migrate,
                       Reports, Recovery, Tools, Settings, About
    App.css            Gold-on-black theme system
  src-tauri/
    src/lib.rs         Rust host: commands + safety validation + tests
    Cargo.toml         tauri 2, tauri-plugin-updater, serde, sha2
    tauri.conf.json    productName "SSD Cloner by Don PELY",
                       identifier com.donpely.ssdcloner, bundle + updater
```

## Tauri commands (the only UI→host seam)

| Command | Real behaviour |
| --- | --- |
| `app_info` | name/version/platform for About + Settings |
| `list_disks` | Windows: PowerShell `Get-Disk`/`Get-Partition` JSON. Linux: `lsblk -J`. macOS: Phase-2 stub error (no fake data) |
| `run_file_backup` | Recursive copy + `manifest.json` (path, size, mtime, SHA-256 per file). Incremental/differential skip unchanged files per previous manifest |
| `verify_backup` | Recompute SHA-256 vs manifest → ok/missing/mismatch counts |
| `restore_files` | Copy manifest files to chosen folder (overwrite only on explicit flag) |
| `validate_clone_plan_cmd` | Runs the same safety rules as the UI; returns the dry-run report |
| `execute_disk_clone` | **Gated**: returns an error until the Phase-2 engine + physical tests land. Never reports fake success |
| `protect_backup` | Sets/clears read-only on a backup set (image protection) |

In a plain browser (`npm run dev` without Tauri) disk lists fall back to
clearly-labelled sample data so the UI can be previewed; file operations
report that the desktop host is required.

## Testing seams (TDD)

- `src/lib/*.test.ts` — pure logic via Vitest (`npm test`).
- `src-tauri/src/lib.rs #[cfg(test)]` — clone-plan safety + skip logic via `cargo test`.
- Manual/device testing still required before enabling raw disk writes
  (see `05-safety-disk-operations.md`).
