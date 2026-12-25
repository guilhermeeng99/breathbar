import { describe, expect, it } from "vitest";
import form from "../../.github/ISSUE_TEMPLATE/bug_report.yml?raw";
import linux from "../../docs/install-linux.md?raw";
import windows from "../../docs/install-windows.md?raw";
import en from "../../locales/en.json";
import ptBR from "../../locales/pt-BR.json";

/** SPEC-0035 §3.8: what a friend copies from the guides works, in Portuguese too. */

/** The lines of a part of a guide that stand in a block of commands. */
function commands(guide: string, heading?: string): string[] {
  const part = heading === undefined ? guide : guide.split(`\n${heading}\n`)[1]?.split(/\n#{2,3} /)[0];
  expect(part, `the part ${heading}`).toBeDefined();
  const blocks = [...(part ?? "").matchAll(/^ *```(?:sh|powershell)\n([\s\S]*?)^ *```$/gm)];
  return blocks.flatMap((block) => (block[1] ?? "").split("\n").map((line) => line.trim())).filter((line) => line !== "");
}

const APP_IMAGE = "~/Applications/Breathbar.AppImage";

describe("install-linux.md", () => {
  it("asks for the check in English, because it says to look for OK", () => {
    const checks = commands(linux).filter((line) => line.includes("sha256sum"));
    expect(checks).toEqual(["LC_ALL=C sha256sum -c SHA256SUMS.txt --ignore-missing"]);
    expect(linux).toContain("must say `OK`");
  });

  it("starts Breathbar so that it stays when the terminal closes", () => {
    // A program that writes to a terminal that is gone gets an error, so the output goes too.
    const starts = commands(linux).filter((line) => /(^|\s)(breathbar|~\/\S+\.AppImage)(\s|$)/.test(line));
    const own = starts.filter((line) => !/^(mv|chmod) /.test(line));
    expect(own).toHaveLength(3);
    for (const line of own) expect(line).toMatch(/^(\w+=\S+ )?setsid -f \S.* > \/dev\/null 2>&1$/);
  });

  it("makes the AppImage executable, the first time and after an update", () => {
    for (const heading of ["### The AppImage", "## Update"]) {
      const lines = commands(linux, heading);
      expect(lines).toContain(`mv Breathbar_X.Y.Z-preview.N_amd64.AppImage ${APP_IMAGE}`);
      expect(lines).toContain(`chmod +x ${APP_IMAGE}`);
    }
  });

  it("says to quit before a start with a variable, which a second start does not get", () => {
    const [before] = linux.split("WEBKIT_DISABLE_DMABUF_RENDERER=1 setsid");
    expect(before?.split("If the panel is empty")[1]).toContain("quit Breathbar first");
  });
});

it("the guides name buttons as Breathbar does, in both languages", () => {
  for (const [guide, english, portuguese] of [
    [linux, en.loginItem.label, ptBR.loginItem.label],
    [windows, en.windows.loginItem.label, ptBR.windows.loginItem.label],
    [linux, en.panel.quit, ptBR.panel.quit],
    [windows, en.panel.quit, ptBR.panel.quit],
  ] as const) {
    expect(guide).toMatch(new RegExp(`\\*\\*${english}\\*\\*,?\\s\\(?"${portuguese}"`));
  }
});

it("the bug form takes the log as a file", () => {
  // With `render` the field takes no file, and GitHub refuses a text as long as a log.
  const log = form.split(/^ {2}- type: /m).find((field) => /^ {4}id: log$/m.test(field));
  expect(log).toContain("drag the file into this field");
  expect(form).not.toMatch(/^\s*render:/m);
  for (const guide of [linux, windows]) {
    expect(guide).toMatch(/\*\*Read `Breathbar\.log` before you send it\*\*/);
    expect(guide).toMatch(/drag the\s+file into the field "Log"/);
  }
});
