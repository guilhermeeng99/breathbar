import { type Geometry, INNER, OUTER, type Pose } from "./geometry";
import { countedAt } from "./processes";
import { type Slice, sliceAt } from "./slices";
import { captionOpacity, clamp01, gatheredAt, lerp, ramp, saidAt, spokenAt } from "./timeline";
import { type Cells, SPEAKER } from "./wall";

/**
 * The two words of the sentence that come out of the list: the name of the app and its total.
 * They are the words of the heading itself, moved, so nothing is on the page twice. They leave
 * from their row, or ride on it into the ring first, and the memory of all rows is added up in them.
 */
interface Word {
  el: HTMLElement;
  /** Its place in the heading, in px from the top left of the stage. */
  left: number;
  middle: number;
  width: number;
}

/** How far from the middle of the ring the two words ride, as a share of its inside. */
const RIDE = 0.8;
/** The room between them, in px. */
const GAP = 14;

const slice: Slice = { open: 0, wide: 0, lit: 0, top: 0, bottom: 0, from: 0, to: 0 };

function placeOf(el: HTMLElement, stage: HTMLElement): { left: number; middle: number } {
  let left = 0;
  let top = 0;
  // Offsets ignore transforms, so the words can be measured in flight.
  for (let e: HTMLElement | null = el; e && e !== stage; e = e.offsetParent as HTMLElement | null) {
    left += e.offsetLeft;
    top += e.offsetTop;
  }
  return { left, middle: top + el.offsetHeight / 2 };
}

/**
 * Where the marked colour is under the two words: from `x` on, and down to `y`. In a low window the
 * row they ride on is still below the ring, so the ground reaches at least to the end of that row.
 */
export function groundOf(g: Geometry, pose: Pose, rowBottom: number): { x: number; y: number } {
  if (!g.stacked) return { x: g.wall.left, y: Number.POSITIVE_INFINITY };
  return { x: 0, y: Math.max(pose.y + OUTER * pose.unit, rowBottom) };
}

export class Words {
  private readonly name: Word;
  private readonly size: Word;
  private readonly total: string;
  private readonly caption: HTMLElement;
  private cells: Cells = { nameLeft: 0, memoryRight: 0, font: 0 };
  /** Size of the text in the list, as a share of that in the heading. */
  private small = 1;
  private away = false;

  constructor(private readonly heading: HTMLElement) {
    const word = (name: string): Word => {
      const el = heading.querySelector<HTMLElement>(`[data-word="${name}"]`);
      if (!el) throw new Error(`story: the sentence has no word "${name}"`);
      return { el, left: 0, middle: 0, width: 0 };
    };
    this.name = word("name");
    this.size = word("size");
    this.total = this.size.el.textContent ?? "";
    this.caption = heading.parentElement ?? heading;
  }

  measure(stage: HTMLElement, cells: Cells): void {
    this.size.el.textContent = this.total;
    this.cells = cells;
    this.small = cells.font / Number.parseFloat(getComputedStyle(this.heading).fontSize);
    for (const word of [this.name, this.size]) {
      Object.assign(word, placeOf(word.el, stage), { width: word.el.offsetWidth });
    }
  }

  render(g: Geometry, pose: Pose, s: number): void {
    const flown = spokenAt(s, g.stacked);
    this.caption.style.setProperty("--said", saidAt(s, g.stacked).toFixed(3));
    const away = captionOpacity("sentence", s) > 0 && flown < 1;
    if (!away) {
      if (this.away) this.land();
      return;
    }
    this.away = true;
    const { open, top, bottom } = sliceAt(g, pose, s, SPEAKER, slice);
    const row = (top + bottom) / 2;
    const { small, name, size, cells } = this;
    const total = countedAt(ramp(gatheredAt(s), 0.05, 0.95));
    if (size.el.textContent !== total) size.el.textContent = total;
    // On its way into the ring the row gets shorter, and the total joins the name.
    const left = pose.x - Math.max(INNER * pose.unit * RIDE, ((name.width + size.width) * small + GAP) / 2);
    const nameLeft = lerp(left, cells.nameLeft, open);
    const sizeLeft = lerp(left + name.width * small + GAP, cells.memoryRight - size.width * small, open ** 2);
    // On the marked ground of the row, or of the ring, they are written like the rest of it.
    const ground = groundOf(g, pose, bottom);
    // The name stands to the left of the total and ends above it: it moves out of its way first, and
    // then waits for it to pass below. So the two never cross.
    place(name, nameLeft, row, small, (g.stacked ? down : aside)(flown, 0), ground);
    place(size, sizeLeft, row, small, (g.stacked ? down : aside)(flown, 1), ground);
  }

  private land(): void {
    this.away = false;
    this.name.el.style.transform = this.size.el.style.transform = "";
    this.size.el.textContent = this.total;
    this.name.el.classList.remove("is-riding");
    this.size.el.classList.remove("is-riding");
  }

  stop(): void {
    this.land();
    this.caption.style.removeProperty("--said");
  }
}

/** How far a word is on its way (0 to 1) in each direction, and in growing to the size of the heading. */
interface Flight {
  x: number;
  y: number;
  grown: number;
}

/** Beside the list: out along its own row, which is clear, and only then down and larger. `order`: 0 or 1. */
function aside(k: number, order: 0 | 1): Flight {
  const [out, over, from, to] = order === 0 ? [0, 0.5, 0.42, 1] : [0.1, 0.72, 0.42, 0.9];
  return { x: 1 - (1 - clamp01((k - out) / (over - out))) ** 2.2, y: ramp(k, from, to), grown: ramp(k, from + 0.06, to) };
}

/** Below the ring: straight down through it, small, and larger once it is out. */
function down(k: number, order: 0 | 1): Flight {
  const own = clamp01((k - (1 - order) * 0.16) / 0.84);
  return { x: ramp(own, 0, 1), y: 1 - (1 - own) ** 1.8, grown: ramp(own, 0.3, 1) };
}

/** `flight`: 0 at (left, middle) in the size of the list, 1 at its place in the heading. */
function place(word: Word, left: number, middle: number, small: number, flight: Flight, ground: { x: number; y: number }): void {
  const scale = small * (1 / small) ** flight.grown;
  const x = (left - word.left) * (1 - flight.x);
  const y = (middle - word.middle) * (1 - flight.y);
  word.el.style.transform = `translate(${x.toFixed(2)}px, ${y.toFixed(2)}px) scale(${scale.toFixed(4)})`;
  const inside = word.left + x + (word.width * scale) / 2 > ground.x && word.middle + y < ground.y;
  word.el.classList.toggle("is-riding", inside);
}
