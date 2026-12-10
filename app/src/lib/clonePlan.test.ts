import { describe, expect, it } from "vitest";
import { validateClonePlan, type DiskInfo } from "./clonePlan";

const GB = 1024 ** 3;
const source: DiskInfo = { id: "disk0", name: "Samsung 970 EVO", sizeBytes: 512 * GB, isSystem: true, serial: "S4EWNF0" };
const target: DiskInfo = { id: "disk1", name: "WD Black SN850", sizeBytes: 1024 * GB, isSystem: false, serial: "WD-001" };

describe("validateClonePlan", () => {
  it("accepts a safe plan: larger non-system target", () => {
    expect(validateClonePlan(source, target)).toEqual([]);
  });

  it("rejects missing source or target", () => {
    expect(validateClonePlan(null, target)[0]).toMatch(/source/i);
    expect(validateClonePlan(source, null)[0]).toMatch(/target/i);
  });

  it("rejects cloning a disk onto itself", () => {
    expect(validateClonePlan(source, source).join(" ")).toMatch(/same|itself/i);
  });

  it("rejects a target smaller than the source", () => {
    const small = { ...target, sizeBytes: 256 * GB };
    expect(validateClonePlan(source, small).join(" ")).toMatch(/smaller|capacity/i);
  });

  it("rejects a target that is the running system disk", () => {
    const sysTarget = { ...target, isSystem: true };
    expect(validateClonePlan(source, sysTarget).join(" ")).toMatch(/system/i);
  });

  it("rejects zero-size disks as unusable", () => {
    const broken = { ...target, sizeBytes: 0 };
    expect(validateClonePlan(source, broken).join(" ")).toMatch(/smaller|capacity|size/i);
  });
});
