import { type Geometry, INNER, type Pose } from "./geometry";
import { countedAt } from "./processes";
import { type Slice, sliceAt } from "./slices";
import { gatheredAt, lerp, ramp, saidAt, spokenAt } from "./timeline";
import { type Cells, SPEAKER } from "./wall";

/**
 * The two words of the sentence that come out of the list: the name of the app and its total.
 * They are the words of the heading itself, moved, so nothing is on the page twice. First they
 * ride on their row into the ring, while its memory is added up; then they fly to their place.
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

const slice: Slice = { open: 0, lit: 0, top: 0, bottom: 0, from: 0, to: 0 };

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
    const gathered = gatheredAt(s);
    const away = gathered > 0 && flown < 1;
    if (!away) {
      if (this.away) this.land();
      return;
    }
    this.away = true;
    const { open, top, bottom } = sliceAt(g, pose, s, SPEAKER, slice);
    const row = (top + bottom) / 2;
    const { small, name, size, cells } = this;
    // The total starts in its column and joins the name, so the two fly to the sentence together.
    const left = pose.x - Math.max(INNER * pose.unit * RIDE, ((name.width + size.width) * small + GAP) / 2);
    const nameLeft = lerp(left, cells.nameLeft, open);
    const sizeLeft = lerp(left + name.width * small + GAP, cells.memoryRight - size.width * small, open ** 2);
    const total = countedAt(ramp(gathered, 0.05, 0.95));
    if (size.el.textContent !== total) size.el.textContent = total;
    // The one with the longer way leaves first, so they never cross.
    const first = ramp(flown, 0, 0.84);
    const second = ramp(flown, 0.08, 1);
    place(name, nameLeft, row, small, g.stacked ? second : first);
    place(size, sizeLeft, row, small, g.stacked ? first : second);
    // On the marked row they are written like the rest of it.
    this.heading.classList.toggle("is-riding", flown < 0.12);
  }

  private land(): void {
    this.away = false;
    this.name.el.style.transform = this.size.el.style.transform = "";
    this.size.el.textContent = this.total;
    this.heading.classList.remove("is-riding");
  }

  stop(): void {
    this.land();
    this.caption.style.removeProperty("--said");
  }
}

/** `k`: 0 at (left, middle) in the size of the list, 1 at its place in the heading. */
function place(word: Word, left: number, middle: number, small: number, k: number): void {
  const scale = small * (1 / small) ** k;
  // To the height of its line first, then along it: the total does not cross the name.
  const x = (left - word.left) * (1 - k ** 1.7);
  const y = (middle - word.middle) * (1 - k) ** 3;
  word.el.style.transform = `translate(${x.toFixed(2)}px, ${y.toFixed(2)}px) scale(${scale.toFixed(4)})`;
}
