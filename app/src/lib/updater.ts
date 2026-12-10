function parseVersion(v: string): number[] {
  const cleaned = v.trim().replace(/^v/i, "");
  const parts = cleaned.split(".");
  if (parts.some((p) => !/^\d+$/.test(p))) {
    throw new Error(`Invalid version: "${v}"`);
  }
  return parts.map(Number);
}

/** -1 / 0 / 1 as a is older / equal / newer than b. Missing components count as 0. */
export function compareVersions(a: string, b: string): number {
  const pa = parseVersion(a);
  const pb = parseVersion(b);
  const len = Math.max(pa.length, pb.length);
  for (let i = 0; i < len; i++) {
    const diff = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (diff !== 0) return diff > 0 ? 1 : -1;
  }
  return 0;
}

export function isUpdateAvailable(current: string, latest: string): boolean {
  return compareVersions(latest, current) > 0;
}
