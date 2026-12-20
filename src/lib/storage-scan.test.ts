import { describe, expect, it } from "vitest";
import en from "../../locales/en.json";
import ptBR from "../../locales/pt-BR.json";
import { createTranslator } from "@/lib/i18n";
import type { CategoryDto, StorageScanDto } from "@/lib/ipc";
import {
  ACK_TIMEOUT_MS,
  ackDone,
  type HeldAck,
  rowSizeText,
  scanPhase,
  visibleRows,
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

  it("visibleRows: 3 collapsed, all expanded", () => {
    const rows = [1, 2, 3, 4, 5, 6, 7, 8];
    expect(visibleRows(rows, false)).toEqual([1, 2, 3]);
    expect(visibleRows(rows, true)).toEqual(rows);
    expect(visibleRows([1, 2], false)).toEqual([1, 2]);
  });
});

describe("rowSizeText", () => {
  const row = (extra: Partial<CategoryDto>): CategoryDto => ({
    id: "downloads",
    bytes: 30_000_000_000,
    count: null,
    complete: true,
    revealable: true,
    ...extra,
  });
  it.each([
    ["pt-BR", "30 GB", "pelo menos 12 GB", "3 cópias", "1 cópia"],
    ["en", "30 GB", "at least 12 GB", "3 copies", "1 copy"],
  ] as const)("%s", (locale, size, atLeast, copies, one) => {
    const t = createTranslator(locale);
    expect(rowSizeText(row({}), t, locale)).toBe(size);
    expect(rowSizeText(row({ bytes: 12_400_000_000, complete: false }), t, locale)).toBe(atLeast);
    expect(rowSizeText(row({ id: "localSnapshots", bytes: null, count: 3 }), t, locale)).toBe(copies);
    expect(rowSizeText(row({ id: "localSnapshots", bytes: null, count: 1 }), t, locale)).toBe(one);
  });
});

describe("catalog (AC-10)", () => {
  const get = (catalog: object, key: string) =>
    key.split(".").reduce<unknown>((node, part) => (node as Record<string, unknown>)?.[part], catalog);
  const scanKeys: [string, string, string][] = [
    ["heading", "O que mais ocupa espaço", "What takes up the most space"],
    ["reveal", "Mostrar no Finder", "Show in Finder"],
    ["showAll", "Mostrar todas ({n})", "Show all ({n})"],
    ["showFewer", "Mostrar menos", "Show fewer"],
    ["atLeast", "pelo menos {size}", "at least {size}"],
    ["copies", "{n} cópias", "{n} copies"],
    ["copiesOne", "1 cópia", "1 copy"],
    ["lastChecked", "Verificado há {duration}", "Checked {duration} ago"],
    ["rescan", "Verificar de novo", "Check again"],
    ["scanNow", "Verificar agora", "Check now"],
    ["retry", "Tentar de novo", "Try again"],
    ["running", "Verificando as pastas…", "Checking folders…"],
    ["done", "Pastas verificadas.", "Folders checked."],
    ["never", "Ainda não verifiquei as pastas.", "I haven't checked the folders yet."],
    ["failed", "Não consegui verificar as pastas.", "Couldn't check the folders."],
    [
      "failedKeep",
      "A última verificação falhou; estes são os números anteriores.",
      "The last check failed; these are the previous numbers.",
    ],
    ["nothingBig", "Nada grande nas pastas que verifiquei.", "Nothing big in the folders I checked."],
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

  const categories: [string, string, string, string, string][] = [
    ["trash", "Lixeira", "Arquivos que você apagou. Só liberam espaço quando a Lixeira é esvaziada.", "Trash", "Files you deleted. They free space only when the Trash is emptied."],
    ["downloads", "Downloads", "Arquivos baixados da internet e de outros apps.", "Downloads", "Files downloaded from the internet and other apps."],
    ["appCaches", "Arquivos temporários dos apps", "Cópias que os apps refazem quando precisam.", "Temporary app files", "Copies apps rebuild when they need them."],
    ["deviceBackups", "Backups de iPhone e iPad", "Cópias dos seus aparelhos guardadas neste Mac.", "iPhone and iPad backups", "Copies of your devices kept on this Mac."],
    ["docker", "Docker", "Imagens e contêineres do Docker, guardados num único arquivo.", "Docker", "Docker images and containers, kept in one file."],
    ["xcode", "Xcode", "Arquivos de compilação, arquivos de apps e simuladores.", "Xcode", "Build files, app archives and simulators."],
    ["nodeModules", "Pastas node_modules", "Dependências de projetos JavaScript; o projeto baixa de novo se precisar.", "node_modules folders", "JavaScript project dependencies; a project downloads them again when needed."],
    ["packageCaches", "Downloads de ferramentas", "Pacotes guardados por npm, Cargo, Gradle e Homebrew.", "Developer tool downloads", "Packages kept by npm, Cargo, Gradle and Homebrew."],
    ["mailMessages", "Anexos do Mail e do Mensagens", "Arquivos recebidos em e-mails e mensagens.", "Mail and Messages attachments", "Files received in email and messages."],
    ["localSnapshots", "Cópias locais do Time Machine", "O macOS apaga essas cópias sozinho quando precisa de espaço.", "Local Time Machine copies", "macOS deletes these copies on its own when it needs space."],
  ];
  it.each(categories)("storage.category.%s", (id, ptName, ptAbout, enName, enAbout) => {
    expect(get(ptBR.storage.category, `${id}.name`)).toBe(ptName);
    expect(get(ptBR.storage.category, `${id}.about`)).toBe(ptAbout);
    expect(get(en.storage.category, `${id}.name`)).toBe(enName);
    expect(get(en.storage.category, `${id}.about`)).toBe(enAbout);
  });
});
