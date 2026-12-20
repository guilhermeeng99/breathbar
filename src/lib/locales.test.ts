import { describe, expect, it } from "vitest";
import en from "../../locales/en.json";
import ptBR from "../../locales/pt-BR.json";
import { compareLocales, flatten } from "./locale-parity";

describe("locale files (NFR-6)", () => {
  it("pt-BR and en have the same keys, non-empty strings and placeholders", () => {
    // A failure lists every problem, e.g. 'missing key "panel.quit" in pt-BR'.
    expect(compareLocales({ "pt-BR": ptBR, en })).toEqual([]);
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
