import { describe, expect, it } from "vitest";
import { validateClonePlan, validatePartitionClonePlan, type DiskInfo, type PartitionInfo } from "./clonePlan";

const GB = 1024 ** 3;
const source: DiskInfo = { id: "disk0", name: "Samsung 970 EVO", sizeBytes: 512 * GB, isSystem: true, serial: "S4EWNF0" };
const target: DiskInfo = { id: "disk1", name: "WD Black SN850", sizeBytes: 1024 * GB, isSystem: false, serial: "WD-001" };

describe("validatePartitionClonePlan (resize)", () => {
  const srcPart: PartitionInfo = { name: "Basic data (C:)", sizeBytes: 703 * GB, freeBytes: 303 * GB, driveLetter: "C", isSystem: true, devicePath: "\\\\.\\C:" };
  const tgtPart: PartitionInfo = { name: "Unallocated target (target)", sizeBytes: 500 * GB, freeBytes: 500 * GB, driveLetter: null, isSystem: false, devicePath: "\\\\.\\E:" };

  it("accepts resizing a 703 GiB partition (400 GiB used) into 450 GiB on a 500 GiB target", () => {
    expect(validatePartitionClonePlan(srcPart, tgtPart, 450 * GB)).toEqual([]);
  });

  it("rejects a resize larger than the target", () => {
    expect(validatePartitionClonePlan(srcPart, tgtPart, 600 * GB).join(" ")).toMatch(/target/i);
  });

  it("rejects a resize smaller than the used space", () => {
    expect(validatePartitionClonePlan(srcPart, tgtPart, 300 * GB).join(" ")).toMatch(/used/i);
  });

  it("rejects cloning a partition onto itself and missing selections", () => {
    expect(validatePartitionClonePlan(srcPart, srcPart, 450 * GB).join(" ")).toMatch(/same|itself/i);
    expect(validatePartitionClonePlan(null, tgtPart, 10 * GB).length).toBeGreaterThan(0);
    expect(validatePartitionClonePlan(srcPart, null, 10 * GB).length).toBeGreaterThan(0);
  });

  it("allows full-size clone into a larger target", () => {
    const big = { ...tgtPart, sizeBytes: 2048 * GB };
    expect(validatePartitionClonePlan(srcPart, big, 703 * GB)).toEqual([]);
  });

  it("forbids shrinking when free space is reported as 0 (used unknown = full)", () => {
    const full = { ...srcPart, freeBytes: 0 };
    expect(validatePartitionClonePlan(full, tgtPart, 90 * GB).length).toBeGreaterThan(0);
  });
});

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
