import { describe, expect, it, vi } from "vitest";
import en from "../../locales/en.json";
import ptBR from "../../locales/pt-BR.json";
import { type Catalog, createTranslator, type Locale } from "@/lib/i18n";
import type { AppRowDto, AppsDto, CulpritDto, HealthReportDto, Level, ReasonDto } from "@/lib/ipc";
import golden from "@/test/fixtures/health-dto.json";
import { apps, row } from "@/test/top-apps-data";
import {
  culpritSize,
  displayName,
  reasonText,
  suggestionFor,
  VERDICT_KEYS,
  verdictSentence,
} from "./reasons";

const AT = 1_800_000_000;
const GIB = 2 ** 30;
const tr = { "pt-BR": createTranslator("pt-BR"), en: createTranslator("en") };

function reason(over: Partial<ReasonDto> & Pick<ReasonDto, "kind">): ReasonDto {
  return {
    severity: "strained",
    dimension: "memory",
    sinceUnix: AT - 240,
    temporary: false,
    value: null,
    byRealFree: false,
    appKey: null,
    culprits: [],
    ...over,
  };
}

function culprit(over: Partial<CulpritDto> = {}): CulpritDto {
  return { key: "com.google.Chrome", name: "Google Chrome", memoryBytes: 6_550_000_000, cpuPct: 1, cause: null, ...over };
}

const docker = culprit({ key: "com.docker.docker", name: "Docker", memoryBytes: 4 * GIB });
const system = culprit({ key: null, name: "", memoryBytes: 3_650_722_202 });
const spotlightProbable = { ...system, cause: { id: "spotlight", certainty: "probable" } } as CulpritDto;
const longName = "A".repeat(40) + "B".repeat(40);

function report(verdict: Level, reasons: ReasonDto[]): HealthReportDto {
  return { verdict, sinceUnix: AT - 240, reasons };
}

