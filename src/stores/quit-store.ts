import { create } from "zustand";
import { type QuitPhase, quitApp } from "@/lib/ipc";
import { IDLE, type Local, type QuitEvent, reduce } from "@/lib/quit-flow";

/** Where the confirmation was opened: the row or the verdict card. */
export type Origin = "row" | "verdict";

export type QuitEntry = Local & { origin: Origin };

const IDLE_ENTRY: QuitEntry = { ...IDLE, origin: "row" };

type QuitStore = {
  entries: Readonly<Record<string, QuitEntry>>;
  /** Bumped by `reset`: answers to requests from before a hide are dropped. */
  epoch: number;
  dispatch: (key: string, event: QuitEvent, origin?: Origin) => void;
  /** Activates the open confirmation's OK: one `quit_app` call at most. `phase`: the row's phase now. */
  send: (key: string, phase: QuitPhase | null) => void;
  /** `panel-store.resetView()`: nothing local survives a hide (§3.1 item 9). */
  reset: () => void;
};

/**
 * Local quit state per row key (SPEC-0014 §3.7). Rust's phase is not kept
 * here: it comes with each snapshot.
 */
export const useQuitStore = create<QuitStore>()((set, get) => ({
  entries: {},
  epoch: 0,
  dispatch: (key, event, origin) =>
    set((s) => {
      const current = s.entries[key] ?? IDLE_ENTRY;
      const next = reduce(current, event);
      const withOrigin = origin !== undefined && next.step !== current.step ? { ...next, origin } : next;
      if (withOrigin === current) return s;
      return { entries: { ...s.entries, [key]: { ...current, ...withOrigin } } };
    }),
  send: (key, phase) => {
    const entry = get().entries[key];
    if (entry === undefined || (entry.step !== "confirm" && entry.step !== "confirmForce")) return;
    const { epoch, dispatch } = get();
    dispatch(key, { type: "confirm", phase });
    const current = () => get().epoch === epoch;
    quitApp(key, entry.force).then(
      (outcome) => {
        if (current()) dispatch(key, { type: "resolved", outcome });
      },
      (error: unknown) => {
        // tooEarly is unreachable from the UI (Rust's force guard); log it.
        if (error === "tooEarly" || typeof error !== "string") console.error("quit_app failed", error);
        if (current()) dispatch(key, { type: "rejected", error });
      },
    );
  },
  reset: () => set((s) => ({ entries: {}, epoch: s.epoch + 1 })),
}));

/** The entry for `key` (idle when none). */
export function entryOf(entries: Readonly<Record<string, QuitEntry>>, key: string): QuitEntry {
  return entries[key] ?? IDLE_ENTRY;
}

export function resetQuitStore() {
  useQuitStore.setState({ entries: {}, epoch: 0 });
}
