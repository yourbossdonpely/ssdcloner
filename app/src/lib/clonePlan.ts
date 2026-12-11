export interface PartitionInfo {
  name: string;
  sizeBytes: number;
  freeBytes: number;
  driveLetter: string | null;
  isSystem: boolean;
  devicePath?: string | null;
}

/**
 * Safety validation for a resized partition clone.
 * The user may shrink the cloned partition down to (but not below) the
 * source's used space, as long as the result fits the target partition.
 * Keep in sync with `validate_partition_clone` in src-tauri/src/clone_engine.rs.
 */
export function validatePartitionClonePlan(
  source: PartitionInfo | null,
  target: PartitionInfo | null,
  resizedBytes: number,
): string[] {
  const errors: string[] = [];
  if (!source) errors.push("Select a source partition.");
  if (!target) errors.push("Select a target partition.");
  if (!source || !target) return errors;

  if (source.devicePath && target.devicePath && source.devicePath === target.devicePath) {
    errors.push("Source and target are the same partition. Choose a different target partition.");
  }
  if (!Number.isFinite(resizedBytes) || resizedBytes <= 0) {
    errors.push("Choose a target size for the cloned partition.");
    return errors;
  }
  if (resizedBytes > source.sizeBytes) {
    errors.push("Cloned partition cannot be larger than the source partition in this resize mode.");
  }
  if (resizedBytes > target.sizeBytes) {
    errors.push("Resized partition is larger than the target partition. Shrink it further or choose a larger target.");
  }
  const usedBytes = Math.max(0, source.sizeBytes - (source.freeBytes ?? 0));
  if (resizedBytes < usedBytes) {
    errors.push(
      `Resized partition (${resizedBytes} bytes) is smaller than the ${usedBytes} bytes actually used on the source — data would be lost. ` +
        "Free up space on the source or increase the target size.",
    );
  }
  return errors;
}

export interface DiskInfo {
  id: string;
  name: string;
  sizeBytes: number;
  usedBytes?: number;
  isSystem: boolean;
  serial?: string;
  partitions?: PartitionInfo[];
}

/**
 * Safety validation for a clone plan. Returns a list of human-readable
 * problems; empty means the plan is safe to *consider* (execution still
 * needs the Phase-2 engine gate in the Rust host).
 * Keep in sync with `validate_clone_plan` in src-tauri/src/lib.rs.
 */
export function validateClonePlan(source: DiskInfo | null, target: DiskInfo | null): string[] {
  const errors: string[] = [];
  if (!source) errors.push("Select a source disk.");
  if (!target) errors.push("Select a target disk.");
  if (!source || !target) return errors;

  if (source.id === target.id) {
    errors.push("Source and target are the same disk. Choose a different target disk.");
  }
  if (target.sizeBytes < source.sizeBytes) {
    errors.push(
      `Target capacity is smaller than the source disk (${target.name} < ${source.name}). ` +
        "A one-to-one clone needs a target at least as large as the source.",
    );
  }
  if (target.isSystem) {
    errors.push("Target is the running system disk. Windows/macOS/Linux cannot overwrite the disk it booted from.");
  }
  return errors;
}
