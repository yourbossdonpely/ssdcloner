import { describe, expect, it } from "vitest";
import { compareVersions, isUpdateAvailable } from "./updater";

describe("compareVersions", () => {
  it("treats equal versions as 0", () => {
    expect(compareVersions("1.2.3", "1.2.3")).toBe(0);
  });

  it("orders by each numeric component", () => {
    expect(compareVersions("1.2.4", "1.2.3")).toBe(1);
    expect(compareVersions("1.2.3", "1.2.4")).toBe(-1);
    expect(compareVersions("2.0.0", "1.9.9")).toBe(1);
    expect(compareVersions("1.10.0", "1.9.0")).toBe(1);
  });

  it("accepts a leading v and missing components", () => {
    expect(compareVersions("v1.2", "1.2.0")).toBe(0);
    expect(compareVersions("1.2.1", "v1.2")).toBe(1);
  });

  it("throws on garbage instead of guessing", () => {
    expect(() => compareVersions("banana", "1.0.0")).toThrow();
  });
});

describe("isUpdateAvailable", () => {
  it("is true only when latest is strictly newer", () => {
    expect(isUpdateAvailable("1.0.0", "1.0.1")).toBe(true);
    expect(isUpdateAvailable("1.0.1", "1.0.1")).toBe(false);
    expect(isUpdateAvailable("2.0.0", "1.9.9")).toBe(false);
  });
});
