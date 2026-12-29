import { beforeEach, describe, expect, it, vi } from "vitest";

/** The icon in the header has two owners, one after the other (SPEC-0037 AC-5). */
async function freshIcon() {
  vi.resetModules();
  document.documentElement.removeAttribute("data-level");
  document.body.innerHTML = '<span class="tray" role="img" aria-label="Breathbar\'s icon"></span>';
  const icon = await import("./icon");
  const tray = document.querySelector<HTMLElement>(".tray");
  return { ...icon, level: () => document.documentElement.dataset.level, tray };
}

describe("the icon in the header", () => {
  let icon: Awaited<ReturnType<typeof freshIcon>>;
  beforeEach(async () => {
    icon = await freshIcon();
  });

  it("shows the story's level while the story is on screen, whatever the demo says", () => {
    icon.setStoryLevel("ok");
    icon.setDemoLevel("strained", "Under strain");
    expect(icon.level()).toBe("ok");
    expect(icon.tray?.title).toBe("");
    icon.setStoryLevel("strained");
    expect(icon.level()).toBe("strained");
  });

  it("shows the demo's level and its text after the story, and the story's again on the way back", () => {
    icon.setStoryLevel("ok");
    icon.setDemoLevel("critical", "Critical\nDisk almost full");
    icon.setStoryLevel(null);
    expect(icon.level()).toBe("critical");
    expect(icon.tray?.title).toBe("Critical\nDisk almost full");
    icon.setStoryLevel("ok");
    expect(icon.level()).toBe("ok");
    expect(icon.tray?.title).toBe("");
  });

  it("tells a screen reader the level it shows", () => {
    icon.setStoryLevel("ok");
    const calm = icon.tray?.getAttribute("aria-label");
    icon.setStoryLevel("strained");
    expect(icon.tray?.getAttribute("aria-label")).not.toBe(calm);
    expect(icon.tray?.getAttribute("aria-label")).toMatch(/strain/i);
  });

  it("changes nothing before one of the two has spoken", () => {
    icon.setStoryLevel(null);
    expect(icon.level()).toBeUndefined();
  });
});
