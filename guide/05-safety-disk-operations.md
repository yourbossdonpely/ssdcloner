# 05 — Safety: disk operations

Disk cloning/imaging writes raw sectors. Rules enforced in code today
(UI `clonePlan.ts` mirrors Rust `validate_clone_plan` — keep them in sync,
both are unit-tested):

1. Source and target must be different physical disks.
2. Target capacity must be ≥ source used/required size (never silently
   truncate; partition-layout shrink is a Phase-2 engine decision).
3. Cloning onto the **system/running disk you booted from** is blocked
   (you cannot overwrite the live OS from inside it).
4. A valid plan is necessary but not sufficient: execution additionally
   requires the Phase-2 engine to be enabled **and** an explicit typed
   confirmation in the UI. Until then `execute_disk_clone` returns an
   error explaining the gate — by design.
5. File backup/restore never follows the system-disk rules above but
   restore refuses to overwrite existing files unless the user ticks
   "overwrite" explicitly; every backup writes a SHA-256 manifest first,
   so a partial/interrupted set is detectable via **Check image**.

## Per-OS Phase-2 engine plan (for implementers)

- **Windows**: `\\.\PhysicalDriveN` + `FSCTL_LOCK_VOLUME`/VSS snapshot for
  a quiesced source; admin elevation required. WinPE media via Windows ADK
  (external download, cannot be vendored).
- **Linux**: prefer our own bundled Rust engine; `partclone`/`dd` may be
  used as *bundled or detected* helpers only — never require the user to
  install extra tools (self-contained installers, guide/04). `pkexec`
  for elevation.
- **macOS**: `diskutil`/`dd` with admin rights; SIP/Authenticode constraints;
  notarized helper may be needed.

None of this is enabled until it passes tests on physical spare disks.
A matching SHA-256 proves file integrity — it does **not** prove a cloned
disk will boot; boot-test on real hardware before trusting any clone.
