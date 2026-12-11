export type JobStatus = "succeeded" | "failed" | "running";
export type BackupMode = "full" | "incremental" | "differential";
export type BackupScope = "system" | "disk" | "partition" | "files";

export interface BackupJob {
  id: string;
  name: string;
  scope: BackupScope | "restore";
  mode: BackupMode;
  status: JobStatus;
  destPath: string;
  bytes: number;
  startedAt: string; // ISO timestamp
  manifestPath?: string;
  error?: string;
}

export interface BackupHealth {
  level: "excellent" | "attention";
  reason: string;
  lastRunAt: string | null;
}

const EXCELLENT_WINDOW_MS = 7 * 24 * 60 * 60 * 1000;

/** Dashboard health: excellent only if the newest finished job succeeded within 7 days. */
export function backupHealth(jobs: BackupJob[], nowMs: number): BackupHealth {
  const finished = jobs
    .filter((j) => j.status !== "running")
    .sort((a, b) => +new Date(b.startedAt) - +new Date(a.startedAt));
  if (finished.length === 0) {
    return { level: "attention", reason: "No backup has run yet.", lastRunAt: null };
  }
  const last = finished[0];
  const lastMs = +new Date(last.startedAt);
  if (last.status === "failed") {
    return { level: "attention", reason: `Last backup "${last.name}" failed.`, lastRunAt: last.startedAt };
  }
  if (nowMs - lastMs > EXCELLENT_WINDOW_MS) {
    return { level: "attention", reason: `Last successful backup is over 7 days old.`, lastRunAt: last.startedAt };
  }
  return { level: "excellent", reason: `Last backup "${last.name}" succeeded.`, lastRunAt: last.startedAt };
}

/** Desktop-notification text for a finished job (pure; sending is in App.tsx). */
export function completionNotification(jobName: string, ok: boolean): { title: string; body: string } {
  return ok
    ? { title: "SSD Cloner: backup complete", body: `"${jobName}" finished successfully.` }
    : { title: "SSD Cloner: backup failed", body: `"${jobName}" did not complete — open SSD Cloner for details.` };
}

export interface ActivityDay {
  key: string; // YYYY-MM-DD (UTC)
  weekday: string; // "Mon".."Sun"
  upBytes: number; // backed up that day
  downBytes: number; // restored that day
}

const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/**
 * Aggregate job history into per-day mirrored-chart buckets (oldest→newest).
 * Backups count upward, restores downward. Pure + deterministic (UTC days).
 */
export function aggregateActivity(jobs: BackupJob[], nowMs: number, days = 14): { days: ActivityDay[]; upTotal: number; downTotal: number } {
  const dayMs = 24 * 60 * 60 * 1000;
  const todayStart = Math.floor(nowMs / dayMs) * dayMs;
  const out: ActivityDay[] = [];
  const byKey = new Map<string, ActivityDay>();
  for (let i = days - 1; i >= 0; i--) {
    const d = new Date(todayStart - i * dayMs);
    const key = d.toISOString().slice(0, 10);
    const entry: ActivityDay = { key, weekday: WEEKDAYS[d.getUTCDay()], upBytes: 0, downBytes: 0 };
    out.push(entry);
    byKey.set(key, entry);
  }
  let upTotal = 0;
  let downTotal = 0;
  for (const job of jobs) {
    if (job.status !== "succeeded") continue; // chart shows completed data movement only
    const t = Date.parse(job.startedAt);
    if (Number.isNaN(t)) continue;
    const key = new Date(t).toISOString().slice(0, 10);
    const bucket = byKey.get(key);
    if (!bucket) continue;
    if (job.scope === "restore") {
      bucket.downBytes += job.bytes;
      downTotal += job.bytes;
    } else {
      bucket.upBytes += job.bytes;
      upTotal += job.bytes;
    }
  }
  return { days: out, upTotal, downTotal };
}

export type Schedule = "manual" | "daily" | "weekly";

const SCHEDULE_INTERVAL_MS: Record<Schedule, number> = {
  manual: Number.POSITIVE_INFINITY,
  daily: 24 * 60 * 60 * 1000,
  weekly: 7 * 24 * 60 * 60 * 1000,
};

/**
 * In-app scheduler decision: is a scheduled backup due?
 * (Runs only while SSD Cloner is open — the OS-level scheduler service
 *  is a separate, later piece; see guide/02.)
 */
export function isScheduleDue(schedule: Schedule, lastRunMs: number | null, nowMs: number): boolean {
  if (schedule === "manual") return false;
  if (lastRunMs === null) return true;
  return nowMs - lastRunMs >= SCHEDULE_INTERVAL_MS[schedule];
}

export interface RetentionOptions {
  keepAtLeast: number;
  destFreeBytes: number;
  incomingBytes: number;
}

/**
 * Decide which old backup sets to delete so an incoming backup fits.
 * Oldest succeeded jobs go first; `keepAtLeast` newest jobs (any status)
 * and all running jobs are always preserved.
 */
export function planRetention(jobs: BackupJob[], opts: RetentionOptions): string[] {
  const need = opts.incomingBytes - opts.destFreeBytes;
  if (need <= 0) return [];

  const sorted = [...jobs].sort((a, b) => +new Date(a.startedAt) - +new Date(b.startedAt)); // oldest first
  const protectedIds = new Set(
    [...jobs]
      .sort((a, b) => +new Date(b.startedAt) - +new Date(a.startedAt))
      .slice(0, Math.max(0, opts.keepAtLeast))
      .map((j) => j.id),
  );

  const toDelete: string[] = [];
  let freed = 0;
  for (const job of sorted) {
    if (freed >= need) break;
    if (job.status !== "succeeded" || protectedIds.has(job.id)) continue;
    toDelete.push(job.id);
    freed += job.bytes;
  }
  return toDelete;
}
