import { OS, type Os } from "./os";

type Keys = Pick<KeyboardEvent, "metaKey" | "ctrlKey" | "altKey">;

/**
 * Whether the key of a shortcut is held: Cmd on macOS, Ctrl elsewhere
 * (SPEC-0033 §3.8). AltGr, which types characters on many keyboards, arrives
 * as Ctrl+Alt, so Alt excludes it.
 */
export function isCommand(event: Keys, os: Os = OS): boolean {
  if (os === "macos") return event.metaKey;
  return event.ctrlKey && !event.altKey && !event.metaKey;
}
