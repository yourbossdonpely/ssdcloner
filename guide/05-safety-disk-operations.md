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

## Engine status (updated)

The clone engine (`clone_engine.rs`) and `.scimg` image engine
(`image.rs`) are implemented and unit-tested with file-level round-trips
(plain / compressed / encrypted / split / tamper-evident / wrong-password).
Remaining before trusting bootability on real hardware: physical spare-disk
clone + boot tests per OS, macOS disk enumeration (still a Phase-2 stub —
file/image operations with typed paths already work there), VHDX writing,
and changed-block ("delta") clone optimisation. Windows ADK (for WinPE
media creation) and a signed macOS helper remain external prerequisites.
