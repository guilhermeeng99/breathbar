import { spawnSync } from "node:child_process";
import { describe, expect, it } from "vitest";
import checks from "../../scripts/lib/updater-e2e-checks.sh?raw";
import script from "../../scripts/updater-e2e.sh?raw";

/**
 * SPEC-0022 AC-12/AC-13, code review fixes: the log checks and the run order
 * of scripts/updater-e2e.sh (the script itself needs signed bundles).
 */

/** Runs `body` in bash after the checks; returns the exit status. */
function bash(body: string, input = ""): { status: number | null; stderr: string } {
  const prelude = `set -euo pipefail\ndie() { echo "$*" >&2; exit 7; }\n${checks}\n`;
  const r = spawnSync("bash", ["-c", prelude + body], { input, encoding: "utf8" });
  return { status: r.status, stderr: r.stderr };
}

const OLD = [
  "[INFO] Breathbar 0.0.0 started",
  "[DEBUG] sampler: sample 1",
  "[DEBUG] sampler: sample 2",
  "[INFO] update: installed 0.0.1, restarting",
].join("\n");

describe("log_sampled_after_start", () => {
  it("0.0.0's own samples before the 0.0.1 start line do not count", () => {
    const log = `${OLD}\n[INFO] Breathbar 0.0.1 started\n`;
    expect(bash("log_relaunched", log).status).toBe(0);
    expect(bash("log_sampled_after_start", log).status).toBe(1);
  });

  it("a sample after the 0.0.1 start line counts", () => {
    const log = `${OLD}\n[INFO] Breathbar 0.0.1 started\n[DEBUG] sampler: sample 1\n`;
    expect(bash("log_sampled_after_start", log).status).toBe(0);
  });

  it("no start line, no sample (and no relaunch)", () => {
    expect(bash("log_sampled_after_start", OLD).status).toBe(1);
    expect(bash("log_relaunched", OLD).status).toBe(1);
  });

  it("a large log ahead of the match is not a SIGPIPE miss under pipefail", () => {
    const big = `${"x".repeat(200)}\n`.repeat(5000);
    const log = `${big}[INFO] Breathbar 0.0.1 started\n[DEBUG] sampler: sample 1\n${big}`;
    expect(bash("cat | log_sampled_after_start", log).status).toBe(0);
    expect(bash("cat | log_relaunched", log).status).toBe(0);
  });
});

describe("wait_until", () => {
  it("returns once the command succeeds", () => {
    expect(bash("wait_until 5 late true; echo ok").status).toBe(0);
  });

  it("dies with the message when the time is up (AC-12's 30 s bound)", () => {
    const r = bash("wait_until 1 'no tick within 1 s' false");
    expect(r.status).toBe(7);
    expect(r.stderr).toContain("no tick within 1 s");
  });
});

describe("updater-e2e.sh run order", () => {
  const at = (needle: string) => {
    const i = script.indexOf(needle);
    expect(i, needle).toBeGreaterThanOrEqual(0);
    return i;
  };

  it("AC-13 samples Ready in a run without APPLY_WHEN_READY, before the AC-12 run", () => {
    const readyLaunch = at('launch "$tmp/ready.out"');
    const lineEnd = script.indexOf("\n", readyLaunch);
    expect(script.slice(readyLaunch, lineEnd)).not.toContain("APPLY_WHEN_READY");
    expect(script.slice(at("launch() {"), at("app_pid() {"))).not.toContain("APPLY_WHEN_READY");
    const waitReady = at('"$watchdog (log: $tmp/ready.out)" ready_logged');
    const sample = at('ready_kb="$(rss_kb)"');
    const applyLaunch = at('launch "$tmp/old.out" --env BREATHBAR_UPDATER_APPLY_WHEN_READY=1');
    expect(readyLaunch).toBeLessThan(waitReady);
    expect(waitReady).toBeLessThan(sample);
    expect(sample).toBeLessThan(applyLaunch);
  });

  it("AC-12 waits for a post-start sample with a 30 s bound", () => {
    expect(script).toContain("sampled() { new_log | log_sampled_after_start; }");
    expect(at('wait_until 30 "AC-12:')).toBeGreaterThan(at("relaunched\n"));
  });
});
