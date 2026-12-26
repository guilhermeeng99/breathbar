/** Which system the part "Install" shows first (SPEC-0036 §3.2). Read here, sent nowhere. */
export const SYSTEMS = ["mac", "windows", "linux"] as const;
export type System = (typeof SYSTEMS)[number];

export function isSystem(value: unknown): value is System {
  return (SYSTEMS as readonly unknown[]).includes(value);
}

/** The system a link points at: `#install-windows`. */
export function systemOfHash(hash: string): System | null {
  const name = /^#install-(\w+)$/.exec(hash)?.[1];
  return isSystem(name) ? name : null;
}

/** From the browser's own description. A phone, a Chromebook and the unknown get the Mac. */
export function systemOfBrowser(userAgent: string): System {
  if (/Android|CrOS|iPhone|iPad|Mobile/i.test(userAgent)) return "mac";
  if (/Windows NT/i.test(userAgent)) return "windows";
  return /Linux|X11/i.test(userAgent) ? "linux" : "mac";
}
