import { describe, expect, it } from "vitest";
import { backupHealth, planRetention, type BackupJob } from "./backupJob";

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
