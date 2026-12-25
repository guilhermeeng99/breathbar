import type { QuitError, QuitOutcome, QuitPhase } from "@/lib/ipc";

/**
 * The quit UI state machine (SPEC-0014 §3.8), pure. A local step per key
 * (`idle → confirm → sending → idle`, `idle → confirmForce → sending → idle`)
 * is combined with Rust's phase by `display`.
 */
export type Step = "idle" | "confirm" | "confirmForce" | "sending";

/** One status line after a command answer (§3.1 item 7). */
export type Notice = "gone" | "denied" | "notOwned" | "noApp" | "failed";

export type Local = {
  step: Step;
  /** The confirmation being shown or sent is the force one. */
  force: boolean;
  notice: Notice | null;
  /** "Deixar aberto": hide the force offer until the panel hides. */
  dismissed: boolean;
  /** Rust accepted a request; no phase seen for it yet. */
  sent: boolean;
  /** The row's phase when the request went out: a snapshot still carrying it is stale. */
  sentFrom: QuitPhase | null;
};

export const IDLE: Local = { step: "idle", force: false, notice: null, dismissed: false, sent: false, sentFrom: null };

export type QuitEvent =
  | { type: "open" }
  | { type: "openForce"; phase: QuitPhase | null }
  | { type: "cancel" }
  | { type: "escape" }
  /** `phase`: the row's phase when the request goes out. */
  | { type: "confirm"; phase: QuitPhase | null }
  | { type: "resolved"; outcome: QuitOutcome }
  | { type: "rejected"; error: unknown }
  | { type: "dismiss" }
  /** A snapshot carried `phase` for the key: `sent` is done once it differs from `sentFrom`. */
  | { type: "seen"; phase: QuitPhase | null };

export type Display =
  | "idle"
  | "confirm"
  | "confirmForce"
  | "sending"
  | "quitting"
  | "stillRunning"
  | "forcing"
  | "failed"
  | "done"
  /** Not in the panel, but not closed: Windows and Linux only (SPEC-0032 §3.9). */
  | "outOfSight";

/** `unknownApp` reads as gone; `tooEarly` cannot come from the UI. */
export function noticeFor(error: unknown): Notice {
  switch (error as QuitError) {
    case "unknownApp":
      return "gone";
    case "denied":
      return "denied";
    case "notOwned":
      return "notOwned";
    // Idle again, not the next confirmation: a double click would send it (§3.1 item 7).
    case "noApp":
      return "noApp";
    default:
      return "failed";
  }
}

export function canForce(phase: QuitPhase | null): boolean {
  return phase === "stillRunning" || phase === "failed";
}

export function reduce(local: Local, event: QuitEvent): Local {
  switch (event.type) {
    case "open":
      return local.step === "idle" ? { ...local, step: "confirm", force: false, notice: null } : local;
    case "openForce":
      return local.step === "idle" && canForce(event.phase)
        ? { ...local, step: "confirmForce", force: true, notice: null }
        : local;
    case "cancel":
    case "escape":
      return local.step === "confirm" || local.step === "confirmForce" ? { ...local, step: "idle" } : local;
    case "confirm":
      return local.step === "confirm" || local.step === "confirmForce" ? { ...local, step: "sending", sentFrom: event.phase }
        : local;
    case "resolved":
      return {
        ...local,
        step: "idle",
        sent: event.outcome === "sent",
        dismissed: event.outcome === "sent" ? false : local.dismissed,
        notice: event.outcome === "gone" ? "gone" : null,
      };
    case "rejected":
      return { ...local, step: "idle", notice: noticeFor(event.error) };
    case "dismiss":
      return { ...local, dismissed: true };
    case "seen":
      return local.sent && event.phase !== null && event.phase !== local.sentFrom
        ? { ...local, sent: false }
        : local;
  }
}

/**
 * What the row shows. A local confirmation or send wins; then a frozen row
 * missing from the snapshot (`missing`, `phase` = its last phase) whose quit
 * was under way reads `done`; then Rust's phase; then idle. Off macOS Rust says
 * whether such a row is still `running`, so there its last phase is no guess.
 */
export function display(local: Local, phase: QuitPhase | null, missing = false, running?: boolean): Display {
  if (local.step !== "idle") return local.step;
  if (missing && running) return local.dismissed ? "idle" : "outOfSight";
  if (missing && running === false && phase !== null) return "done";
  if (missing && (phase === "quitting" || phase === "forcing" || phase === "done" || local.sent)) {
    return "done";
  }
  // A resolved request whose row still carries the phase from before it (§3.8).
  if (local.sent && (phase === "stillRunning" || phase === "failed")) {
    return local.force ? "forcing" : "quitting";
  }
  switch (phase) {
    case null:
      return local.sent ? "quitting" : "idle";
    case "stillRunning":
      return local.dismissed ? "idle" : "stillRunning";
    default:
      return phase;
  }
}

/**
 * The status line's message key for a display (and a notice when idle).
 * `asksApp` = the row's `quitAsksApp`: without an app there is no save window.
 */
export function statusKey(shown: Display, notice: Notice | null, asksApp: boolean): string | null {
  switch (shown) {
    case "quitting":
      return "quit.status.quitting";
    case "stillRunning":
      return asksApp ? "quit.status.stillRunning" : "quit.status.stillRunningProcesses";
    case "outOfSight":
      return "quit.status.stillRunningProcesses";
    case "forcing":
      return "quit.status.forcing";
    case "failed":
      return "quit.status.failed";
    case "done":
      return "quit.done";
    case "idle":
      return notice === null ? null : `quit.error.${notice}`;
    default:
      return null;
  }
}