/** [name, reason, pt-BR, en] for the list sentences. */
const LIST: [string, ReasonDto, string, string][] = [
  ["memory, 0 culprits", reason({ kind: "memoryPressure" }), "Pouca memória", "Low memory"],
  [
    "memory, 1 culprit",
    reason({ kind: "swapGrowth", culprits: [culprit()] }),
    "Pouca memória: Google Chrome usa 6,1 GB",
    "Low memory: Google Chrome uses 6.1 GB",
  ],
  [
    "memory, 2 culprits",
    reason({ kind: "swapping", culprits: [culprit(), docker] }),
    "Pouca memória: Google Chrome (6,1 GB) e Docker (4,0 GB) usam mais",
    "Low memory: Google Chrome (6.1 GB) and Docker (4.0 GB) use the most",
  ],
  [
    "memory, the System culprit",
    reason({ kind: "memoryPressure", culprits: [system] }),
    "Pouca memória: macOS (sistema) usa cerca de 3,4 GB",
    "Low memory: macOS (system) uses about 3.4 GB",
  ],
  [
    "memory, a measured cause",
    reason({ kind: "memoryPressure", temporary: true, culprits: [culprit({ key: "exe:/x/mdworker_shared", name: "mdworker_shared", memoryBytes: 2_254_857_830, cause: { id: "spotlight", certainty: "measured" } })] }),
    "Pouca memória: Indexação do Spotlight usa 2,1 GB",
    "Low memory: Spotlight indexing uses 2.1 GB",
  ],
  [
    "memory, a probable cause",
    reason({ kind: "memoryPressure", temporary: true, culprits: [spotlightProbable] }),
    "Pouca memória: Indexação do Spotlight (provavelmente) usa cerca de 3,4 GB",
    "Low memory: Spotlight indexing (probably) uses about 3.4 GB",
  ],
  [
    "memory, an 80-character name",
    reason({ kind: "memoryPressure", culprits: [culprit({ name: longName, memoryBytes: 1.5 * GIB })] }),
    `Pouca memória: ${"A".repeat(32)}… usa 1,5 GB`,
    `Low memory: ${"A".repeat(32)}… uses 1.5 GB`,
  ],
  [
    "cpu busy, 0 culprits",
    reason({ kind: "cpuBusy", dimension: "cpu", sinceUnix: AT - 180 }),
    "Processador muito ocupado há 3 min",
    "Processor very busy for 3 min",
  ],
  [
    "cpu busy, 1 culprit",
    reason({ kind: "cpuBusy", dimension: "cpu", sinceUnix: AT - 180, temporary: true, culprits: [spotlightProbable] }),
    "Processador muito ocupado há 3 min: Indexação do Spotlight (provavelmente) usa mais",
    "Processor very busy for 3 min; Spotlight indexing (probably) uses the most",
  ],
  [
    "runaway",
    reason({ kind: "cpuRunaway", dimension: "cpu", sinceUnix: AT - 420, appKey: "com.docker.docker", culprits: [docker] }),
    "Docker usa o processador em segundo plano há 7 min",
    "Docker has been using the processor in the background for 7 min",
  ],
  [
    "hot, strained",
    reason({ kind: "hot", dimension: "thermal" }),
    "O Mac está quente e reduziu a velocidade",
    "Your Mac is hot and slowed down",
  ],
  [
    "hot, critical",
    reason({ kind: "hot", severity: "critical", dimension: "thermal" }),
    "O Mac está muito quente e reduziu bastante a velocidade",
    "Your Mac is very hot and slowed down a lot",
  ],
  ["warm", reason({ kind: "warm", severity: "info", dimension: "thermal" }), "O Mac está esquentando", "Your Mac is warming up"],
  [
    "low power",
    reason({ kind: "lowPower", severity: "info", dimension: "thermal" }),
    "Modo de Pouca Energia ativo: o Mac fica mais lento de propósito",
    "Low Power Mode is on: your Mac runs slower on purpose",
  ],
  [
    "disk low",
    reason({ kind: "diskLow", dimension: "storage", value: 14_000_000_000 }),
    "Disco quase cheio: 14 GB livres",
    "Disk almost full: 14 GB free",
  ],
  [
    "disk full",
    reason({ kind: "diskFull", severity: "critical", dimension: "storage", value: 3_000_000_000 }),
    "Disco cheio: 3,0 GB livres",
    "Disk full: 3.0 GB free",
  ],
  [
    "disk full, byRealFree",
    reason({ kind: "diskFull", severity: "critical", dimension: "storage", value: 3_000_000_000, byRealFree: true }),
    "Disco cheio: só 3,0 GB realmente livres",
    "Disk full: only 3.0 GB actually free",
  ],
  [
    "forecast, 8 days",
    reason({ kind: "diskForecast", severity: "info", dimension: "storage", value: 8 }),
    "No ritmo atual, o disco enche em ~8 dias",
    "At this pace, the disk will be full in ~8 days",
  ],
  [
    "forecast, 1 day",
    reason({ kind: "diskForecast", severity: "info", dimension: "storage", value: 1 }),
    "No ritmo atual, o disco enche em ~1 dia",
    "At this pace, the disk will be full in ~1 day",
  ],
  [
    "long uptime",
    reason({ kind: "longUptime", severity: "info", dimension: "uptime", value: 16 }),
    "O Mac está ligado há 16 dias. Reiniciar costuma ajudar",
    "Your Mac has been on for 16 days. Restarting usually helps",
  ],
];

describe("reasonText (AC-7)", () => {
  it.each(LIST)("%s", (_, r, pt, enText) => {
    expect(reasonText(r, tr["pt-BR"], "pt-BR", AT)).toBe(pt);
    expect(reasonText(r, tr.en, "en", AT)).toBe(enText);
  });

  it("a missing value falls back to the number-free text and logs once per kind", () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const r = reason({ kind: "diskFull", severity: "critical", dimension: "storage" });
    expect(reasonText(r, tr["pt-BR"], "pt-BR", AT)).toBe("Disco cheio");
    expect(reasonText(r, tr.en, "en", AT)).toBe("Disk full");
    expect(error).toHaveBeenCalledTimes(1);
    error.mockRestore();
  });

  it("an unknown kind is skipped with an error", () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const r = reason({ kind: "later" as ReasonDto["kind"] });
    expect(reasonText(r, tr.en, "en", AT)).toBeNull();
    expect(error).toHaveBeenCalledTimes(1);
    error.mockRestore();
  });
});

