# UX spec

How Breathbar looks, reads and behaves. Requirements IDs refer to
[requirements.md](requirements.md); levels and reasons come from the
[health model](health-model.md).

## 1. Menu bar item

### Display modes (FR-3)

| Mode | OK | Under strain | Critical | Default |
| --- | --- | --- | --- | --- |
| A — icon only | template glyph | amber glyph, half-filled mark | red glyph, exclamation mark | ✅ |
| B — icon + word | template glyph | glyph + "Pesado" / "Disco 22 GB" | glyph + "Crítico" / "Disco 6 GB" | |
| C — icon + number | glyph + "42%" (pressure) or "210 GB" (free disk) | glyph + "78%" | glyph + "96%" / "8 GB" | |
| D — compact text | "CPU 12% · Mem 40% · 210 GB" (Mem = memory **pressure** %, not RAM used) | same, colored | same, colored | |

Rules:

- Max **12 characters** of title in modes B and C. From M4 (SPEC-0017) the
  status button uses the system font with **tabular digits** in B, C and D, and
  short numbers are padded with figure spaces (`  8%`, `  24 GB`), so
  the item keeps its width from tick to tick (only `100%` is one digit wider).
  Mode D is exempt from the limit and opt-in; Settings warns under D that long
  titles may be hidden behind the notch on MacBooks.
- Modes C and D keep the glyph (shape, colour, disk badge) and show their
  numbers at every level, OK included. "Mem" is memory **pressure**.
- **Colour per dimension:** a number is coloured only when **its own**
  dimension is not OK (memory, CPU, or storage Low/Critical), following the
  held level, not a threshold on the shown value; the verdict stays in the
  glyph. In D each segment is coloured on its own; separators never are.
  Text colours adapt to the bar (WCAG 4.5:1): Under strain `#8F4E00` on a
  light bar / `#FFB340` on a dark bar; Critical `#B3261E` / `#FF8F8A`. Mode B's
  word stays plain.
- The tooltip and the VoiceOver label are the same in every mode.
- A disk warning adds a small **disk badge** to the glyph in every mode.
- Shapes differ per level so the icon is readable without color (NFR-5).
- Colored glyphs must be tested on light, dark and transparent/"Liquid Glass" menu
  bars (macOS 26+).

### On Windows and Linux ([SPEC-0033](../specs/SPEC-0033-windows-linux-tray-and-panel.md))

- An icon near the clock, always as mode A: the system shows no text beside it. Settings
  then has a page **Ícone** / **Icon** with one sentence instead of the choice.
- The same glyphs. At "OK": white on Windows (black on a light taskbar), grey `#808080`
  on Linux, where no app can know the bar's colour. Amber and red stay, and so do the
  different shapes.
- Left click: the panel. Right click: a menu with **Abrir o Breathbar**, **Configurações**
  and **Sair do Breathbar**. On GNOME one click opens the menu and a double click the
  panel; an app cannot change that.

### Accessibility label (FR-4)

`"Breathbar: Pesado — pouca memória"` / `"Breathbar: Under strain — low memory"`.
When the first reason is swap-outs at "Pesado": "usando o disco como memória" /
"using the disk as memory" (SPEC-0029).
On Windows and Linux there is no separate label: screen readers read the tooltip
(Windows) or the icon's title (Linux), and both start with the verdict.

## 2. Hover tooltip (FR-5)

Native tooltip, set from Rust, at most 4 lines:

```text
Breathbar — Pesado
Pouca memória: Google Chrome usa 6,1 GB
Disco: 38 GB livres — enche em ~12 dias
Clique para ver detalhes
```

When the first reason is swap-outs at "Pesado", line 2 is "Usando o disco como
memória: Google Chrome usa 6,1 GB" (SPEC-0029): it does not say that memory is short.
The first reason is also the one in its card's reason line (§3.3).
No article before the app name: its gender is unknown ("o Chrome", "a Música").
When storage is critical because the *real* free space is below 5 GB and Finder
shows more (purgeable space, snapshots), the disk line says so:
"Disco: 3,0 GB realmente livres" / "Disk: only 3.0 GB actually free" (SPEC-0006).

When OK:

```text
Breathbar — Tudo certo
Memória ok · Processador 12%
Disco: 210 GB livres
```

