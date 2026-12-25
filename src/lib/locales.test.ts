import { describe, expect, it } from "vitest";
import en from "../../locales/en.json";
import ptBR from "../../locales/pt-BR.json";
import { createTranslator } from "./i18n";
import { compareLocales, flatten } from "./locale-parity";

describe("locale files (NFR-6)", () => {
  it("pt-BR and en have the same keys, non-empty strings and placeholders", () => {
    // A failure lists every problem, e.g. 'missing key "panel.quit" in pt-BR'.
    expect(compareLocales({ "pt-BR": ptBR, en })).toEqual([]);
  });
});

const SYSTEMS = ["windows", "linux"] as const;
const LOCALES = { "pt-BR": ptBR, en } as const;

/** Texts of things that exist only on a Mac, so no other system can show them (SPEC-0030 §3.5). */
const NEVER_SHOWN = {
  both: [
    "tray.reason.hot",
    "tray.short.hot",
    "verdict.sentence.hot",
    "verdict.sentence.hotCritical",
    "reason.thermal.hot",
    "reason.thermal.hotCritical",
    "reason.thermal.warm",
    "cause.spotlight",
    "cause.photos",
    "cause.icloud",
    "cause.timeMachine",
    "cause.macosUpdate",
    "access.whyFda",
    "access.optional",
    "access.step1",
    "access.step2",
    "access.step3",
    "access.openSettings",
    "access.awaiting",
    "access.relaunch",
    "access.reason.fullDiskAccess",
    "access.reason.downloadsDenied",
    "storage.openFailed",
    "storage.category.xcode.name",
    "storage.category.mailMessages.name",
    "storage.category.localSnapshots.name",
    "update.auto.label",
    "update.auto.hint",
    "update.unavailable.translocated",
  ],
  windows: ["access.whySystem", "access.reason.system"],
  linux: ["loginItem.needsApproval", "loginItem.openSettings", "storage.category.deviceBackups.name"],
} as const;

const MAC_WORDS =
  /\bmac(os|books?)?\b|finder|activity monitor|monitor de atividade|menu bar|barra de menus|\bdock\b|full disk access|acesso total ao disco|spotlight|time machine|icloud|system settings|\bajustes\b|privacy & security|privacidade e segurança|login items|itens de início de sessão|low power mode|modo de pouca energia|xcode|\bnotch\b/i;

function split(catalog: Parameters<typeof flatten>[0]) {
  const base = new Map<string, string>();
  const own = { windows: new Map<string, string>(), linux: new Map<string, string>() };
  for (const [key, text] of flatten(catalog)) {
    const os = SYSTEMS.find((s) => key.startsWith(`${s}.`));
    if (os) own[os].set(key.slice(os.length + 1), String(text));
    else base.set(key, String(text));
  }
  return { base, own };
}

describe.each(["pt-BR", "en"] as const)("texts per system in %s (SPEC-0030 AC-4, AC-5)", (locale) => {
  const { base, own } = split(LOCALES[locale]);
  const placeholders = (text: string) => [...new Set(text.match(/\{\w+\}/g))].sort();

  it("macOS shows the base text of every key", () => {
    const t = createTranslator(locale, undefined, "macos");
    for (const [key, text] of base) expect(t(key)).toBe(text);
  });

  it.each(SYSTEMS)("every %s text replaces a base text and keeps its placeholders", (os) => {
    expect(own[os].size).toBeGreaterThan(0);
    for (const [key, text] of own[os]) {
      expect(base.has(key), key).toBe(true);
      expect(placeholders(text), key).toEqual(placeholders(base.get(key) ?? ""));
    }
  });

  it.each(SYSTEMS)("%s never names a Mac thing", (os) => {
    const t = createTranslator(locale, undefined, os);
    const hidden = new Set<string>([...NEVER_SHOWN.both, ...NEVER_SHOWN[os]]);
    const wrong = [...base.keys()].filter((key) => !hidden.has(key) && MAC_WORDS.test(t(key)));
    expect(wrong).toEqual([]);
    for (const key of hidden) {
      expect(base.has(key), `${key} is on the list but does not exist`).toBe(true);
      expect(own[os].has(key), `${key} has a text and is on the list`).toBe(false);
    }
  });
});

describe("compareLocales", () => {
  it("accepts matching catalogs", () => {
    expect(compareLocales({ a: { x: { y: "Hi {name}" } }, b: { x: { y: "Olá {name}" } } })).toEqual([]);
  });

  it("reports a key missing on each side", () => {
    expect(compareLocales({ a: { only: "A", both: "x" }, b: { both: "y", other: "B" } })).toEqual([
      'missing key "only" in b',
      'missing key "other" in a',
    ]);
  });

  it("reports empty and non-string values", () => {
    expect(compareLocales({ a: { k: " ", n: 1 }, b: { k: "ok", n: "ok" } })).toEqual([
      'key "k" in a must be a non-empty string',
      'key "n" in a must be a non-empty string',
    ]);
  });

  it("reports placeholder mismatches", () => {
    expect(compareLocales({ a: { k: "{app} uses {size}" }, b: { k: "{app} usa {tamanho}" } })).toEqual([
      'placeholders of "k" differ: a {app,size} vs b {app,tamanho}',
    ]);
  });

  it("ignores placeholder order and repeats", () => {
    expect(compareLocales({ a: { k: "{x} {y} {x}" }, b: { k: "{y} {x}" } })).toEqual([]);
  });
});

describe("flatten", () => {
  it("produces dotted keys", () => {
    expect([...flatten({ a: { b: "1", c: { d: "2" } } }).keys()]).toEqual(["a.b", "a.c.d"]);
  });
});
