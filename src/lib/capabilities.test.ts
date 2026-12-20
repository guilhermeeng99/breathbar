import { describe, expect, it } from "vitest";
import buildRs from "../../src-tauri/build.rs?raw";
import main from "../../src-tauri/capabilities/main.json";
import onboarding from "../../src-tauri/capabilities/onboarding.json";
import settings from "../../src-tauri/capabilities/settings.json";

/**
 * SPEC-0013 AC-11 and SPEC-0016 AC-10: capability invariants, valid
 * whatever later specs add.
 * Coexists with SPEC-0012's `system_links::tests::acl_lists_commands`.
 */
type Capability = { windows: string[]; permissions: string[] };

const files: Record<string, Capability> = {
  "main.json": main,
  "settings.json": settings,
  "onboarding.json": onboarding,
};

/** SPEC-0016 §3.5: the seven new commands. */
const SPEC_0016 = [
  "allow-get-login-item",
  "allow-set-login-item",
  "allow-open-login-items-settings",
  "allow-get-app-info",
  "allow-open-project-page",
  "allow-onboarding-ready",
  "allow-finish-onboarding",
];

/** The commands in build.rs's `AppManifest::new().commands(&[...])`. */
function manifestCommands(): string[] {
  const list = /\.commands\(&\[([^\]]*)\]/.exec(buildRs)?.[1];
  if (list === undefined) throw new Error("no AppManifest command list in build.rs");
  return [...list.matchAll(/"([a-z_]+)"/g)].map((m) => m[1] ?? "");
}

const permissionOf = (command: string) => `allow-${command.replaceAll("_", "-")}`;

describe("capabilities (AC-11)", () => {
  it("settings.json: the settings window and exactly its permissions", () => {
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
        // SPEC-0015 §3.10.
        "allow-set-app-muted",
        "notification:allow-is-permission-granted",
        // SPEC-0016.
        "allow-get-login-item",
        "allow-set-login-item",
        "allow-open-login-items-settings",
        "allow-get-app-info",
        "allow-open-project-page",
        // SPEC-0022 §3.5.
        "allow-get-update-status",
        "allow-check-for-updates",
        "allow-apply-update",
      ]),
    );
    expect(settings.permissions).toHaveLength(17);
  });

  it("onboarding.json: the onboarding window and exactly its permissions (SPEC-0016)", () => {
    expect(onboarding.windows).toEqual(["onboarding"]);
    expect(new Set(onboarding.permissions)).toEqual(
      new Set([
        "core:event:allow-listen",
        "core:event:allow-unlisten",
        "allow-get-settings",
        "allow-set-settings",
        "allow-get-login-item",
        "allow-set-login-item",
        "allow-open-login-items-settings",
        "allow-onboarding-ready",
        "allow-finish-onboarding",
        "allow-quit-breathbar",
        // SPEC-0015 §3.10: the plugin's init script.
        "notification:allow-is-permission-granted",
      ]),
    );
    expect(onboarding.permissions).toHaveLength(11);
  });

  it("main.json grants the mute command (SPEC-0015 §3.10)", () => {
    expect(main.permissions).toContain("allow-set-app-muted");
  });

  it.each(Object.entries(files))(
    "%s: the notification plugin's injected script may only ask is_permission_granted (SPEC-0015 §3.10)",
    (_name, cap) => {
      expect(cap.permissions).toContain("notification:allow-is-permission-granted");
      const plugin = cap.permissions.filter((p) => p.startsWith("notification:"));
      expect(plugin).toEqual(["notification:allow-is-permission-granted"]);
    },
  );

  it("main.json: the panel reads settings and opens the window, nothing more", () => {
    expect(main.windows).toEqual(["main"]);
    expect(main.permissions).toEqual(expect.arrayContaining(["allow-get-settings", "allow-open-settings"]));
    for (const p of ["allow-set-settings", "allow-close-settings", "allow-settings-ready", "allow-get-locale", ...SPEC_0016]) {
      expect(main.permissions).not.toContain(p);
    }
  });

  it("updater commands: exactly the windows of SPEC-0022 §3.5", () => {
    const has = (cap: Capability, p: string) => cap.permissions.includes(p);
    expect(has(main, "allow-get-update-status") && has(main, "allow-apply-update")).toBe(true);
    expect(has(main, "allow-check-for-updates")).toBe(false);
    for (const p of ["allow-get-update-status", "allow-check-for-updates", "allow-apply-update"]) {
      expect(has(settings, p), p).toBe(true);
      expect(has(onboarding, p), p).toBe(false);
    }
  });

  it.each(Object.entries(files))("%s grants no updater:* or process:* permission (SPEC-0022 AC-8)", (_name, cap) => {
    expect(cap.permissions.filter((p) => p.startsWith("updater:") || p.startsWith("process:"))).toEqual([]);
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
