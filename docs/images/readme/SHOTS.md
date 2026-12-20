# README screenshots: shot list (SPEC-0023 §3.6)

Every shot is the **owner's** (O-2 in the [owner checklist](../../owner-checklist.md)):
all of them come from the clean test environment (O-1), so no personal app,
file or menu bar icon shows. Review each image for personal data before
committing it.

**No Gatekeeper shots (SPEC-0023 §3.11, 2026-12-20).** The earlier list had
three: the blocked dialog, System Settings with **Open Anyway**, and the last
confirmation. They cannot be taken on macOS 27: an un-notarized app
downloaded in a browser is moved to the Trash when opened, and System
Settings shows no Open Anyway button, so only the dialog exists. The README no
longer has a step that needs them (the terminal installer leads; the manual
path removes the quarantine with `xattr` before the first open). The files
`gatekeeper-*.png` and their README lines are gone.

Install from O-3a (the terminal installer, no quarantine) before taking these
shots, then reset O-1 when they are done.

## How to capture

- PNG, on a Retina display. Window shots: Cmd-Shift-4, then Space, then click
  the window (no Screen Recording permission needed).
- Downscale: `sips -Z 1600 <file>.png`. Each file must be **≤ 400 KB**
  (`scripts/check-readme.sh`); if one is larger, crop it.
- `-en` / `-pt-BR` = the system language at capture time (System Settings ›
  General › Language & Region; log out and in after changing it).
- Write down the macOS version.

## Files and alt text

The README lines already exist inside HTML comments; the owner's PR adds the
files and removes the comment markers around them. `scripts/check-readme.sh`
then checks that each file exists, is referenced and has alt text.

| File | What to capture | Alt text (en / pt-BR) |
| --- | --- | --- |
| `panel-light-en.png`, `panel-light-pt-BR.png` | The open panel, light appearance | The Breathbar panel in light mode: the verdict, its reasons, the apps using the most memory and the storage summary / O painel do Breathbar no modo claro: o veredito, os motivos, os apps que mais usam memória e o resumo do armazenamento |
| `panel-dark-en.png`, `panel-dark-pt-BR.png` | The open panel, dark appearance | The Breathbar panel in dark mode / O painel do Breathbar no modo escuro |
| `menubar-levels.png` | One strip, no text: the glyph at the three levels (`BREATHBAR_GLYPH_PREVIEW=ok`, `strained`, `critical`, see the SPEC-0006 owner checks) | The menu bar icon in its three levels: all good, under strain and critical, each with its own shape / O ícone da barra de menus nos três níveis: tudo certo, pesado e crítico, cada um com sua forma |

Optional, if they help a reader (not required by any AC): the installer's
terminal output ending with "Breathbar X.Y.Z is installed"
(`install-terminal-{en,pt-BR}.png`) and the welcome window
(`welcome-{en,pt-BR}.png`). An optional shot needs a README line with alt text
in the same PR, or `check-readme.sh` fails ("not referenced").
