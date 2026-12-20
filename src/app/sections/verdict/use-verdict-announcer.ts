import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { useEffect, useRef, useState } from "react";
import { useLocale, useT } from "@/lib/i18n-context";
import type { Level, PanelSnapshot } from "@/lib/ipc";
import { verdictSentence } from "@/lib/reasons";
import { usePanelStore } from "@/stores/panel-store";

/** At most one announcement per minute (UX §8). */
export const ANNOUNCE_INTERVAL_MS = 60_000;

type State = {
  /** The store's `seq` when watching (re)started; higher ones count. */
  baseSeq: number;
  /** Last level seen; `null` until the baseline snapshot arrives. */
  level: Level | null;
  lastSeq: number;
  /** `Date.now()` of the last announcement. */
  announcedAt: number | null;
  /** Level last announced (or the baseline's). */
  announcedLevel: Level | null;
  timer: ReturnType<typeof setTimeout> | null;
};

function fresh(): State {
  const seq = usePanelStore.getState().snapshot?.seq ?? -1;
  return { baseSeq: seq, level: null, lastSeq: seq, announcedAt: null, announcedLevel: null, timer: null };
}

/**
 * The verdict's live-region text (SPEC-0010 §3.8): a level change in a newly
 * accepted snapshot is announced at once, or at the end of the 60 s window
 * with the then-current verdict if it still differs from the last announced
 * one. The first snapshot after mount or `panel:will-show` is the silent
 * baseline. Unmount (every hide remounts the view) cancels the timer.
 */
export function useVerdictAnnouncer(): string {
  const t = useT();
  const locale = useLocale();
  const [text, setText] = useState("");
  const words = useRef({ t, locale });
  words.current = { t, locale };

  useEffect(() => {
    let state = fresh();

    const announce = (snapshot: PanelSnapshot) => {
      const { t: tr, locale: loc } = words.current;
      const level = snapshot.health.verdict;
      setText(
        tr("verdict.announce", {
          level: tr(`tray.level.${level}`),
          sentence: verdictSentence(snapshot.health, tr, loc),
        }),
      );
      state.announcedAt = Date.now();
      state.announcedLevel = level;
    };

    const onTimer = () => {
      state.timer = null;
      const current = usePanelStore.getState().snapshot;
      if (current && current.health.verdict !== state.announcedLevel) announce(current);
    };

    const onSnapshot = (snapshot: PanelSnapshot | null) => {
      if (!snapshot || snapshot.seq <= state.lastSeq) return;
      state.lastSeq = snapshot.seq;
      const level = snapshot.health.verdict;
      if (state.level === null) {
        // Baseline: never announced, the user hears the h1 anyway.
        state.level = level;
        state.announcedLevel = level;
        return;
      }
      if (level === state.level) return;
      state.level = level;
      const now = Date.now();
      if (state.announcedAt === null || now - state.announcedAt >= ANNOUNCE_INTERVAL_MS) {
        announce(snapshot);
      } else if (state.timer === null) {
        state.timer = setTimeout(onTimer, state.announcedAt + ANNOUNCE_INTERVAL_MS - now);
      }
    };

    const unsubscribe = usePanelStore.subscribe((s) => onSnapshot(s.snapshot));

    let cancelled = false;
    let unlisten: UnlistenFn | null = null;
    listen("panel:will-show", () => {
      if (state.timer !== null) clearTimeout(state.timer);
      state = fresh();
      setText("");
    }).then(
      (fn) => (cancelled ? fn() : (unlisten = fn)),
      (error: unknown) => console.error("verdict announcer: listen failed", error),
    );

    return () => {
      cancelled = true;
      unlisten?.();
      unsubscribe();
      if (state.timer !== null) clearTimeout(state.timer);
    };
  }, []);

  return text;
}