/** [name, report, pt-BR, en] for the card sentence. */
const CARD: [string, HealthReportDto, string, string][] = [
  [
    "ok",
    report("ok", []),
    "Memória, processador e disco estão folgados.",
    "Memory, processor and disk have room to spare.",
  ],
  [
    "memory pressure, no swap",
    report("strained", [reason({ kind: "memoryPressure", value: 0 })]),
    "Falta memória: os apps abertos precisam de mais do que o Mac tem livre.",
    "Not enough memory: open apps need more than your Mac has free.",
  ],
  [
    "memory pressure, null value",
    report("strained", [reason({ kind: "memoryPressure" })]),
    "Falta memória: os apps abertos precisam de mais do que o Mac tem livre.",
    "Not enough memory: open apps need more than your Mac has free.",
  ],
  [
    "memory pressure with swap",
    report("strained", [reason({ kind: "memoryPressure", value: GIB })]),
    "Falta memória: o Mac está usando o disco como memória extra.",
    "Not enough memory: your Mac is using the disk as extra memory.",
  ],
  [
    "swap growth",
    report("strained", [reason({ kind: "swapGrowth", value: GIB })]),
    "Falta memória: o Mac está usando o disco como memória extra.",
    "Not enough memory: your Mac is using the disk as extra memory.",
  ],
  [
    "swapping",
    report("critical", [reason({ kind: "swapping", severity: "critical", value: 8 * GIB })]),
    "Falta memória: o Mac está usando o disco como memória extra.",
    "Not enough memory: your Mac is using the disk as extra memory.",
  ],
  [
    "cpu busy",
    report("strained", [reason({ kind: "cpuBusy", dimension: "cpu" })]),
    "O processador está muito ocupado, e tudo fica mais lento.",
    "The processor is very busy, so everything slows down.",
  ],
  [
    "runaway",
    report("strained", [reason({ kind: "cpuRunaway", dimension: "cpu", appKey: "com.docker.docker", culprits: [docker] })]),
    "Docker está usando o processador em segundo plano.",
    "Docker is using the processor in the background.",
  ],
  [
    "hot, strained",
    report("strained", [reason({ kind: "hot", dimension: "thermal" })]),
    "O Mac está quente e reduziu a velocidade para esfriar.",
    "Your Mac is hot and slowed itself down to cool off.",
  ],
  [
    "hot, critical",
    report("critical", [reason({ kind: "hot", severity: "critical", dimension: "thermal" })]),
    "O Mac está muito quente e reduziu bastante a velocidade para esfriar.",
    "Your Mac is very hot and slowed itself down a lot to cool off.",
  ],
  [
    "disk low",
    report("strained", [reason({ kind: "diskLow", dimension: "storage", value: 14_000_000_000 })]),
    "O disco está quase cheio: restam 14 GB livres.",
    "The disk is almost full: 14 GB left.",
  ],
  [
    "disk full",
    report("critical", [reason({ kind: "diskFull", severity: "critical", dimension: "storage", value: 3_000_000_000 })]),
    "O disco está cheio: restam só 3,0 GB. O Mac pode travar e não consegue se atualizar.",
    "The disk is full: only 3.0 GB left. Your Mac may freeze and cannot update.",
  ],
  [
    "disk full, byRealFree",
    report("critical", [reason({ kind: "diskFull", severity: "critical", dimension: "storage", value: 3_000_000_000, byRealFree: true })]),
    "O disco está cheio: só 3,0 GB estão realmente livres.",
    "The disk is full: only 3.0 GB is actually free.",
  ],
  [
    "an Info kind first (unreachable)",
    report("strained", [reason({ kind: "warm", severity: "info", dimension: "thermal" })]),
    "O Mac está esquentando",
    "Your Mac is warming up",
  ],
];

