import { describe, expect, it } from "vitest";
import buildRs from "../../src-tauri/build.rs?raw";
import main from "../../src-tauri/capabilities/main.json";
import settings from "../../src-tauri/capabilities/settings.json";

/**
 * SPEC-0013 AC-11: capability invariants, valid whatever later specs add.
 * Coexists with SPEC-0012's `system_links::tests::acl_lists_commands`.
 */
type Capability = { windows: string[]; permissions: string[] };

const files: Record<string, Capability> = { "main.json": main, "settings.json": settings };

/** The commands in build.rs's `AppManifest::new().commands(&[...])`. */
function manifestCommands(): string[] {
  const list = /\.commands\(&\[([^\]]*)\]/.exec(buildRs)?.[1];
  if (list === undefined) throw new Error("no AppManifest command list in build.rs");
  return [...list.matchAll(/"([a-z_]+)"/g)].map((m) => m[1] ?? "");
}

const permissionOf = (command: string) => `allow-${command.replaceAll("_", "-")}`;

describe("capabilities (AC-11)", () => {
  it("settings.json: the settings window and exactly its seven permissions", () => {
    expect(settings.windows).toEqual(["settings"]);
    expect(new Set(settings.permissions)).toEqual(
      new Set([
        "core:event:allow-listen",
        "core:event:allow-unlisten",
        "allow-get-settings",
        "allow-set-settings",
        "allow-close-settings",
        "allow-settings-ready",
        "allow-quit-breathbar",
      ]),
    );
    expect(settings.permissions).toHaveLength(7);
  });

  it("main.json: the panel reads settings and opens the window, nothing more", () => {
    expect(main.windows).toEqual(["main"]);
    expect(main.permissions).toEqual(expect.arrayContaining(["allow-get-settings", "allow-open-settings"]));
    for (const p of ["allow-set-settings", "allow-close-settings", "allow-settings-ready", "allow-get-locale"]) {
      expect(main.permissions).not.toContain(p);
    }
  });

  it.each(Object.entries(files))("%s has no core:default and no core:window:*", (_name, cap) => {
    expect(cap.permissions).not.toContain("core:default");
    expect(cap.permissions.filter((p) => p.startsWith("core:window:"))).toEqual([]);
  });

  it("every allow-* maps to a build.rs command, and every command is granted", () => {
    const commands = manifestCommands();
    expect(commands).toContain("set_settings");
    expect(commands).not.toContain("get_locale");
    const allowed = new Set(commands.map(permissionOf));
    const granted = new Set<string>();
    for (const cap of Object.values(files)) {
      for (const p of cap.permissions.filter((x) => x.startsWith("allow-"))) {
        expect(allowed, p).toContain(p);
        granted.add(p);
      }
    }
    for (const c of commands) expect(granted, c).toContain(permissionOf(c));
  });
});
