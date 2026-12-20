import { invoke } from "@tauri-apps/api/core";
import { create } from "zustand";

export type AppIconsStore = {
  /** key → `data:` URL, or `null` for "no icon" (final). */
  icons: Record<string, string | null>;
  /** Keys asked for and not answered yet. */
  inFlight: ReadonlySet<string>;
  /** One `get_app_icons` call for the keys neither recorded nor in flight. */
  requestIcons: (keys: readonly string[]) => void;
};

function isReply(value: unknown): value is Record<string, string | null> {
  return (
    typeof value === "object" &&
    value !== null &&
    Object.values(value).every((v) => v === null || typeof v === "string")
  );
}

/**
 * App icons (SPEC-0011 §3.4). Lives as long as the WebView (hidden, not
 * destroyed), so it is not reset with the home view. Only the keys in a
 * reply are recorded; missing ones are asked for again on a later snapshot.
 */
export const useAppIconsStore = create<AppIconsStore>()((set, get) => ({
  icons: {},
  inFlight: new Set(),
  requestIcons: (keys) => {
    const { icons, inFlight } = get();
    const wanted = [...new Set(keys)].filter((k) => !Object.hasOwn(icons, k) && !inFlight.has(k));
    if (wanted.length === 0) return;
    set({ inFlight: new Set([...inFlight, ...wanted]) });
    const settle = (reply: Record<string, string | null>) =>
      set((s) => {
        const next = new Set(s.inFlight);
        for (const k of wanted) next.delete(k);
        const recorded = { ...s.icons };
        for (const k of wanted) if (Object.hasOwn(reply, k)) recorded[k] = reply[k] ?? null;
        return { icons: recorded, inFlight: next };
      });
    invoke<unknown>("get_app_icons", { keys: wanted })
      .then((reply) => {
        if (!isReply(reply)) throw new Error("get_app_icons returned an invalid reply");
        settle(reply);
      })
      .catch((error: unknown) => {
        console.error("get_app_icons failed", error);
        settle({});
      });
  },
}));

/** The starting state, for tests. */
export function resetAppIconsStore() {
  useAppIconsStore.setState({ icons: {}, inFlight: new Set() });
}
