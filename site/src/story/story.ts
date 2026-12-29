import { Film } from "./film";
import { captionsFit, isPrinting, restoreEnd } from "./page";
import { Stills } from "./stills";

/**
 * Picks the version of the story that suits the visitor, and changes it if the window or the
 * system setting changes: the pinned film, or one still screen for each scene (SPEC-0037 §3.2).
 */

/** 100svh in px. `innerHeight` would change every time a phone hides its address bar. */
function screenHeight(): number {
  const probe = document.createElement("div");
  probe.style.cssText = "position:fixed;visibility:hidden;height:100svh";
  document.body.append(probe);
  const height = probe.offsetHeight;
  probe.remove();
  return height;
}

/** The film is short on paper. When it grows again, some browsers land on another part of the page. */
function keepPlaceAfterPrinting(): void {
  let top = 0;
  window.addEventListener("beforeprint", () => {
    top = window.scrollY;
  });
  window.addEventListener("afterprint", () => window.scrollTo({ top, behavior: "instant" }));
}

export function startStory(): void {
  const root = document.documentElement;
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  let running: Film | Stills | undefined;
  let size = "";

  const choose = () => {
    const pinned = !calm.matches && captionsFit(screenHeight());
    const same = running !== undefined && pinned === running instanceof Film;
    // Both keep their own place when only their size changes; a still also needs to find it again.
    if (same && pinned) return;
    const place = running?.place();
    if (!same) {
      running?.stop();
      root.classList.toggle("motion", pinned);
      running = pinned ? new Film() : new Stills();
    }
    if (!running || !place) return;
    if (place.end !== undefined) restoreEnd(place.end);
    else if (place.scene !== "hero") running.goTo(place.scene);
  };

  const onResize = () => {
    if (isPrinting()) return;
    // Phones also report a resize each time the address bar hides. Nothing moves then.
    const now = `${root.clientWidth}x${screenHeight()}`;
    if (now === size) return;
    size = now;
    choose();
  };

  onResize();
  keepPlaceAfterPrinting();
  window.addEventListener("resize", onResize);
  calm.addEventListener("change", choose);
}
