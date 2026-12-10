import { describe, expect, it } from "vitest";
import { formatBytes, formatPercent } from "./format";

describe("formatBytes", () => {
  it("formats zero as 0 B", () => {
    expect(formatBytes(0)).toBe("0 B");
  });

  it("formats sub-KiB values in bytes", () => {
    expect(formatBytes(512)).toBe("512 B");
  });

  it("formats exactly 1 KiB", () => {
    expect(formatBytes(1024)).toBe("1.0 KiB");
  });

  it("formats megabytes with one decimal", () => {
    expect(formatBytes(1.5 * 1024 * 1024)).toBe("1.5 MiB");
  });

  it("formats gigabytes with one decimal", () => {
    expect(formatBytes(32.7 * 1024 ** 3)).toBe("32.7 GiB");
  });

  it("rejects negative sizes", () => {
    expect(() => formatBytes(-1)).toThrow();
  });
});

describe("formatPercent", () => {
  it("is 0% of nothing", () => {
    expect(formatPercent(0, 0)).toBe(0);
  });

  it("computes used share rounded to whole percent", () => {
    expect(formatPercent(250, 1000)).toBe(25);
    expect(formatPercent(1, 3)).toBe(33);
  });
});
