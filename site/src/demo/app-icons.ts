/**
 * Neutral app tiles for the demo (SPEC-0028 §3.3): a colour and an initial,
 * never another company's logo.
 */
export const TILES: Readonly<Record<string, readonly [colour: string, letter: string]>> = {
  chrome: ["#3b78c9", "G"],
  slack: ["#7a4b86", "S"],
  figma: ["#c7593a", "F"],
  spotify: ["#2f8a55", "S"],
  mail: ["#3a93b8", "M"],
};

export function appIcon(key: string): string | null {
  const tile = TILES[key];
  if (!tile) return null;
  const [colour, letter] = tile;
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect width="40" height="40" rx="9" fill="${colour}"/><text x="20" y="28" text-anchor="middle" font-family="-apple-system,system-ui,sans-serif" font-size="22" font-weight="600" fill="#fff">${letter}</text></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}
