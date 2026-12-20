// The one Node API a test uses (updater-e2e-checks.test.ts runs bash), typed
// here instead of adding @types/node to a browser-only tsconfig.
declare module "node:child_process" {
  export function spawnSync(
    command: string,
    args: readonly string[],
    options: { input?: string; encoding: "utf8" },
  ): { status: number | null; stdout: string; stderr: string };
}
