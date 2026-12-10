import { describe, expect, it } from "vitest";
import { backupHealth, completionNotification, isScheduleDue, planRetention, type BackupJob } from "./backupJob";

const day = 24 * 60 * 60 * 1000;
const now = new Date("2026-12-10T12:00:00Z").getTime();

function job(daysAgo: number, status: BackupJob["status"], bytes = 100): BackupJob {
  return {
    id: `j-${daysAgo}-${status}`,
    name: "docs",
    scope: "files",
    mode: "full",
    status,
    destPath: "D:/Backups/docs",
    bytes,
    startedAt: new Date(now - daysAgo * day).toISOString(),
  };
}

describe("backupHealth", () => {
  it("is excellent when the newest job succeeded recently", () => {
    const h = backupHealth([job(1, "succeeded")], now);
    expect(h.level).toBe("excellent");
  });

  it("needs attention when there are no jobs at all", () => {
    expect(backupHealth([], now).level).toBe("attention");
  });

  it("needs attention when the newest job failed", () => {
    const h = backupHealth([job(5, "succeeded"), job(0, "failed")], now);
    expect(h.level).toBe("attention");
  });

  it("needs attention when the last success is older than 7 days", () => {
    expect(backupHealth([job(8, "succeeded")], now).level).toBe("attention");
  });
});

describe("completionNotification", () => {
  it("reports success with the job name", () => {
    const n = completionNotification("Documents", true);
    expect(n.title).toMatch(/complete/i);
    expect(n.body).toContain("Documents");
  });
  it("reports failure distinctly", () => {
    const n = completionNotification("System image", false);
    expect(n.title).toMatch(/failed/i);
    expect(n.body).toContain("System image");
  });
});

describe("isScheduleDue", () => {
  const hour = 60 * 60 * 1000;
  it("manual schedule is never due", () => {
    expect(isScheduleDue("manual", null, now)).toBe(false);
    expect(isScheduleDue("manual", now - 30 * day, now)).toBe(false);
  });
  it("daily is due after 24h, not before", () => {
    expect(isScheduleDue("daily", now - 23 * hour, now)).toBe(false);
    expect(isScheduleDue("daily", now - 25 * hour, now)).toBe(true);
  });
  it("weekly is due after 7 days, not before", () => {
    expect(isScheduleDue("weekly", now - 6 * day, now)).toBe(false);
    expect(isScheduleDue("weekly", now - 8 * day, now)).toBe(true);
  });
  it("never-run schedules are due immediately", () => {
    expect(isScheduleDue("daily", null, now)).toBe(true);
    expect(isScheduleDue("weekly", null, now)).toBe(true);
  });
});

describe("planRetention", () => {
  it("deletes nothing when the new backup fits", () => {
    const jobs = [job(3, "succeeded", 500), job(2, "succeeded", 500), job(1, "succeeded", 500)];
    expect(planRetention(jobs, { keepAtLeast: 2, destFreeBytes: 1000, incomingBytes: 400 })).toEqual([]);
  });

  it("deletes oldest jobs until the incoming backup fits, keeping the minimum", () => {
    const jobs = [job(3, "succeeded", 500), job(2, "succeeded", 500), job(1, "succeeded", 500)];
    // free 400 + need 900 -> must free >= 500 -> delete only the oldest (500)
    const del = planRetention(jobs, { keepAtLeast: 2, destFreeBytes: 400, incomingBytes: 900 });
    expect(del).toEqual(["j-3-succeeded"]);
  });

  it("never deletes below keepAtLeast even if it still will not fit", () => {
    const jobs = [job(2, "succeeded", 100), job(1, "succeeded", 100)];
    const del = planRetention(jobs, { keepAtLeast: 2, destFreeBytes: 0, incomingBytes: 10_000 });
    expect(del).toEqual([]);
  });

  it("never deletes running jobs", () => {
    const jobs = [job(3, "running", 500), job(2, "succeeded", 500), job(1, "succeeded", 500)];
    const del = planRetention(jobs, { keepAtLeast: 1, destFreeBytes: 0, incomingBytes: 500 });
    expect(del).not.toContain("j-3-running");
  });
});