The disk line gets the forecast suffix (SPEC-0008) at every verdict, OK
included ("Disco: 60 GB livres — enche em ~10 dias"), but never while storage is
Critical, and never on the "realmente livres" form. One day uses the singular:
"enche em ~1 dia" / "full in ~1 day".

On Windows the text has at most 127 characters: when it is longer, the last line goes
first, then the longest line ends in "…". On Linux the first line is the title.

## 3. Panel (FR-10…FR-20)

> Look and layout: [SPEC-0025](../specs/SPEC-0025-visual-refresh.md) (cards,
> icon-button footer, Settings with a sidebar). The sketch below shows content
> and order, not the look.

About **360 pt wide**, height fits content (max 80% of the screen), anchored under
the icon with a small arrow. Closes on blur, Esc or icon click. Always reopens on
the home view.

```text
┌────────────────────────────────────────────┐
│ ╭────────────────────────────────────────╮ │
│ │ Memória              13,0 GB / 16,0 GB │ │  ← used / total, used in the level's colour
│ │ Falta memória: os apps abertos         │ │  ← why, only when not OK
│ │ precisam de mais do que o Mac tem…     │ │
│ │ ▢ Google Chrome  ███████      4,1 GB › │ │
│ │ ▢ Docker         ███          2,0 GB › │ │
│ │ ▢ Figma          ██           1,3 GB › │ │
│ │ ▢ Slack          ██           1,2 GB › │ │
│ │ ▢ Spotify        █            512 MB › │ │
│ │ … Outros apps                 1,1 GB   │ │
│ │ ⚙ macOS (sistema)    cerca de 2,8 GB   │ │
│ ╰────────────────────────────────────────╯ │
│ ╭────────────────────────────────────────╮ │
│ │ Processador                 23% / 100% │ │
│ │ ▢ Docker    ███████      Médio · 12% › │ │  ← same rows, by processor use
│ │ …                                      │ │
│ ╰────────────────────────────────────────╯ │
│ ╭────────────────────────────────────────╮ │
│ │ Armazenamento          455 GB / 494 GB │ │
│ │ ▢ Xcode          ███████       62 GB ▱ │ │  ← ▱ = Mostrar no Finder
│ │ ▢ Docker         █████       ≥ 41 GB ▱ │ │
│ │ …                                      │ │  ← 5 largest categories
│ │ … Outros             cerca de 304 GB   │ │
│ │ Lugares que não consigo ver (3)      › │ │
│ │ Verificado há 3 h    Verificar de novo │ │
│ ╰────────────────────────────────────────╯ │
│  [∿] [▤] [⚙]                          [⏻]  │  ← icon buttons (§3.5)
└────────────────────────────────────────────┘
```

### 3.1 Verdict (FR-12), for VoiceOver only

- No visible verdict card (owner decision, 2026-12-21,
  [SPEC-0025](../specs/SPEC-0025-visual-refresh.md) §3.2): the menu bar icon
  already shows the level. On screen the panel shows a level as the colour of
  each card's used amount (§3.3, §3.4) and, in Memória and Processador, one line
  that says why (§3.3).
- Visually hidden, first in the panel: the level word (`h1`), one sentence for
  the top reason, how long the level has lasted ("há 4 min"), and the live
  region (§8).
- No suggestion button: quitting is in the app rows (§3.3), System Settings ›
  Storage in the footer (§3.5).
- The sentence and the duration come from catalog keys (SPEC-0010 §3.5); the
  memory sentences say "o disco como memória extra", never "swap" (§6).
- Optional later: 30-min verdict sparkline (P2).

### 3.2 Why (FR-13, removed)

Removed by owner decision on 2026-12-21
([SPEC-0025](../specs/SPEC-0025-visual-refresh.md) §3.2): the panel has no list
of reasons. The health model still ranks up to 3; the first one is in the tooltip
(§2), in the status item's label (§1) and in the VoiceOver verdict (§3.1). Since
2026-12-25 the Memória and Processador cards each show one reason line (§3.3). Known
passing system work (Spotlight, Photos, iCloud…) is a **culprit label** of a
reason, marked "(temporário)" in the tooltip, not a reason of its own (SPEC-0007
D9).

### 3.3 Top apps (FR-14, FR-15)