describe("verdictSentence (AC-7)", () => {
  it.each(CARD)("%s", (_, r, pt, enText) => {
    expect(verdictSentence(r, tr["pt-BR"], "pt-BR")).toBe(pt);
    expect(verdictSentence(r, tr.en, "en")).toBe(enText);
  });

  it("renders the golden DTO", () => {
    const dto = golden as HealthReportDto;
    expect(verdictSentence(dto, tr["pt-BR"], "pt-BR")).toBe(
      "Falta memória: o Mac está usando o disco como memória extra.",
    );
    expect(dto.reasons.map((r) => reasonText(r, tr["pt-BR"], "pt-BR", AT))).toEqual([
      "Pouca memória: Google Chrome (6,1 GB) e Indexação do Spotlight (provavelmente) (cerca de 3,4 GB) usam mais",
      "Disco cheio: só 3,0 GB realmente livres",
      "Docker usa o processador em segundo plano há 7 min",
    ]);
  });
});

describe("displayName and culpritSize", () => {
  it.each([
    ["pt-BR", "macOS (sistema)", "cerca de 3,4 GB"],
    ["en", "macOS (system)", "about 3.4 GB"],
  ] as const)("System bucket in %s", (locale: Locale, name, size) => {
    expect(displayName(system, tr[locale])).toBe(name);
    expect(culpritSize(system, locale, tr[locale])).toBe(size);
  });

  it("keeps names of 32 code points whole", () => {
    const name = "é".repeat(32);
    expect(displayName(culprit({ name }), tr.en)).toBe(name);
    expect(displayName(culprit({ name: `${name}x` }), tr.en)).toBe(`${name}…`);
  });
});

describe("suggestionFor (AC-8; SPEC-0014 AC-9)", () => {
  const appsWith = (...rows: AppRowDto[]): AppsDto => ({ status: "ready", ...apps({ rows }) });
  const chrome = row("com.google.Chrome", GIB, 1, { name: "Google Chrome", canQuit: true });
  const ready = appsWith(chrome, row("com.docker.docker", GIB, 1, { canQuit: false }));
  const quitChrome = { kind: "quit", key: "com.google.Chrome", name: "Google Chrome" };
  it.each([
    ["diskLow top", report("strained", [reason({ kind: "diskLow", value: 1 })]), { kind: "storage" }],
    ["diskFull top", report("critical", [reason({ kind: "diskFull", value: 1 })]), { kind: "storage" }],
    ["memory top, no culprit", report("strained", [reason({ kind: "swapping" })]), null],
    ["memory top, quittable culprit", report("strained", [reason({ kind: "swapping", culprits: [culprit()] })]), quitChrome],
    [
      "cpu runaway uses appKey",
      report("strained", [reason({ kind: "cpuRunaway", dimension: "cpu", appKey: "com.google.Chrome" })]),
      quitChrome,
    ],
    [
      "culprit with a cause",
      report("strained", [reason({ kind: "swapping", culprits: [{ ...culprit(), cause: { id: "photos", certainty: "measured" } }] })]),
      null,
    ],
    ["system bucket", report("strained", [reason({ kind: "swapping", culprits: [system] })]), null],
    ["denied row", report("strained", [reason({ kind: "swapping", culprits: [docker] })]), null],
    ["thermal top", report("critical", [reason({ kind: "hot", dimension: "thermal", culprits: [culprit()] })]), null],
    ["ok", report("ok", []), null],
    [
      "storage second",
      report("strained", [reason({ kind: "swapping" }), reason({ kind: "diskLow", value: 1 })]),
      null,
    ],
  ] as const)("%s", (_, r, expected) => {
    expect(suggestionFor(r, ready)).toEqual(expected);
  });

  it("needs ready apps", () => {
    const r = report("strained", [reason({ kind: "swapping", culprits: [culprit()] })]);
    expect(suggestionFor(r)).toBeNull();
    expect(suggestionFor(r, { status: "pending" })).toBeNull();
  });
});

describe("VERDICT_KEYS (AC-9)", () => {
  it.each([
    ["pt-BR", ptBR],
    ["en", en],
  ] as const)("all resolve in %s", (locale, catalog) => {
    const error = vi.spyOn(console, "error").mockImplementation(() => {});
    const t = createTranslator(locale, catalog as Catalog);
    for (const key of VERDICT_KEYS) expect(t(key)).not.toBe(key);
    expect(error).not.toHaveBeenCalled();
    error.mockRestore();
  });
});
