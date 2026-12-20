# README screenshots: shot list (SPEC-0023 §3.6)

Every shot is the **owner's** (O-2 in the [owner checklist](../../owner-checklist.md)):
the Gatekeeper ones need a quarantined copy and a click on **Open Anyway**, and
all of them come from the clean test environment (O-1), so no personal app,
file or menu bar icon shows. Review each image for personal data before
committing it.

**Where the quarantined copy comes from.** O-2 runs after O-3a, from a reset
O-1 (no Breathbar installed). Download the v1.0.0-rc.1 **draft's** DMG in a
browser while signed in to GitHub (inside O-1, or on another Mac and send it
by AirDrop): only a browser or AirDrop download gets `com.apple.quarantine`.
A DMG built locally (`bun tauri build`) or fetched with `gh release download`
or `curl` has no quarantine attribute (SPEC-0023 §3.2 fact 2), so opening it
shows no blocked dialog. Check with `xattr -p com.apple.quarantine <dmg>`
before starting. Reset O-1 again when the shots are done.

## How to capture

- PNG, on a Retina display. Window shots: Cmd-Shift-4, then Space, then click
  the window (no Screen Recording permission needed).
- Downscale: `sips -Z 1600 <file>.png`. Each file must be **≤ 400 KB**
  (`scripts/check-readme.sh`); if one is larger, crop it.
- `-en` / `-pt-BR` = the system language at capture time (System Settings ›
  General › Language & Region; log out and in after changing it).
- Write down the macOS version: add it to the alt text if the labels differ from
  the README text, and fix the README text to match the shot (AC-3).

## Files and alt text

The README lines already exist inside HTML comments; the owner's PR adds the
files and removes the comment markers around them. `scripts/check-readme.sh`
then checks that each file exists, is referenced and has alt text.

| File | What to capture | Alt text (en / pt-BR) |
| --- | --- | --- |
| `gatekeeper-1-blocked-en.png`, `gatekeeper-1-blocked-pt-BR.png` | The dialog after the first open of a DMG-installed Breathbar | macOS dialog saying it cannot verify Breathbar, with the Done button highlighted / Aviso do macOS dizendo que não consegue verificar o Breathbar, com o botão OK destacado |
| `gatekeeper-2-open-anyway-en.png`, `gatekeeper-2-open-anyway-pt-BR.png` | System Settings › Privacy & Security, scrolled to Security, with **Open Anyway** | System Settings, Privacy & Security, with the Open Anyway button next to "Breathbar was blocked" / Ajustes do Sistema, Privacidade e Segurança, com o botão Abrir Mesmo Assim ao lado de "O Breathbar foi bloqueado" |
| `gatekeeper-3-confirm-en.png`, `gatekeeper-3-confirm-pt-BR.png` | The last dialog, after password or Touch ID | Final dialog asking to open Breathbar, with the Open Anyway button highlighted / Último aviso perguntando se quer abrir o Breathbar, com o botão Abrir Mesmo Assim destacado |
| `panel-light-en.png`, `panel-light-pt-BR.png` | The open panel, light appearance | The Breathbar panel in light mode: the verdict, its reasons, the apps using the most memory and the storage summary / O painel do Breathbar no modo claro: o veredito, os motivos, os apps que mais usam memória e o resumo do armazenamento |
| `panel-dark-en.png`, `panel-dark-pt-BR.png` | The open panel, dark appearance | The Breathbar panel in dark mode / O painel do Breathbar no modo escuro |
| `menubar-levels.png` | One strip, no text: the glyph at the three levels (`BREATHBAR_GLYPH_PREVIEW=ok`, `strained`, `critical`, see the SPEC-0006 owner checks) | The menu bar icon in its three levels: all good, under strain and critical, each with its own shape / O ícone da barra de menus nos três níveis: tudo certo, pesado e crítico, cada um com sua forma |

The button and pane names in both READMEs (en: **Done**, **Move to Trash**,
**Open Anyway**; pt-BR: **OK**, **Mover para o Lixo**, **Abrir Mesmo Assim**)
and the "was blocked" sentence were written before the shots exist: correct
them from the screenshots (AC-3).
