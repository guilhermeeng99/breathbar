import { describe, expect, it } from "vitest";
import en from "../../locales/en.json";
import ptBR from "../../locales/pt-BR.json";
import { createTranslator } from "@/lib/i18n";
import type { CategoryDto, StorageScanDto } from "@/lib/ipc";
import {
  ACK_TIMEOUT_MS,
  ackDone,
  type HeldAck,
  othersBytes,
  rowSizeShort,
  rowSizeText,
  scanPhase,
  shownRows,
} from "./storage-scan";

const RESULT = { finishedAtUnix: 1_000, categories: [], hiddenCount: 0 };
const NOW = 1_000_000;

function scan(extra: Partial<StorageScanDto> = {}): StorageScanDto {
  return { running: false, lastAttemptUnix: null, failed: false, result: null, ...extra };
}

function ack(outcome: HeldAck["outcome"], startedAtUnix = 2_000, heldAtMs = NOW): HeldAck {
  return { outcome, startedAtUnix, heldAtMs };
}

describe("scanPhase (AC-5)", () => {
  it.each([
    ["running", scan({ running: true }), null],
    ["running", scan({ result: RESULT, lastAttemptUnix: 1_000 }), ack("started")],
    ["failedNoResult", scan({ failed: true, lastAttemptUnix: 1_000 }), null],
    ["readyAfterFailure", scan({ failed: true, result: RESULT, lastAttemptUnix: 1_500 }), null],
    ["ready", scan({ result: RESULT, lastAttemptUnix: 1_000 }), null],
    ["never", scan(), null],
  ] as const)("%s", (phase, s, a) => {
    expect(scanPhase(s, a, NOW)).toBe(phase);
  });

  it("overlaps: failed + running is running; result + failed is readyAfterFailure", () => {
    expect(scanPhase(scan({ failed: true, running: true }), null, NOW)).toBe("running");
    expect(scanPhase(scan({ failed: true, running: true, result: RESULT }), null, NOW)).toBe("running");
    expect(scanPhase(scan({ failed: true, result: RESULT }), null, NOW)).toBe("readyAfterFailure");
  });

  it("a held ack with lastAttemptUnix null is running", () => {
    expect(scanPhase(scan(), ack("alreadyRunning"), NOW)).toBe("running");
  });

  it("lastAttemptUnix equal to startedAtUnix and running false is not running", () => {
    const s = scan({ result: RESULT, lastAttemptUnix: 2_000 });
    expect(scanPhase(s, ack("started"), NOW)).toBe("ready");
    expect(ackDone(s, ack("started"), NOW)).toBe(true);
  });

  it("tooSoon is never held", () => {
    const s = scan({ result: RESULT, lastAttemptUnix: 1_000 });
    expect(scanPhase(s, ack("tooSoon"), NOW)).toBe("ready");
    expect(ackDone(s, ack("tooSoon"), NOW)).toBe(true);
  });

  it("a held ack with no newer attempt is dropped after 10 s (running false)", () => {
    const s = scan({ result: RESULT, lastAttemptUnix: 1_000 });
    const a = ack("started", 2_000, NOW);
    expect(scanPhase(s, a, NOW + ACK_TIMEOUT_MS - 1)).toBe("running");
    expect(ackDone(s, a, NOW + ACK_TIMEOUT_MS - 1)).toBe(false);
    expect(scanPhase(s, a, NOW + ACK_TIMEOUT_MS)).toBe("ready");
    expect(ackDone(s, a, NOW + ACK_TIMEOUT_MS)).toBe(true);
    // While Rust says running, the ack is kept.
    expect(ackDone({ ...s, running: true }, a, NOW + 60_000)).toBe(false);
    expect(ackDone(s, null, NOW)).toBe(false);
  });

});

describe("shownRows and othersBytes (SPEC-0025 §3.2)", () => {
  const sized = (id: CategoryDto["id"], bytes: number | null): CategoryDto => ({
    id,
    bytes,
    count: bytes === null ? 3 : null,
    complete: true,
    revealable: false,
  });
  const rows = [
    sized("downloads", 30),
    sized("localSnapshots", null),
    sized("xcode", 22),
    sized("appCaches", 12),
    sized("docker", 9),
    sized("packageCaches", 6),
    sized("nodeModules", 1),
  ];

  it("the first 5 rows with a size, in Rust's order; count-only rows are left out", () => {
    expect(shownRows(rows).map((r) => r.id)).toEqual(["downloads", "xcode", "appCaches", "docker", "packageCaches"]);
    expect(shownRows([])).toEqual([]);
  });

  it("Others is used minus the shown rows, never below 0", () => {
    expect(othersBytes(100, shownRows(rows))).toBe(21);
    expect(othersBytes(50, shownRows(rows))).toBe(0);
    expect(othersBytes(100, [])).toBe(100);
  });
});

