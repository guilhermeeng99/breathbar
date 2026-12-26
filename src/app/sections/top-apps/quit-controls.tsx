import {
  type KeyboardEvent,
  type MouseEvent,
  type ReactNode,
  type RefObject,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
} from "react";
import { Button } from "@/components/ui/button";
import type { Translate } from "@/lib/i18n";
import { useT } from "@/lib/i18n-context";
import type { AppRowDto, ProcessRowDto } from "@/lib/ipc";
import { OS } from "@/lib/os";
import { type Display, display, statusKey } from "@/lib/quit-flow";
import { moreText, VISIBLE_ROWS } from "@/lib/top-apps";
import { usePanelStore } from "@/stores/panel-store";
import { entryOf, type Origin, useQuitStore } from "@/stores/quit-store";

/** Lines listed in a confirmation before "e mais N processos" (§3.1 item 3). */
export const LISTED = 5;

/**
 * Not the second or third click of a multiple click: a status line moves the
 * buttons, so it could confirm a list nobody has read (§3.1 item 3). Keyboard
 * and VoiceOver clicks have `detail` 0.
 */
const single = (event: MouseEvent) => event.detail <= 1;

const CONFIRMING: ReadonlySet<Display> = new Set(["confirm", "confirmForce", "sending"]);

/** The row's local entry and what it displays (SPEC-0014 §3.8). */
export function useQuit(row: AppRowDto, missing: boolean) {
  const entry = useQuitStore((s) => entryOf(s.entries, row.key));
  const dispatch = useQuitStore((s) => s.dispatch);
  // `undefined` on macOS: Rust does not say it there (SPEC-0032 §3.9).
  const running = usePanelStore((s) => {
    const apps = s.snapshot?.apps;
    if (OS === "macos" || apps?.status !== "ready") return undefined;
    return apps.quitRunning?.includes(row.key) === true;
  });
  return { entry, dispatch, shown: display(entry, row.quit, missing, running) };
}

/**
 * Whether this card shows the row's flow (SPEC-0025: an app can be in both
 * cards). The card that opened it; with no local entry (a phase that only
 * comes from Rust, e.g. after a hide), the Memory card when the app is in its
 * top rows, else the Processor card, so the offer is never lost.
 */
function useOwns(key: string, origin: Origin): boolean {
  const entryOrigin = useQuitStore((s) => s.entries[key]?.origin);
  const inMemory = usePanelStore((s) => {
    const apps = s.snapshot?.apps;
    return apps?.status === "ready" && apps.memoryOrder.slice(0, VISIBLE_ROWS).includes(key);
  });
  if (entryOrigin !== undefined) return entryOrigin === origin;
  return origin === (inMemory ? "memory" : "cpu");
}

/** The pointer shortcut (§3.1 item 2): hidden from the keyboard and VoiceOver. */
export function QuitHoverButton({ row, origin, onOpen }: { row: AppRowDto; origin: Origin; onOpen: () => void }) {
  const t = useT();
  const { shown, dispatch } = useQuit(row, false);
  if (!row.canQuit || shown !== "idle") return null;
  const open = () => {
    onOpen();
    dispatch(row.key, { type: "open" }, origin);
  };
  return (
    <button type="button" className="quit-hover text-secondary" tabIndex={-1} aria-hidden="true" onClick={open}>
      {t("quit.hover")}
    </button>
  );
}

/** The `role="status"` line: phase changes and command errors (§3.1 items 4, 7). */
export function QuitStatus({ row, missing, origin }: { row: AppRowDto; missing: boolean; origin: Origin }) {
  const t = useT();
  const { entry, shown, dispatch } = useQuit(row, missing);
  const mine = useOwns(row.key, origin);
  useEffect(() => {
    if (row.quit !== null && entry.sent) dispatch(row.key, { type: "seen", phase: row.quit });
  }, [row.quit, entry.sent, row.key, dispatch]);
  const key = mine ? statusKey(shown, entry.notice, row.quitAsksApp) : null;
  return (
    <p role="status" className="quit-status text-secondary" data-failed={shown === "failed" || undefined}>
      {key === null ? "" : t(key, { app: row.name })}
    </p>
  );
}

function processLines(list: ProcessRowDto[], count: number, t: Translate): ReactNode {
  const shown = list.slice(0, LISTED);
  const more = count - shown.length;
  return (
    <ul className="quit-processes">
      {shown.map((p) => (
        <li key={p.pid} data-user-data>
          {t("quit.processLine", { name: p.name, pid: p.pid })}
        </li>
      ))}
      {more > 0 && <li>{moreText(more, t)}</li>}
    </ul>
  );
}

/** The confirmation's body: app copy, process copy, or both (§3.1 item 3). */
function ConfirmBody({ row, force, t }: { row: AppRowDto; force: boolean; t: Translate }) {
  if (force) return <p className="m-0">{t("quit.force.body")}</p>;
  const processes = (count: number, list: ProcessRowDto[]) => (
    <>
      <p className="m-0">
        {count === 1 ? t("quit.confirm.processes.one") : t("quit.confirm.processes.other", { count })}
      </p>
      {processLines(list, count, t)}
    </>
  );
  // No window to ask: every process gets the signal, so every one is named.
  if (!row.quitAsksApp) {
    return (
      <>
        {processes(row.processCount, row.processes)}
        {row.quitNote !== undefined && <p className="m-0">{t(`quit.note.${row.quitNote}`)}</p>}
      </>
    );
  }
  return (
    <>
      <p className="m-0">{t("quit.confirm.app")}</p>
      {row.quitExtraCount > 0 && processes(row.quitExtraCount, row.quitExtra)}
    </>
  );
}

