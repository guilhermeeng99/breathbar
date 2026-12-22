import { createTranslator, type Locale } from "@/lib/i18n";
import type { PanelSnapshot } from "@/lib/ipc";
import { isFromDemo, type ToDemo } from "./demo/messages";
import { CULPRIT, isSceneName, type SceneName } from "./demo/scenes";
import { tooltipLines } from "./demo/tooltip";

/** The landing page's behaviour (SPEC-0028 §3.4). Without it the page still reads. */
const root = document.documentElement;
const locale: Locale = root.lang === "pt-BR" ? "pt-BR" : "en";
const t = createTranslator(locale);

function byId<T extends HTMLElement>(id: string): T {
  const el = document.getElementById(id);
  if (!el) throw new Error(`#${id} missing from page.html`);
  return el as T;
}

const panel = byId<HTMLIFrameElement>("panel");
const note = byId("demo-note");
const demoStatus = byId("demo-status");
const tooltip = byId("tooltip");
const tray = document.querySelector<HTMLElement>(".tray");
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
  root.dataset.level = level;
  const lines = tooltipLines(snapshot, locale, t);
  const text = lines.join("\n");
  if (tooltip.textContent !== text) tooltip.textContent = text;
  if (tray) {
    tray.title = text;
    tray.setAttribute("aria-label", t("tray.a11y.ok", { verdict: t(`tray.level.${level}`) }));
  }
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
