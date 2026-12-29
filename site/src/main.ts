import { createTranslator } from "@/lib/i18n";
import type { PanelSnapshot } from "@/lib/ipc";
import { isFromDemo, type ToDemo } from "./demo/messages";
import { CULPRIT, isSceneName, type SceneName } from "./demo/scenes";
import { tooltipLines } from "./demo/tooltip";
import { setDemoLevel } from "./icon";
import { startStory } from "./story/story";
import { isSystem, type System, systemOfBrowser, systemOfHash } from "./system";

/** The landing page's behaviour (SPEC-0028 §3.4, SPEC-0037). Without it the page still reads. */
const root = document.documentElement;
const t = createTranslator("en");

try {
  // The head script gives up after 4 s: past that, the plain page is already on show.
  if (root.classList.contains("js")) startStory();
  root.dataset.story = "on";
} catch (error) {
  root.classList.remove("js", "motion");
  console.error(error);
}

function byId<T extends HTMLElement>(id: string): T {
  const el = document.getElementById(id);
  if (!el) throw new Error(`#${id} missing from index.html`);
  return el as T;
}

// A link may glide to its section. The Tab key must not: the next control can be nine screens away.
window.addEventListener("keydown", (event) => {
  if (event.key === "Tab") root.style.scrollBehavior = "auto";
});
window.addEventListener("click", () => root.style.removeProperty("scroll-behavior"), { capture: true });

const panel = byId<HTMLIFrameElement>("panel");
const note = byId("demo-note");
const demoStatus = byId("demo-status");
const tooltip = byId("tooltip");
const radios = [...document.querySelectorAll<HTMLInputElement>('input[name="level"]')];

let scene: SceneName = "strained";
let verdict: string = scene;

/** `announce`: also read by a screen reader. Only for what the visitor just caused. */
function setNote(key: "note" | "tryQuit" | "quit" | "outside", announce = false) {
  const text = note.dataset[key] ?? "";
  if (note.textContent !== text) note.textContent = text;
  demoStatus.textContent = announce ? text : "";
}

function showSnapshot(snapshot: PanelSnapshot) {
  const level = snapshot.health.verdict;
  const lines = tooltipLines(snapshot, "en", t);
  const text = lines.join("\n");
  if (tooltip.textContent !== text) tooltip.textContent = text;
  setDemoLevel(level, text);
  // The Mac recovered because the visitor closed an app.
  if (verdict !== "ok" && level === "ok" && scene !== "ok") {
    setNote("quit", true);
    // The switcher agrees with the panel, and the level can be chosen again.
    for (const radio of radios) radio.checked = radio.value === "ok";
  }
  verdict = level;
}

function chooseScene(next: SceneName) {
  scene = next;
  verdict = next;
  setNote(CULPRIT[next] === null ? "note" : "tryQuit");
  const message: ToDemo = { source: "breathbar-page", type: "scene", scene: next };
  panel.contentWindow?.postMessage(message, window.location.origin);
}

window.addEventListener("message", (event) => {
  if (event.origin !== window.location.origin || event.source !== panel.contentWindow) return;
  const { data } = event;
  if (!isFromDemo(data)) return;
  if (data.type === "height") {
    // Arrow (8) above the card, shadow margin (16) below it: tokens.css.
    if (Number.isFinite(data.height)) panel.style.height = `${data.height + 24}px`;
  } else if (data.type === "outside") {
    setNote("outside", true);
  } else if (data.scene === scene) {
    showSnapshot(data.snapshot);
  } else {
    // The frame was still loading when the visitor picked another level.
    chooseScene(scene);
  }
});

for (const radio of radios) {
  radio.addEventListener("change", () => {
    if (radio.checked && isSceneName(radio.value)) chooseScene(radio.value);
  });
}

// Browsers restore the chosen radio on reload; follow it.
const restored = radios.find((r) => r.checked)?.value;
if (isSceneName(restored)) scene = restored;
panel.src = panel.dataset.src ?? "";

const copy = byId<HTMLButtonElement>("copy");
const command = byId("command");
const copyStatus = byId("copy-status");
const copyLabel = copy.textContent ?? "";
let copyTimer = 0;

function selectCommand() {
  window.getSelection()?.selectAllChildren(command);
}

copy.addEventListener("click", () => {
  const done = (text: string) => {
    copy.textContent = text;
    copyStatus.textContent = text;
    clearTimeout(copyTimer);
    copyTimer = window.setTimeout(() => {
      copy.textContent = copyLabel;
      copyStatus.textContent = "";
    }, 2500);
  };
  const failed = () => {
    selectCommand();
    done(copy.dataset.failed ?? "");
  };
  if (!navigator.clipboard) return failed();
  navigator.clipboard.writeText(command.textContent ?? "").then(() => done(copy.dataset.copied ?? ""), failed);
});
command.addEventListener("focus", selectCommand);

// "Install" shows one system at a time (SPEC-0036 §3.2); sections.css hides the others.
const systems = [...document.querySelectorAll<HTMLInputElement>('input[name="system"]')];

function showSystem(system: System) {
  root.dataset.system = system;
  for (const radio of systems) radio.checked = radio.value === system;
}

for (const radio of systems) {
  radio.addEventListener("change", () => {
    if (radio.checked && isSystem(radio.value)) showSystem(radio.value);
  });
}

/** A link inside the page names a block that is still hidden: the browser cannot scroll to it. */
function followHash() {
  const system = systemOfHash(window.location.hash);
  if (system === null) return;
  showSystem(system);
  byId(`install-${system}`).scrollIntoView();
}

showSystem(systemOfBrowser(navigator.userAgent));
followHash();
window.addEventListener("hashchange", followHash);