- Two cards, **Memória** and **Processador** (SPEC-0025, no switch). Each
  header shows "used / total" top right, the used amount bold and in the
  level's colour: "8,8 GB / 16,0 GB" (binary units) and "23% / 100%". The
  colour is the engine's held level, not the used ÷ total ratio
  ([health model](health-model.md#1-memory-the-main-slow-signal)).
  VoiceOver reads the units spoken and the level word (`tray.level.*`).
- **Reason line** ([SPEC-0029](../specs/SPEC-0029-memory-level.md)): while the
  card's level is not OK, one muted sentence under the header says why, e.g. "O
  Mac está usando o disco como memória extra." When the problem is over and only
  the 3-minute hold keeps the colour, it adds "Já está melhorando." It wraps, never
  cut. While the pointer, or the keyboard focus, is anywhere in the panel, no
  line appears, changes or goes away, so nothing moves under the pointer; colours
  stay live.
- 5 rows: app icon (from the app bundle), name (truncate with tooltip), heat bar
  (relative to the top app), value:
  - Memory: "6,1 GB" (1 decimal), in **binary units like Activity Monitor**
    (2³⁰ bytes shown as "GB"), so the number matches Activity Monitor
    (SPEC-0006 §3.3, decision D6). It matches the tray tooltip: the panel uses
    a TS port of `i18n/format.rs` (`src/lib/format.ts`) that shares its test
    vectors (`src/lib/format-vectors.json`).
  - CPU: "Médio · 35%" — word (Baixo < 10%, Médio < 40%, Alto ≥ 40%, on the
    rounded %) + % of the whole Mac. "Outros apps" and "macOS (sistema)" show
    the percentage only.
- "macOS (sistema)" reads "cerca de 3,4 GB" / "about 3.4 GB" (an approximate
  value); in memory it is always shown and reads "não medido agora" / "not
  measured right now" when it is 0 (SPEC-0011 §3.1).
- Row hover reveals **Sair** (FR-30), a pointer shortcut. Every app row has a
  chevron (SPEC-0014, SPEC-0015): its expanded region holds, in order, an
  action bar **Sair do {app}** (quittable rows; the keyboard and VoiceOver
  path), the helper processes (two or more; FR-15) and the checkbox **Não
  avisar sobre este app** (always, outside the actions group). The aggregate
  rows have no chevron. Sair opens an inline confirmation ("Sair do {app}?",
  focus on **Cancelar**, Esc cancels); a status line under the name says
  "Saindo…", "{app} fechou." or, after ~5 s, "ainda está aberto" with
  **Forçar saída…** (second confirmation, red button) and **Deixar aberto**.
- Rows "Outros apps", "macOS (sistema)", Breathbar itself and any deny-listed app
  (FR-32) show no **Sair**.
- Breathbar appears in the list like any other app — honesty over vanity.

### 3.4 Storage (FR-16, FR-17)

- Header: "Armazenamento" and, top right, "used / total" (e.g. "455 GB / 494
  GB"): the used amount bold and in the level's colour (Low amber, Critical
  red), the total muted (SPEC-0025, owner 2026-12-21). VoiceOver reads a
  sentence with the units spoken and the tray's level words ("Disco quase
  cheio" / "Disco cheio"), so the level is never colour alone. No chip, no
  free-space headline, no manage button (a footer button opens System
  Settings › Storage).
- Body laid out like Memória and Processador (SPEC-0025, owner 2026-12-21):
  one list in the app rows' grid with the 5 largest categories that have a
  size (SPEC-0020 scan, ≥ 1 MB): a muted glyph, the name, a thin bar relative
  to the largest row, the size ("≥ 12 GB" when part could not be read;
  VoiceOver reads "pelo menos 12 GB") and **Mostrar no Finder** as a small icon
  button where app rows have their chevron (only where Breathbar may look now).
  Then a muted **Outros** ("cerca de 204 GB"): the header's used amount minus
  the rows, never below 0, so the list adds up to the header; Time Machine
  copies (a count, no size), macOS, apps and unchecked files are in it. Before
  the first scan "Outros" is the whole used amount.
- No stacked bar, forecast, real-free note, Detalhes, inner heading or
  "Mostrar todas".
- Under the list, muted: the failed-check note, SPEC-0019's "Lugares que não
  consigo ver (N)" row, then "Verificado há 3 h · **Verificar de novo**"
  ("Ainda não verifiquei." and **Verificar agora** before the first scan; no
  spinner: the text says "Verificando as pastas…"). Nothing here deletes or
  moves a file (FR-34 is P2).

### 3.5 Footer (FR-18)

One row of icon buttons (SPEC-0025), each with its name as tooltip and accessible
name: Monitor de Atividade, Ajustes de Armazenamento and Ajustes (gear) on the
left, Sair do Breathbar on the right. The first two call Rust's
`open_activity_monitor` and `open_system_settings { pane: "storage" }`
(SPEC-0012); a failure shows "Não consegui abrir {target}." under the row.

Update row (SPEC-0022, FR-65): only when an update is downloaded and verified,
a row above the buttons: "Versão {version} pronta." and a primary **Reiniciar
para atualizar** button (first in Tab order; while installing it is disabled,
busy and reads "Atualizando…"). If the install fails, "Não consegui instalar a
atualização. O Breathbar continua na versão atual." under it. No notification
and no live announcement: calm by design.

### 3.6 The panel on Windows and Linux (SPEC-0033)

- The same card, 360 wide, **without an arrow**, beside the taskbar on whichever side it
  is, near the icon. Where the system does not tell the icon's place: the end of the bar.
- It grows away from the bar, and closes on blur, Esc, a click on the icon or Alt+F4.
- Shortcuts use Ctrl instead of Cmd (Ctrl+, and Ctrl+Q; Ctrl+W in Settings).
- The first start by hand opens the panel. A start at login opens nothing.
- **A Linux desktop without tray icons** (GNOME without an extension): every start by hand
  opens the panel as a normal window, with a frame and in the task list. Its first, muted
  line says why: "Sem ícone na bandeja. No GNOME, a extensão AppIndicator mostra o
  ícone." It closes with Esc or its close button, not on blur.
- In a Windows contrast theme, cards, buttons and bars have lines around them, and what is
  chosen or filled has the theme's highlight colour.

## 4. Settings window

A small separate window (gets a Dock icon only while open, like Pacebar). A
choice applies at once, with no Save button; Cmd-W closes the window and Cmd-Q
quits. In M3 (SPEC-0013) it had the first three settings below; Notificações and
Abrir ao iniciar sessão joined in M4 (SPEC-0015/0016), Armazenamento in M5
(SPEC-0019) and Atualizações in M6 (SPEC-0022).

Since SPEC-0025 (§3.3) it is a sidebar with six pages: **Geral** (Tamanho do
texto, Idioma, Abrir ao iniciar sessão), **Barra de menus** (Exibição),
**Notificações**, **Armazenamento**, **Atualizações** and **Sobre**.

- Exibição (menu bar modes A–D, SPEC-0013 and SPEC-0017). While C is chosen, a
  nested "Número mostrado" group picks Memória (pressão) / Processador /
  Espaço livre no disco (default Memória; kept when switching modes). Under D a
  muted note: "Em MacBooks com notch, um texto longo pode ficar escondido atrás
  dele. Se o ícone sumir, abra o Breathbar pelo Finder ou Spotlight."
- Tamanho do texto: Normal / Grande / Muito grande (root `rem` × 1.0 / 1.15 / 1.3)
- Idioma: Sistema / Português (Brasil) / English
- Notificações (SPEC-0015): "Avisar quando algo precisar de atenção" (on by
  default) with the hint "Até 3 por dia. O macOS também controla isso em
  Ajustes do Sistema › Notificações."; "Apps silenciados", one row per muted app
  with **Voltar a avisar** ("Nenhum app silenciado." when empty)
- Abrir ao iniciar sessão: a switch (SPEC-0016), off by default; macOS is the
  source of truth. When macOS needs the user's approval, a note and an "Abrir
  Itens de Início de Sessão" button; outside the installed app it is disabled
  with "Disponível só no app instalado."
- Armazenamento: medir a pasta Downloads; procurar pastas node_modules (both
  off by default, each with a short note; SPEC-0019)
- Atualizações (SPEC-0022): "Procurar e baixar automaticamente" (on by default)
  with the hint "Uma vez por dia, pergunta ao GitHub se há versão nova. Nada
  sobre você ou seu Mac é enviado.", a **Procurar agora** button (disabled while
  busy or unavailable), a status line (Procurando… / Você está na versão mais
  recente. / Baixando a versão {version}… / Não consegui verificar agora… /
  Versão {version} pronta.), and in that last state the footer's **Reiniciar
  para atualizar**. Outside an installed release build: "Atualizações desligadas
  nesta versão de desenvolvimento." (or, when run in place from Downloads, "Mova
  o Breathbar para a pasta Aplicativos para receber atualizações.")
- Sobre: "Breathbar", "Versão {version}", "Código aberto, licença MIT." and a
  "Código no GitHub" link (SPEC-0016)

## 5. Onboarding (removed)

Removed by owner decision on 2026-12-21 ([SPEC-0026](../specs/SPEC-0026-remove-onboarding.md)): on first launch Breathbar only appears in the menu bar; everything to configure is in Settings.

## 6. Writing style

- Address the user as **você**; short sentences; everyday words: *memória,
  processador, disco*. Technical words (swap, RAM, CPU, purgeable) stay out of
  the UI. The one exception is the compact text of display mode D ("CPU 12% ·
  Mem 40%", §1).
- Every reason names a **cause** and, when possible, a **culprit**.
- Never alarmist, never blame the user, never promise performance gains.
- Numbers: pt-BR gives "6,1 GB", "há 4 min" (durations come from catalog keys,
  not `Intl.RelativeTimeFormat`, whose ICU output differs between engines and
  adds a period: SPEC-0010 D2). **Disk** bytes are base-10 like
  Finder (rounded down); **memory** bytes are binary like Activity Monitor
  (2³⁰ B shown as "GB"). Rust formats the tray's numbers (`i18n/format.rs`,
  SPEC-0006); the panel's numbers must match them: the panel's TS port
(`src/lib/format.ts`) shares the same test vectors.

## 7. Notifications (FR-50, FR-51)

Plain macOS notifications (title + body; no action buttons until FR-52). Strings
come from the shared locale catalog. Clicking a notification opens the panel.

| Event | Title (pt-BR) | Body (pt-BR) |
| --- | --- | --- |
| Storage `Low` | Disco quase cheio | Restam {available} livres. Veja o que está ocupando espaço. |
| Storage `Critical` | Disco cheio | Restam só {available}. O Mac pode travar e não consegue se atualizar. |
| Overall `Critical` (memory/thermal) | Seu Mac está sobrecarregado | {reason} |
| Runaway app | {app} está pesando | {app} usa o processador em segundo plano há {minutes} min. |

English (SPEC-0015 §3.9): "Disk almost full" / "{available} left. See what is
taking up space."; "Disk full" / "Only {available} left. Your Mac may freeze and
cannot update."; "Your Mac is overloaded" / {reason}; "{app} is weighing on your
Mac" / "{app} has been using the processor in the background for {minutes}
min.". `{reason}` is the verdict card's sentence (memory, swap or very hot), plus
"Quem mais usa: {app}." for a memory reason with a culprit, else "O Mac está sem
folga e tudo pode ficar lento.". Without a free-space value the storage bodies
drop the first sentence. Notifications are silent; Focus and Do Not Disturb are
handled by macOS.

Settings offer a global on/off switch (on by default) and a list of muted apps;
every app row in the panel's expanded view (all app rows expand, SPEC-0015 §3.8)
has "Não avisar sobre este app". No notification is posted while the panel is
open or a Breathbar window (Settings) is focused; such an event is dropped, not
delayed. If the click handler fails SPEC-0015's energy check (AC-18), a click on
a notification does nothing in Breathbar (recorded here if it happens).

## 8. Accessibility (NFR-5)

- Semantic HTML: verdict is an `h1`, lists are lists, actions are `button`s.
- Visible focus ring; Tab order top-to-bottom; arrows move within lists; Esc closes.
- Bars use `role="meter"` with `aria-valuetext` ("6,1 gigabytes, 38% da memória").
- Verdict changes go to an `aria-live="polite"` region, at most once per minute.
- Contrast WCAG AA (4.5:1) in light and dark; amber text uses a dark amber or a
  filled chip with dark text.
- Honor `prefers-reduced-motion`, `prefers-contrast: more`, `prefers-color-scheme`.
- Base font 15–16 px, secondary text ≥ 13 px, hit targets ≥ 28 px.

## 9. Languages (NFR-6)

- pt-BR first, English second. One catalog per locale (`locales/pt-BR.json`,
  `locales/en.json`) loaded by **both** Rust (tray, tooltip, notifications) and React.
- Keys with placeholders: `"tray.reason.memoryTopApp": "Pouca memória: {app} usa {size}"`.
- CI fails if a key is missing in any locale.