/**
 * The snapshot that an open confirmation was last painted with (SPEC-0032 §3.9). A new
 * snapshot is in the page before the person can see it, so this waits for the end of the
 * next frame. macOS sends none: it does not even look.
 */
function usePaintedSeq(open: boolean): RefObject<number | undefined> {
  const seq = usePanelStore((s) => (OS === "macos" || !open ? undefined : s.snapshot?.seq));
  const painted = useRef<number | undefined>(undefined);
  useEffect(() => {
    if (seq === undefined) {
      painted.current = undefined;
      return;
    }
    let after: ReturnType<typeof setTimeout> | undefined;
    // A frame callback runs right before the paint, and a timer set there after it.
    const frame = requestAnimationFrame(() => {
      after = setTimeout(() => {
        painted.current = seq;
      });
    });
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(after);
    };
  }, [seq]);
  return painted;
}

type ActionsProps = {
  row: AppRowDto;
  missing: boolean;
  origin: Origin;
  /** Wrapper class of the trigger ("Sair do {app}"). */
  triggerClass?: string;
};

/**
 * The action bar, the confirmations and the force offer (§3.1 items 2–6).
 * Shown where the flow started (`origin`); focus goes to Cancelar on open and
 * back to the trigger (or the row's button) when a confirmation closes.
 */
export function QuitActions({ row, missing, origin, triggerClass }: ActionsProps) {
  const t = useT();
  const uid = useId();
  const { entry, shown, dispatch } = useQuit(row, missing);
  const send = useQuitStore((s) => s.send);
  const rootRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const prev = useRef<Display>(shown);
  const mine = useOwns(row.key, origin);
  const confirming = mine && CONFIRMING.has(shown);
  const paintedSeq = usePaintedSeq(confirming);
  const note = useRef(row.quitNote);

  // Nobody confirms words that just changed (SPEC-0032 §3.9). Before the paint, so the new
  // words are never on screen with the old question. Never on macOS: it has no note.
  useLayoutEffect(() => {
    const changed = note.current !== row.quitNote;
    note.current = row.quitNote;
    if (changed && mine && shown === "confirm") dispatch(row.key, { type: "cancel" });
  }, [row.quitNote, row.key, mine, shown, dispatch]);

  useLayoutEffect(() => {
    const was = prev.current;
    prev.current = shown;
    if (!mine || was === shown) return;
    if ((shown === "confirm" || shown === "confirmForce") && was !== "sending") {
      cancelRef.current?.focus();
      return;
    }
    if (!CONFIRMING.has(was) || CONFIRMING.has(shown)) return;
    const active = document.activeElement;
    const lost = active === null || active === document.body || rootRef.current?.contains(active);
    if (!lost) return;
    const fallback = rootRef.current?.closest("li")?.querySelector<HTMLElement>("[data-nav-item]");
    (triggerRef.current ?? fallback)?.focus();
  });

  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (event.key !== "Escape") return;
    // The panel stays open (SPEC-0009 §3.7): this Esc only cancels.
    event.preventDefault();
    event.stopPropagation();
    dispatch(row.key, { type: "escape" });
  };

  let body: ReactNode = null;
  if (confirming) {
    const force = entry.force;
    // Ending at once looks and reads like the second question (SPEC-0032 §3.9).
    const hard = force || row.quitNote === "endsNow";
    // Not `disabled`: WebKit takes the focus from a disabled button, and the
    // panel then moves it to the scroll area. The store ignores both clicks.
    const busy = shown === "sending" || undefined;
    body = (
      <div
        role="group"
        className="quit-confirm"
        aria-labelledby={`${uid}-t`}
        aria-describedby={`${uid}-b`}
        onKeyDown={onKeyDown}
      >
        <p id={`${uid}-t`} className="quit-title m-0 font-semibold" data-user-data>
          {t(hard ? "quit.force.title" : "quit.confirm.title", { app: row.name })}
        </p>
        <div id={`${uid}-b`} className="quit-body text-secondary">
          <ConfirmBody row={row} force={force} t={t} />
        </div>
        <div className="quit-buttons">
          <Button ref={cancelRef} aria-disabled={busy} onClick={() => dispatch(row.key, { type: "cancel" })}>
            {t("quit.confirm.cancel")}
          </Button>
          <Button
            variant={hard ? "danger" : "secondary"}
            aria-disabled={busy}
            onClick={(event) => single(event) && send(row.key, row.quit, paintedSeq.current)}
          >
            {t(hard ? "quit.force.ok" : "quit.confirm.ok")}
          </Button>
        </div>
      </div>
    );
  } else if (shown === "idle" && row.canQuit && !missing) {
    body = (
      <Button
        ref={triggerRef}
        className={triggerClass}
        onClick={(event) => single(event) && dispatch(row.key, { type: "open" }, origin)}
      >
        {t("quit.action", { app: row.name })}
      </Button>
    );
  } else if (mine && (shown === "stillRunning" || shown === "failed")) {
    body = (
      <div className="quit-buttons">
        <Button onClick={() => dispatch(row.key, { type: "openForce", phase: row.quit }, origin)}>
          {t("quit.force.open")}
        </Button>
        {shown === "stillRunning" && (
          <Button onClick={() => dispatch(row.key, { type: "dismiss" }, origin)}>{t("quit.force.keepOpen")}</Button>
        )}
      </div>
    );
  }
  return (
    <div ref={rootRef} className="quit-actions">
      {body}
    </div>
  );
}