describe("rowSizeText", () => {
  it.each([
    ["pt-BR", "30 GB", "pelo menos 12 GB"],
    ["en", "30 GB", "at least 12 GB"],
  ] as const)("%s", (locale, size, atLeast) => {
    const t = createTranslator(locale);
    expect(rowSizeText({ bytes: 30_000_000_000, complete: true }, t, locale)).toBe(size);
    expect(rowSizeText({ bytes: 12_400_000_000, complete: false }, t, locale)).toBe(atLeast);
  });

  it.each(["pt-BR", "en"] as const)("%s: the visible form is short", (locale) => {
    const t = createTranslator(locale);
    expect(rowSizeShort({ bytes: 30_000_000_000, complete: true }, t, locale)).toBe("30 GB");
    expect(rowSizeShort({ bytes: 12_400_000_000, complete: false }, t, locale)).toBe("≥ 12 GB");
  });
});

describe("catalog (AC-10)", () => {
  const get = (catalog: object, key: string) =>
    key.split(".").reduce<unknown>((node, part) => (node as Record<string, unknown>)?.[part], catalog);
  const scanKeys: [string, string, string][] = [
    ["reveal", "Mostrar no Finder", "Show in Finder"],
    ["atLeast", "pelo menos {size}", "at least {size}"],
    ["lastChecked", "Verificado há {duration}", "Checked {duration} ago"],
    ["rescan", "Verificar de novo", "Check again"],
    ["scanNow", "Verificar agora", "Check now"],
    ["retry", "Tentar de novo", "Try again"],
    ["running", "Verificando as pastas…", "Checking folders…"],
    ["done", "Pastas verificadas.", "Folders checked."],
    ["never", "Ainda não verifiquei.", "Not checked yet."],
    ["failed", "Não consegui verificar as pastas.", "Couldn't check the folders."],
    [
      "failedKeep",
      "A última verificação falhou; estes são os números anteriores.",
      "The last check failed; these are the previous numbers.",
    ],
    [
      "revealFailed",
      "Não consegui mostrar {category} no Finder. Verifique de novo.",
      "Couldn't show {category} in Finder. Check again.",
    ],
  ];
  it.each(scanKeys)("storage.scan.%s", (key, pt, enText) => {
    expect(get(ptBR.storage.scan, key)).toBe(pt);
    expect(get(en.storage.scan, key)).toBe(enText);
  });

  // SPEC-0025: names only; the description sentences are gone.
  const categories: [string, string, string][] = [
    ["trash", "Lixeira", "Trash"],
    ["downloads", "Downloads", "Downloads"],
    ["appCaches", "Arquivos temporários dos apps", "Temporary app files"],
    ["deviceBackups", "Backups de iPhone e iPad", "iPhone and iPad backups"],
    ["docker", "Docker", "Docker"],
    ["xcode", "Xcode", "Xcode"],
    ["nodeModules", "Pastas node_modules", "node_modules folders"],
    ["packageCaches", "Downloads de ferramentas", "Developer tool downloads"],
    ["mailMessages", "Anexos do Mail e do Mensagens", "Mail and Messages attachments"],
    ["localSnapshots", "Cópias locais do Time Machine", "Local Time Machine copies"],
    // SPEC-0034 §3.8: only Windows and Linux have these.
    ["systemUpdates", "Arquivos de atualização do sistema", "System update files"],
    ["wsl", "Linux no Windows (WSL)", "Linux on Windows (WSL)"],
    ["sandboxedApps", "Apps Flatpak e Snap", "Flatpak and Snap apps"],
    ["systemLogs", "Registros do sistema", "System logs"],
  ];
  it.each(categories)("storage.category.%s", (id, ptName, enName) => {
    expect(get(ptBR.storage.category, id)).toEqual({ name: ptName });
    expect(get(en.storage.category, id)).toEqual({ name: enName });
  });
});
