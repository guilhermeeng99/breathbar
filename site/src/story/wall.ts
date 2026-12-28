import type { Geometry, Pose } from "./geometry";
import { PROCESSES } from "./processes";
import { isCulprit, isList, type Slice, sliceAt } from "./slices";
import { gatheredAt, lerp, litAt, openedAt, ramp } from "./timeline";

/** The rows of the process list: real text that rides on the slices the canvas draws. */

/** The row whose name and memory become words of the sentence. */
export const SPEAKER = PROCESSES.findIndex((_, row) => isCulprit(row));

/** Where the two words stand in a row, in px from the left of the stage, and how large they are. */
export interface Cells {
  nameLeft: number;
  memoryRight: number;
  font: number;
}

const slice: Slice = { open: 0, lit: 0, top: 0, bottom: 0, from: 0, to: 0 };
/** How often one process reports a new CPU number while the list is on screen, in seconds. */
const TICK = 0.09;

export class List {
  private readonly el: HTMLElement;
  private readonly head: HTMLElement;
  private readonly rows: HTMLElement[];
  private hidden = false;
  private tick = 0;

  constructor(root: HTMLElement) {
    this.el = root;
    const [head, ...rows] = [...root.children] as HTMLElement[];
    if (!head || rows.length !== PROCESSES.length) throw new Error("story: the process list is incomplete");
    this.head = head;
    this.rows = rows;
    root.style.visibility = "";
  }

  layout({ wall }: Geometry): void {
    const { style } = this.el;
    style.left = `${wall.textLeft}px`;
    style.width = `${wall.textRight - wall.textLeft}px`;
    style.setProperty("--pitch", `${wall.pitch}px`);
    this.head.style.transform = `translateY(${wall.top - wall.pitch}px)`;
    this.rows.forEach((row, i) => {
      row.style.display = i < wall.count ? "" : "none";
    });
  }

  cells({ wall }: Geometry): Cells {
    const [name, , memory] = [...(this.rows[SPEAKER]?.children ?? [])] as HTMLElement[];
    if (!name || !memory) throw new Error("story: a row has no name or no memory");
    return {
      nameLeft: wall.textLeft + name.offsetLeft + Number.parseFloat(getComputedStyle(name).paddingLeft),
      memoryRight: wall.textLeft + memory.offsetLeft + memory.offsetWidth,
      font: Number.parseFloat(getComputedStyle(name).fontSize),
    };
  }

  render(g: Geometry, pose: Pose, s: number): void {
    const hidden = !isList(s);
    if (hidden !== this.hidden) {
      this.hidden = hidden;
      this.el.style.visibility = hidden ? "hidden" : "";
    }
    if (hidden) return;
    const { wall } = g;
    const gathered = gatheredAt(s);
    const closing = gathered > 0;
    const marking = litAt(s);
    this.head.style.opacity = (ramp(openedAt(s), 0.6, 0.85) * (1 - ramp(marking, 0.3, 1))).toFixed(3);
    for (let i = 0; i < wall.count; i++) {
      const row = this.rows[i];
      if (!row) continue;
      const { open, lit, from, to } = sliceAt(g, pose, s, i, slice);
      const inRing = pose.y + ((from + to) / 2) * pose.unit;
      const y = lerp(inRing, wall.top + (i + 0.5) * wall.pitch, open) - wall.pitch / 2;
      // As a marked row draws in from the sides, its text goes first; the others step back before that.
      const shown = isCulprit(i) && closing ? ramp(open, 0.84, 0.99) : ramp(open, 0.72, 1) * (1 - 0.6 * marking * Number(!isCulprit(i)));
      row.style.transform = `translateY(${y.toFixed(2)}px)`;
      row.style.opacity = shown.toFixed(3);
      row.classList.toggle("is-lit", lit > 0.5);
    }
    this.rows[SPEAKER]?.classList.toggle("is-spoken", closing);
  }

  /** The numbers never stand still in a real list. Only while somebody is looking. */
  flicker(time: number, s: number): void {
    if (this.hidden || time < this.tick || openedAt(s) < 1 || litAt(s) > 0) return;
    this.tick = time + TICK;
    const row = Math.floor(Math.random() * this.rows.length);
    const cpu = this.rows[row]?.children[1];
    const usual = PROCESSES[row]?.cpu ?? 0;
    if (cpu) cpu.textContent = (usual * (0.6 + Math.random() * 0.8) + Math.random() * 0.3).toFixed(1);
  }
}
