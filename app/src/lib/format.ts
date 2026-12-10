const UNITS = ["B", "KiB", "MiB", "GiB", "TiB", "PiB"] as const;

/** Human-readable byte size, e.g. 32768 -> "32.0 KiB". Throws on negative/NaN. */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) {
    throw new Error(`Invalid byte size: ${bytes}`);
  }
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  let value = bytes;
  let unit = 0;
  while (value >= 1024 && unit < UNITS.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value.toFixed(1)} ${UNITS[unit]}`;
}

/** Whole-percent used share; 0 when total is 0. */
export function formatPercent(used: number, total: number): number {
  if (total <= 0) return 0;
  return Math.round((used / total) * 100);
}
