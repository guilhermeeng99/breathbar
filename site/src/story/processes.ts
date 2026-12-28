import { formatMemory } from "../../../src/lib/format";
import { escapeHtml } from "../escape";

/**
 * The made-up process list of the story (SPEC-0037 §3.1): the same Mac as the demo's scene
 * "Under strain" (demo/scenes.ts), seen the way Activity Monitor shows one.
 */

/** Every process of Google Chrome, in MB: 38 that add up to the demo's 6.1 GB. */
export const CHROME_MB: readonly number[] = [
  812.4, 640.9, 511.0, 371.6, 318.7, 264.5, 241.8, 226.3, 209.7, 196.2, 184.9, 173.4, 165.8, 158.1, 149.6, 142.7, 136.2,
  129.5, 124.0, 114.0, 102.9, 96.3, 85.8, 80.5, 72.2, 66.7, 61.4, 54.9, 52.2, 45.5, 43.7, 38.5, 35.9, 33.1, 29.1, 28.5,
  23.9, 24.0,
];

export interface Process {
  name: string;
  cpu: number;
  mb: number;
  pid: number;
  /** The app it belongs to, as in demo/app-icons.ts. */
  app: string | null;
}

/** name, % CPU, memory (MB), PID, app. Most memory first, like the real list. */
const ROWS: readonly (readonly [string, number, number, number, string | null])[] = [
  ["WindowServer", 11.4, 1146.9, 402, null],
  ["Google Chrome Helper (Renderer)", 6.2, 812.4, 7713, "chrome"],
  ["Slack Helper (Renderer)", 1.9, 702.6, 8110, "slack"],
  ["Google Chrome Helper (Renderer)", 0.8, 640.9, 7729, "chrome"],
  ["kernel_task", 4.1, 598.3, 0, null],
  ["Figma Helper (Renderer)", 2.2, 544.0, 8840, "figma"],
  ["Google Chrome Helper (GPU)", 3.3, 511.0, 7698, "chrome"],
  ["Slack Helper (GPU)", 0.6, 402.8, 8102, "slack"],
  ["mds_stores", 2.7, 388.2, 611, null],
  ["Google Chrome Helper (Renderer)", 0.1, 371.6, 7802, "chrome"],
  ["com.apple.WebKit.WebContent", 0.4, 342.7, 9120, null],
  ["Figma Helper (GPU)", 1.1, 331.9, 8835, "figma"],
  ["Google Chrome", 1.7, 318.7, 7690, "chrome"],
  ["Spotify Helper (Renderer)", 0.5, 287.3, 8421, "spotify"],
  ["Google Chrome Helper (Renderer)", 0.2, 264.5, 7815, "chrome"],
  ["Mail", 0.2, 251.0, 655, "mail"],
  ["Google Chrome Helper (Renderer)", 0.3, 241.8, 7821, "chrome"],
  ["Google Chrome Helper (Renderer)", 0.0, 226.3, 7833, "chrome"],
  ["Slack", 0.3, 218.9, 8090, "slack"],
  ["Google Chrome Helper", 0.9, 209.7, 7701, "chrome"],
  ["Google Chrome Helper (Renderer)", 0.0, 196.2, 7840, "chrome"],
  ["Figma", 0.4, 190.4, 8820, "figma"],
  ["Google Chrome Helper (Renderer)", 0.1, 184.9, 7846, "chrome"],
  ["com.apple.WebKit.WebContent", 0.1, 178.5, 9133, null],
  ["Google Chrome Helper (Renderer)", 0.0, 173.4, 7852, "chrome"],
  ["Google Chrome Helper (Renderer)", 0.4, 165.8, 7859, "chrome"],
  ["Spotify", 0.6, 161.7, 8410, "spotify"],
  ["Google Chrome Helper (Renderer)", 0.0, 158.1, 7864, "chrome"],
  ["Slack Helper", 0.1, 151.2, 8097, "slack"],
  ["Google Chrome Helper (Renderer)", 0.0, 149.6, 7870, "chrome"],
  ["Google Chrome Helper (Renderer)", 0.1, 142.7, 7877, "chrome"],
  ["mediaanalysisd", 0.0, 138.4, 733, null],
  ["Google Chrome Helper (Renderer)", 0.0, 136.2, 7883, "chrome"],
  ["Finder", 0.2, 131.0, 512, null],
];

export const PROCESSES: readonly Process[] = ROWS.map(([name, cpu, mb, pid, app]) => ({ name, cpu, mb, pid, app }));

export const CULPRIT_APP = "chrome";

/** As Activity Monitor writes it: "812.4 MB", "1.12 GB". */
const inList = (mb: number) => (mb < 1024 ? `${mb.toFixed(1)} MB` : `${(mb / 1024).toFixed(2)} GB`);

const SUMS = CHROME_MB.reduce<number[]>((sums, mb) => [...sums, (sums.at(-1) ?? 0) + mb], []);

/** Google Chrome's memory, as the app writes it, after a share (0 to 1) of its processes is counted. */
export function countedAt(share: number): string {
  const count = Math.max(1, Math.round(share * SUMS.length));
  return formatMemory((SUMS[count - 1] ?? 0) * 1024 ** 2, "en");
}

/** The rows as HTML, put into the page when it is built, so they are there without JavaScript. */
export function processRowsHtml(): string {
  return PROCESSES.map(({ name, cpu, mb, pid, app }) => {
    const cells = [name, cpu.toFixed(1), inList(mb), String(pid)].map((text) => `<span>${escapeHtml(text)}</span>`);
    return `<div class="row"${app ? ` data-app="${app}"` : ""}>${cells.join("")}</div>`;
  }).join("");
}
