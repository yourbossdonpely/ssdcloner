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
clone + boot tests per OS. (macOS enumeration, VHDX export and delta clone
have since been implemented — see guide/02.) Windows ADK (for WinPE
media creation) and a signed macOS helper remain external prerequisites.

## Partition resize + clone modes (v0.1.3)

- **Resize**: a partition clone may target a smaller size than the source,
  down to but not below the space actually used (`size − free`), validated
  identically in the UI (`validatePartitionClonePlan`) and the engine
  (`validate_partition_clone`). Example: 703 GiB partition, 400 GiB used →
  clone at 450 GiB onto a 500 GiB target. If free space is reported as 0,
  shrinking is unavailable (used space unknown ⇒ treated as full).
- **Smart clone** (faster): skips blocks already identical on the target
  and all-zero blocks *only when the target block is already zero*
  (skipping zeros over stale data was a caught bug — now regression-tested).
- **Byte-by-byte**: every byte up to the chosen size is written exactly.
- **Wipe warning**: execution requires the wipe-warning popup with typed
  `CLONE` confirmation; the Rust host re-validates plan + confirmation.
- Resized raw clones truncate the partition image at the resized size:
  run the OS disk-check (chkdsk/fsck) on the target afterwards — the UI
  says so. Whole-disk clone still requires target ≥ source (no partition
  table rewriting).
