import { describe, expect, it } from "vitest";
import type { QuitPhase } from "@/lib/ipc";
import { type Display, display, IDLE, type Local, noticeFor, reduce, type Step, statusKey } from "./quit-flow";

const STEPS: Step[] = ["idle", "confirm", "confirmForce", "sending"];
const PHASES: (QuitPhase | null)[] = [null, "quitting", "stillRunning", "forcing", "failed", "done"];

const local = (over: Partial<Local> = {}): Local => ({ ...IDLE, ...over });

describe("display (SPEC-0014 AC-8)", () => {
  // Every (local step × phase × dismissed) cell.
  for (const step of STEPS) {
    for (const phase of PHASES) {
      for (const dismissed of [false, true]) {
        it(`${step} × ${phase} × dismissed=${dismissed}`, () => {
          let want: Display;
          if (step !== "idle") want = step;
          else if (phase === null) want = "idle";
          else if (phase === "stillRunning" && dismissed) want = "idle";
          else want = phase;
          expect(display(local({ step, dismissed }), phase)).toBe(want);
        });
      }
    }
  }

  it.each([
    ["quitting", "done"],
    ["forcing", "done"],
    ["done", "done"],
    ["stillRunning", "stillRunning"],
    ["failed", "failed"],
    [null, "idle"],
  ] as const)("a missing frozen row with last phase %s shows %s", (phase, want) => {
    expect(display(IDLE, phase, true)).toBe(want);
  });

  // SPEC-0032 §3.9: off macOS Rust names the rows that left the panel and still run.
  it.each(["quitting", "forcing", "stillRunning", "failed", null] as const)(
    "a missing frozen row that still runs has not closed (last phase %s)",
    (phase) => {
      expect(display(local({ sent: true }), phase, true, true)).toBe("outOfSight");
      expect(display(local({ dismissed: true }), phase, true, true)).toBe("idle");
      expect(display(local({ step: "confirmForce" }), phase, true, true)).toBe("confirmForce");
      // Back in the panel: as ever.
      expect(display(IDLE, phase, false, true)).toBe(display(IDLE, phase));
      // Rust does not name it any more: it closed. Without a request there is nothing to say.
      expect(display(IDLE, phase, true, false)).toBe(phase === null ? "idle" : "done");
      expect(display(IDLE, phase, false, false)).toBe(display(IDLE, phase));
    },
  );

  it("an accepted request reads quitting until its phase arrives, done if the row leaves", () => {
    const sent = reduce(local({ step: "sending" }), { type: "resolved", outcome: "sent" });
    expect(display(sent, null)).toBe("quitting");
    expect(display(sent, null, true)).toBe("done");
    const seen = reduce(sent, { type: "seen", phase: "quitting" });
    expect(display(seen, null)).toBe("idle");
  });

  // Code review fix: a request sent from stillRunning/failed resolves while
  // the row still carries that phase; it must not read as the old phase.
  it.each([
    ["stillRunning", true, "forcing"],
    ["failed", true, "forcing"],
    ["stillRunning", false, "quitting"],
  ] as const)("a request sent from %s (force=%s) reads %s until a new phase arrives", (from, force, want) => {
    const open = local({ step: force ? "confirmForce" : "confirm", force, dismissed: !force });
    const sending = reduce(open, { type: "confirm", phase: from });
    const sent = reduce(sending, { type: "resolved", outcome: "sent" });
    expect(sent.sentFrom).toBe(from);
    expect(display(sent, from)).toBe(want);
    // The stale phase does not count as seen.
    expect(reduce(sent, { type: "seen", phase: from })).toBe(sent);
    const seen = reduce(sent, { type: "seen", phase: want });
    expect(seen.sent).toBe(false);
    expect(display(seen, want)).toBe(want);
    // A later stillRunning/failed is Rust's own again.
    expect(display(seen, from)).toBe(from);
  });
});

describe("reduce (SPEC-0014 AC-8)", () => {
  it("open → confirm → sending → idle", () => {
    const open = reduce(IDLE, { type: "open" });
    expect(open.step).toBe("confirm");
    expect(reduce(open, { type: "open" })).toBe(open);
    const sending = reduce(open, { type: "confirm", phase: null });
    expect(sending.step).toBe("sending");
    expect(reduce(sending, { type: "confirm", phase: null })).toBe(sending);
    expect(reduce(sending, { type: "cancel" })).toBe(sending);
    expect(reduce(sending, { type: "resolved", outcome: "sent" })).toMatchObject({ step: "idle", sent: true });
  });

  it("cancel and escape close a confirmation", () => {
    for (const type of ["cancel", "escape"] as const) {
      expect(reduce(local({ step: "confirm" }), { type }).step).toBe("idle");
      expect(reduce(local({ step: "confirmForce", force: true }), { type }).step).toBe("idle");
    }
    expect(reduce(IDLE, { type: "confirm", phase: null })).toBe(IDLE);
  });

  it.each(PHASES)("openForce in %s", (phase) => {
    const next = reduce(IDLE, { type: "openForce", phase });
    const allowed = phase === "stillRunning" || phase === "failed";
    expect(next.step).toBe(allowed ? "confirmForce" : "idle");
    if (allowed) expect(next.force).toBe(true);
  });

  it("gone shows its notice once; errors map to notices", () => {
    const gone = reduce(local({ step: "sending" }), { type: "resolved", outcome: "gone" });
    expect(gone).toMatchObject({ step: "idle", notice: "gone", sent: false });
    expect(statusKey(display(gone, null), gone.notice, true)).toBe("quit.error.gone");
    const reopened = reduce(gone, { type: "open" });
    expect(reopened.notice).toBeNull();
    expect(noticeFor("unknownApp")).toBe("gone");
    expect(noticeFor("denied")).toBe("denied");
    expect(noticeFor("notOwned")).toBe("notOwned");
    expect(noticeFor("noApp")).toBe("noApp");
    expect(noticeFor("tooEarly")).toBe("failed");
    expect(noticeFor(new Error("x"))).toBe("failed");
    expect(reduce(local({ step: "sending" }), { type: "rejected", error: "denied" })).toMatchObject({
      step: "idle",
      notice: "denied",
    });
  });

  it("dismiss hides the force offer; a new send re-arms it", () => {
    const dismissed = reduce(IDLE, { type: "dismiss" });
    expect(display(dismissed, "stillRunning")).toBe("idle");
    const resent = reduce(local({ step: "sending", dismissed: true }), { type: "resolved", outcome: "sent" });
    expect(resent.dismissed).toBe(false);
  });

  it("status keys", () => {
    expect(statusKey("quitting", null, true)).toBe("quit.status.quitting");
    expect(statusKey("stillRunning", null, true)).toBe("quit.status.stillRunning");
    expect(statusKey("stillRunning", null, false)).toBe("quit.status.stillRunningProcesses");
    expect(statusKey("outOfSight", null, true)).toBe("quit.status.stillRunningProcesses");
    expect(statusKey("forcing", null, true)).toBe("quit.status.forcing");
    expect(statusKey("failed", null, true)).toBe("quit.status.failed");
    expect(statusKey("done", "gone", true)).toBe("quit.done");
    expect(statusKey("idle", null, true)).toBeNull();
    expect(statusKey("confirm", "failed", true)).toBeNull();
  });
});
