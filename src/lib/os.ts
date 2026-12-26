/** The system this build is for (SPEC-0030 §3.5). */
export type Os = "macos" | "windows" | "linux";

/** Anything unknown is macOS: the website, the tests and the browser preview set no platform. */
export function osFrom(platform: unknown): Os {
  return platform === "windows" || platform === "linux" ? platform : "macos";
}

/** Set by the Tauri CLI when it builds or serves the frontend. */
export const OS: Os = osFrom(import.meta.env.TAURI_ENV_PLATFORM);

/** `<html data-os="…">` for CSS, only outside macOS: there the page stays as it is. */
export function markOs(os: Os = OS, root: HTMLElement = document.documentElement): void {
  if (os !== "macos") root.dataset.os = os;
}
