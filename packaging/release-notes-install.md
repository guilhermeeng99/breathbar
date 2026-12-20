## Install

Requires macOS 14 Sonoma or later on Apple silicon.

- **Download:** the `.dmg` file below, drag Breathbar to
  Applications. The **first** launch needs **Open Anyway** once (System
  Settings › Privacy & Security): see
  [First launch](https://github.com/guilhermeeng99/breathbar/blob/main/README.md#first-launch).
  Updates install themselves and need no such step.
- **Terminal:** one line, checks the checksum and the signature, no Open
  Anyway step:
  `curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash`
  ([details](https://github.com/guilhermeeng99/breathbar/blob/main/README.md#install)).

**Verify** (optional): in the download folder,
`shasum -a 256 -c SHA256SUMS.txt --ignore-missing`; for the installed app,
`codesign -d -r- /Applications/Breathbar.app` shows the certificate SHA-1 below
([how](https://github.com/guilhermeeng99/breathbar/blob/main/README.md#verify)).

**Em português:** baixe o DMG e arraste para Aplicativos; na primeira vez,
Ajustes do Sistema › Privacidade e Segurança › **Abrir Mesmo Assim** (ou use a
linha do Terminal acima). Passo a passo em
[README.pt-BR.md](https://github.com/guilhermeeng99/breathbar/blob/main/README.pt-BR.md#install)
e [Primeira abertura](https://github.com/guilhermeeng99/breathbar/blob/main/README.pt-BR.md#first-launch).
