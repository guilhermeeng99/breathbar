# UX spec

How Breathbar looks, reads and behaves. Requirements IDs refer to
[requirements.md](requirements.md); levels and reasons come from the
[health model](health-model.md).

## 1. Menu bar item

### Display modes (FR-3)

| Mode | OK | Under strain | Critical | Default |
| --- | --- | --- | --- | --- |
| A — icon only | template glyph | amber glyph, half-filled mark | red glyph, exclamation mark | ✅ |
| B — icon + word | template glyph | glyph + "Pesado" | glyph + "Crítico" / "Disco 6 GB" | |
| C — icon + number | glyph + "42%" (pressure) or "210 GB" (free disk) | glyph + "78%" | glyph + "96%" / "8 GB" | |
| D — compact text | "CPU 12% · Mem 40% · 210 GB" (Mem = memory **pressure** %, not RAM used) | same, colored | same, colored | |

Rules:

- Max **12 characters** of title in modes B and C; tabular numbers; stable width
  (no jitter). Mode D is exempt and opt-in; settings warn that long titles may be
  hidden behind the notch on MacBooks.
- A disk warning adds a small **disk badge** to the glyph in every mode.
- Shapes differ per level so the icon is readable without color (NFR-5).
- Colored glyphs must be tested on light, dark and transparent/"Liquid Glass" menu
  bars (macOS 26+).

### Accessibility label (FR-4)

`"Breathbar: Pesado — pouca memória"` / `"Breathbar: Under strain — low memory"`.

## 2. Hover tooltip (FR-5)

Native tooltip, set from Rust, at most 4 lines:

```text
Breathbar — Pesado
Pouca memória: o Chrome usa 6,1 GB
Disco: 38 GB livres — enche em ~12 dias
Clique para ver detalhes
```

When OK:

```text
Breathbar — Tudo certo
Memória ok · Processador 12%
Disco: 210 GB livres
```

## 3. Panel (FR-10…FR-20)

About **360 pt wide**, height fits content (max 80% of the screen), anchored under
the icon with a small arrow. Closes on blur, Esc or icon click. Always reopens on
the home view.

```text
┌──────────────────────────────────────┐
│  ◐  Pesado                           │  ← verdict card (28–32 px word)
│  Falta memória: o Mac está usando o  │
│  disco como memória extra.  há 4 min │
│  [ Sair do Chrome ]                  │  ← one primary suggestion (optional)
├──────────────────────────────────────┤
│  Por que está assim                  │
│  ● Pouca memória (8 GB em swap)      │
│  ● Docker usa o processador em 2º    │
│    plano há 7 min                    │
│  ● Indexação do Spotlight  temporário│
├──────────────────────────────────────┤
│  Quem mais usa   [Memória|Processad.]│
│  🟦 Google Chrome  ███████  6,1 GB  ›│
│  🐳 Docker         ████     4,0 GB  ›│
│  💬 Slack          ██       1,2 GB  ›│
│  …  Outros apps             2,3 GB   │
│  ⚙  macOS (sistema)         3,4 GB   │
├──────────────────────────────────────┤
│  Armazenamento                       │
│  ▓▓▓▓▓▓▓▓▓▓▓▓▓▓░░▒  38 GB livres     │
│  de 494 GB · enche em ~12 dias       │
│  Lixeira 12 GB · Downloads 30 GB …   │  ← M5
├──────────────────────────────────────┤
│  Monitor de Atividade · Armazenamento│
│  ⚙ Ajustes                    Sair   │
└──────────────────────────────────────┘
```

### 3.1 Verdict card (FR-12)

- Word in state color + shape icon, one reason sentence, relative time ("há 4 min").
- When not OK, at most **one** primary suggestion button, chosen by the top reason:
  memory/CPU → "Quit {app}"; storage → "See what is using the disk" (until M5 delivers FR-40, this opens
  System Settings › Storage); thermal →
  none (explain instead).
- Optional later: 30-min verdict sparkline (P2).

### 3.2 Why (FR-13)

Up to 3 reasons from the health model. Each: icon, one sentence, optional
"temporário" chip. Hidden when OK and replaced by "Nada pesando agora".

### 3.3 Top apps (FR-14, FR-15)

- Segmented control **Memória | Processador**. Default: whichever dimension is the
  top reason; Memory when OK.
- 5 rows: app icon (from the app bundle), name (truncate with tooltip), heat bar
  (relative to the top app), value:
  - Memory: "6,1 GB" (decimal GB, 1 decimal).
  - CPU: "Alto · 35%" — word (Baixo < 10%, Médio < 40%, Alto ≥ 40%) + % of the whole Mac.
- Row hover reveals **Sair** (FR-30). Chevron expands helper processes (FR-15).
- Rows "Outros apps", "macOS (sistema)", Breathbar itself and any deny-listed app
  (FR-32) show no **Sair**.
- Breathbar appears in the list like any other app — honesty over vanity.

### 3.4 Storage (FR-16, FR-17)

- Stacked bar: used / purgeable ("o macOS libera sozinho se precisar") / free.
- "38 GB livres de 494 GB", forecast line when the health model produces one.
- M5: category rows with size and "Mostrar no Finder"; a "Lugares que não consigo
  ver" row when Full Disk Access is missing, with a button that opens the right
  System Settings pane and a one-sentence explanation.

### 3.5 Footer (FR-18)

Links: Monitor de Atividade, Ajustes de Armazenamento. Buttons: Ajustes (gear),
Sair do Breathbar.

## 4. Settings window

A small separate window (gets a Dock icon only while open, like Pacebar):

- Exibição na barra de menus (modes A–D; metric for mode C)
- Tamanho do texto: Normal / Grande / Muito grande (root `rem` × 1.0 / 1.15 / 1.3)
- Idioma: Sistema / Português (Brasil) / English
- Notificações: on/off; muted apps list
- Abrir ao iniciar sessão
- Sobre: version, links, license

## 5. Onboarding (FR-64)

One screen on first launch: the three states with their icons, a sentence each,
"Abrir ao iniciar sessão" toggle, and a note that Breathbar sends nothing to the
internet.

## 6. Writing style

- Address the user as **você**; short sentences; everyday words: *memória,
  processador, disco*. Technical words (swap, RAM, CPU, purgeable) only inside an
  expandable "Detalhes".
- Every reason names a **cause** and, when possible, a **culprit**.
- Never alarmist, never blame the user, never promise performance gains.
- Numbers: `Intl.NumberFormat` / `Intl.RelativeTimeFormat`; pt-BR gives "6,1 GB",
  "há 4 min". Bytes are base-10 (Finder style).

## 7. Notifications (FR-50, FR-51)

Plain macOS notifications (title + body; no action buttons until FR-52). Strings
come from the shared locale catalog. Clicking a notification opens the panel.

| Event | Title (pt-BR) | Body (pt-BR) |
| --- | --- | --- |
| Storage `Low` | Disco quase cheio | Restam {available} livres. Veja o que está ocupando espaço. |
| Storage `Critical` | Disco cheio | Restam só {available}. O Mac pode travar e não consegue se atualizar. |
| Overall `Critical` (memory/thermal) | Seu Mac está sobrecarregado | {reason} |
| Runaway app | {app} está pesando | {app} usa o processador em segundo plano há {minutes} min. |

Settings offer a global on/off switch and a list of muted apps; each app row in the
panel's expanded view has "Não avisar sobre este app".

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
- Keys with placeholders: `"reason.memory.topApp": "{app} está usando {size} de memória"`.
- CI fails if a key is missing in any locale.
