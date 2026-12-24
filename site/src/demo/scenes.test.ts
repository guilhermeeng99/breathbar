import { describe, expect, it } from "vitest";
import { createTranslator } from "@/lib/i18n";
import type { PanelSnapshot } from "@/lib/ipc";
import { verdictSentence } from "@/lib/reasons";
import { CULPRIT, GB, GIB, quitting, SCENES, sceneSnapshot, withoutApp } from "./scenes";
import { tooltipLines } from "./tooltip";

function ready(s: PanelSnapshot) {
  if (s.apps.status !== "ready") throw new Error("demo apps must be ready");
  return s.apps;
}

describe.each(SCENES)("scene %s (SPEC-0028 AC-3)", (name) => {
  const s = sceneSnapshot(name, 1, 1_800_000_000);

  it("shows memory and CPU that add up", () => {
    const apps = ready(s);
    const listed = apps.rows.reduce((sum, r) => sum + r.memoryBytes, 0);
    expect(listed).toBeLessThan(apps.totalMemoryBytes);
    expect(Math.abs(apps.totalMemoryBytes + apps.systemBucketBytes - s.usage.memoryUsedBytes)).toBeLessThan(16);
    expect(s.usage.memoryUsedBytes).toBeLessThan(s.usage.memoryTotalBytes);
    expect(apps.totalCpuPct + (apps.systemBucketCpuPct ?? NaN)).toBeCloseTo(s.usage.cpuPct ?? NaN);
  });

  it("lists categories that fit in the used space, biggest first", () => {
    const { storage } = s;
    const sizes = storage?.scan.result?.categories.map((c) => c.bytes ?? NaN) ?? [];
    expect(sizes).toHaveLength(5);
    expect([...sizes].sort((a, b) => b - a)).toEqual(sizes);
    expect(sizes.reduce((a, b) => a + b, 0)).toBeLessThan((storage?.capacity ?? 0) - (storage?.available ?? 0));
  });

  it("has the storage level of docs/product/health-model.md", () => {
    const free = (s.storage?.available ?? 0) / GB;
    const level = free < 10 ? "critical" : free < 25 ? "low" : "ok";
    expect(s.storage?.level).toBe(level);
    expect(s.health.verdict).toBe(name);
  });

  it("gives VoiceOver the sentence of its level", () => {
    const sentence = {
      ok: "Memory, processor and disk have room to spare.",
      strained: "Not enough memory: open apps need more than your Mac has free.",
      critical: "The disk is full: only 6.2 GB left. Your Mac may freeze and cannot update.",
    };
    expect(verdictSentence(s.health, createTranslator("en"), "en")).toBe(sentence[name]);
  });
});

describe("quitting the culprit (SPEC-0028 AC-4)", () => {
  const strained = sceneSnapshot("strained", 1, 1_800_000_000);

  it("marks the row, then frees its memory and clears the level", () => {
    const asked = quitting(strained, CULPRIT.strained ?? "", 2);
    expect(ready(asked).rows[0]?.quit).toBe("quitting");
    const after = withoutApp(asked, "chrome", 3);
    expect(ready(after).rows.map((r) => r.key)).not.toContain("chrome");
    expect((strained.usage.memoryUsedBytes - after.usage.memoryUsedBytes) / GIB).toBeCloseTo(6.1);
    expect(after.health.verdict).toBe("ok");
    expect(after.usage.memoryLevel).toBe("ok");
    expect(after.health.reasons).toEqual([]);
  });

  it("does not clear a full disk", () => {
    const after = withoutApp(sceneSnapshot("critical", 1, 1_800_000_000), "chrome", 2);
    expect(after.health.verdict).toBe("critical");
    expect(after.health.reasons[0]?.kind).toBe("diskFull");
  });
});

describe("tooltip", () => {
  it("names the culprit and the forecast, from the app's strings", () => {
    const lines = tooltipLines(sceneSnapshot("strained", 1, 0), "en", createTranslator("en"));
    expect(lines).toEqual([
      "Breathbar — Under strain",
      "Low memory: Google Chrome uses 6.1 GB",
      "Disk: 38 GB free — full in ~12 days",
      "Click for details",
    ]);
  });

  it("has no click line when all is good, like the app", () => {
    const lines = tooltipLines(sceneSnapshot("ok", 1, 0), "en", createTranslator("en"));
    expect(lines).toEqual(["Breathbar — All good", "Memory OK · Processor 11%", "Disk: 210 GB free"]);
  });
});
