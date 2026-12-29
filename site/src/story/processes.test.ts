import { describe, expect, it } from "vitest";
import { createTranslator } from "@/lib/i18n";
import copy from "../../copy.json";
import { SCENES as DEMO, sceneSnapshot } from "../demo/scenes";
import { tooltipLines } from "../demo/tooltip";
import { CHROME_MB, countedAt, CULPRIT_APP, PROCESSES, processRowsHtml } from "./processes";

const snapshot = sceneSnapshot("strained", 1, 0);
const rows = snapshot.apps.status === "ready" ? snapshot.apps.rows : [];
const plain = (html: string) => html.replace(/<[^>]+>/g, "");

describe("the numbers of the story (SPEC-0037 AC-3)", () => {
  it("says what the app says about the demo's Mac", () => {
    expect(tooltipLines(snapshot, "en", createTranslator("en"))).toContain(plain(copy.sentence.titleHtml));
  });

  it("counts the processes of Google Chrome up to that number", () => {
    const chrome = rows.find((row) => row.key === CULPRIT_APP);
    expect(CHROME_MB).toHaveLength(chrome?.processCount ?? 0);
    expect(copy.sentence.body).toContain(`${CHROME_MB.length} processes`);
    const total = CHROME_MB.reduce((sum, mb) => sum + mb, 0);
    expect(total / 1024).toBeCloseTo((chrome?.memoryBytes ?? 0) / 1024 ** 3, 3);
    expect(plain(copy.sentence.titleHtml).endsWith(countedAt(1))).toBe(true);
    expect(countedAt(0)).toBe("812 MB");
  });

  it("lists nothing the demo's Mac does not have", () => {
    for (const row of rows) {
      const own = PROCESSES.filter((process) => process.app === row.key);
      expect(own.length, row.name).toBeGreaterThan(0);
      expect(own.length, row.name).toBeLessThanOrEqual(row.processCount);
      expect(own.reduce((sum, { mb }) => sum + mb, 0) * 1024 ** 2, row.name).toBeLessThanOrEqual(row.memoryBytes);
    }
    const listed = PROCESSES.filter(({ app }) => app === CULPRIT_APP).map(({ mb }) => mb);
    expect(listed).toEqual(CHROME_MB.slice(0, listed.length));
    expect(DEMO).toContain(snapshot.health.verdict);
  });

  it("is sorted by memory, like the lists it stands for, and has no process twice", () => {
    const sizes = PROCESSES.map(({ mb }) => mb);
    expect([...sizes].sort((a, b) => b - a)).toEqual(sizes);
    expect(new Set(PROCESSES.map(({ pid }) => pid)).size).toBe(PROCESSES.length);
  });

  it("is in the page as text", () => {
    const list = new DOMParser().parseFromString(processRowsHtml(), "text/html");
    expect(list.querySelectorAll(".row")).toHaveLength(PROCESSES.length);
    expect(list.querySelector(".row")?.textContent).toBe("WindowServer11.41.12 GB402");
  });
});
