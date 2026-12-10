export interface PartitionInfo {
  name: string;
  sizeBytes: number;
  freeBytes: number;
  driveLetter: string | null;
  isSystem: boolean;
  devicePath?: string | null;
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
