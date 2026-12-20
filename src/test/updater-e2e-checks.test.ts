import { spawnSync } from "node:child_process";
import { describe, expect, it } from "vitest";
import checks from "../../scripts/lib/updater-e2e-checks.sh?raw";
import script from "../../scripts/updater-e2e.sh?raw";

/**
 * SPEC-0022 AC-12/AC-13, code review fixes: the log checks and the run order
 * of scripts/updater-e2e.sh (the script itself needs signed bundles).
 */

/** Runs `body` in bash after the checks; returns the exit status. */
function bash(body: string, input = ""): { status: number | null; stdout: string; stderr: string } {
  const prelude = `set -euo pipefail\nunset BREATHBAR_E2E_AUTOCONTINUE_FILE\ndie() { echo "$*" >&2; exit 7; }\n${checks}\n`;
  const r = spawnSync("bash", ["-c", prelude + body], { input, encoding: "utf8" });
  return { status: r.status, stdout: r.stdout, stderr: r.stderr };
}

/** Runs `body` with BREATHBAR_E2E_AUTOCONTINUE_FILE=$f in a fresh temp dir $d. */
function auto(body: string) {
  return bash(
    `d="$(mktemp -d)"; trap 'rm -rf "$d"' EXIT\nexport BREATHBAR_E2E_AUTOCONTINUE_FILE="$d/go"; f="$d/go"\n${body}`,
  );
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

describe("log_fda_after_update (AC-15, owner mode)", () => {
  const before = "[INFO] Breathbar 0.0.0 started\n[INFO] privacy: fda=Granted (Launch)\n";

  it("reads the first fda line after the 0.0.1 start line", () => {
    const log = `${before}${OLD}\n[INFO] Breathbar 0.0.1 started\n[INFO] privacy: fda=Granted (Launch)\n`;
    const r = bash("log_fda_after_update", log);
    expect(r.status).toBe(0);
    expect(r.stdout).toBe("Granted\n");
  });

  it("a lost grant reads as Denied, not the 0.0.0 line before it", () => {
    const log = `${before}[INFO] Breathbar 0.0.1 started\n[INFO] privacy: fda=Denied (Launch)\n[INFO] privacy: fda=Granted (was Denied, Focus)\n`;
    expect(bash("log_fda_after_update", log).stdout).toBe("Denied\n");
  });

  it("no 0.0.1 start, or no probe yet: fails with no output", () => {
    for (const log of [before, `${before}[INFO] Breathbar 0.0.1 started\n`]) {
      const r = bash("log_fda_after_update", log);
      expect(r.status).toBe(1);
      expect(r.stdout).toBe("");
    }
  });

  it("a large log is not a SIGPIPE miss under pipefail", () => {
    const big = `${"x".repeat(200)}\n`.repeat(5000);
    const log = `[INFO] Breathbar 0.0.1 started\n[INFO] privacy: fda=Granted (Launch)\n${big}`;
    expect(bash("cat | log_fda_after_update", log).stdout).toBe("Granted\n");
  });
});

describe("owner_reply", () => {
  it("reads one line from stdin by default", () => {
    const r = bash('owner_reply "Press Enter… "', "y\n");
    expect(r.status).toBe(0);
    expect(r.stdout).toBe("y\n");
    expect(r.stderr).toContain("Press Enter");
  });

  it("dies on a closed stdin instead of running on", () => {
    expect(bash('owner_reply "Press Enter… "').status).toBe(7);
  });

  it("with the autocontinue file: prints its first line, then deletes it", () => {
    const r = auto(
      `printf 'yes\\nignored\\n' >"$f"; owner_reply "Press Enter… " 5; test ! -e "$f"`,
    );
    expect(r.status).toBe(0);
    expect(r.stdout).toBe("yes\n");
    expect(r.stderr).toContain("(waiting for ");
  });

  it("with the autocontinue file: a file created later is picked up", () => {
    const r = auto(`(sleep 1; : >"$f") & owner_reply "Press Enter… " 10; test ! -e "$f"`);
    expect(r.status).toBe(0);
    expect(r.stdout).toBe("\n");
  });

  it("with the autocontinue file: dies when it never appears", () => {
    const r = auto('owner_reply "Press Enter… " 1');
    expect(r.status).toBe(7);
    expect(r.stderr).toContain("within 1 s");
  });

  it("yes_reply accepts y/yes/s/sim only", () => {
    for (const a of ["y", "Yes", " sim ", "S"]) expect(bash(`yes_reply "${a}"`).status, a).toBe(0);
    for (const a of ["", "n", "no", "não"]) expect(bash(`yes_reply "${a}"`).status, a).toBe(1);
  });
});

describe("log_mark / log_since (rotation-safe log reads)", () => {
  const setup = `d="$(mktemp -d)"; trap 'rm -rf "$d"' EXIT; l="$d/Breathbar.log"\n`;

  it("no rotation: prints only what was written after the mark", () => {
    const r = bash(
      `${setup}printf 'old\\n' >"$l"; read -r i o < <(log_mark "$l"); printf 'new\\n' >>"$l"; log_since "$l" "$i" "$o"`,
    );
    expect(r.status).toBe(0);
    expect(r.stdout).toBe("new\n");
  });

  it("rotated after the mark: the rest of the renamed file, then the new one", () => {
    const r = bash(
      `${setup}printf 'old\\n' >"$l"; read -r i o < <(log_mark "$l")
printf 'mid\\n' >>"$l"; mv "$l" "$d/Breathbar_2026-12-20_10-00-00.log"; printf 'new\\n' >"$l"
log_since "$l" "$i" "$o"`,
    );
    expect(r.status).toBe(0);
    expect(r.stdout).toBe("mid\nnew\n");
  });

  it("missing log at the mark: prints the whole file written later", () => {
    const r = bash(
      `${setup}read -r i o < <(log_mark "$l"); printf 'new\\n' >"$l"; log_since "$l" "$i" "$o"`,
    );
    expect(r.status).toBe(0);
    expect(r.stdout).toBe("new\n");
  });
});

describe("updater-e2e.sh owner mode", () => {
  it("installs with ditto (no DMG, no browser) and checks FDA from the log after the relaunch", () => {
    const owner = script.slice(
      script.indexOf('if [[ "$mode" == owner ]]'),
      script.indexOf("# 5. Agent mode"),
    );
    expect(owner).not.toContain("hdiutil");
    expect(owner).not.toContain("read -r");
    expect(owner).toContain('ditto "$tmp/old/Breathbar.app" "$apps"');
    const offset = owner.indexOf('log_mark "$log_file"');
    expect(offset).toBeGreaterThan(owner.indexOf("quit_seen"));
    expect(offset).toBeLessThan(owner.indexOf("BREATHBAR_UPDATER_ENDPOINT"));
    expect(owner).toContain("log_fda_after_update");
    expect(owner).toContain('log_since "$log_file" "$log_inode" "$log_offset"');
    // A stale reply file is removed before anything is installed.
    const stale = owner.indexOf('rm -f "$BREATHBAR_E2E_AUTOCONTINUE_FILE"');
    expect(stale).toBeGreaterThan(-1);
    expect(stale).toBeLessThan(owner.indexOf('ditto "$tmp/old/Breathbar.app" "$apps"'));
    for (const label of [
      "installed 0.0.1",
      "no com.apple.quarantine",
      "check-signature.sh",
      "designated requirement unchanged",
      "Full Disk Access kept",
      "no Gatekeeper prompt",
    ]) {
      expect(owner, label).toContain(`check "${label}`);
    }
  });
});

describe("updater-e2e.sh temp folder", () => {
  it("uses the canonical path, so pgrep -f finds the bundles it launched", () => {
    // macOS TMPDIR ends with "/" ("…/T//breathbar-…") and /var links to
    // /private/var; the running binary's path has neither. Found on the
    // owner's Mac 2026-12-20: AC-13 died with "is not running".
    expect(script).toMatch(/tmp="\$\(cd "\$\(mktemp -d [^\n]*\)" && pwd -P\)"/);
  });
});

describe("updater-e2e.sh process matching", () => {
  it("anchors every pgrep -f / pkill -f to the start of the command line", () => {
    // Unanchored, the pattern also matched a shell whose command line merely
    // contained the bundle path (owner run, 2026-12-20).
    const uses = script.match(/\b(pgrep|pkill) -f "[^"]*"/g) ?? [];
    expect(uses.length).toBeGreaterThan(0);
    for (const use of uses) expect(use, use).toMatch(/-f "\^/);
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
