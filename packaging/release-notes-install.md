## Install

Requires macOS 14 Sonoma or later on Apple silicon.

- **Recommended, one line in Terminal:** checks the checksum and the
  signature, then installs and opens Breathbar:
  `curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash`
  ([details](https://github.com/guilhermeeng99/breathbar/blob/main/docs/install.md#install)).
- **Manual:** Breathbar is not notarized (the project is free), so on macOS 27
  an app downloaded in a browser is moved to the Trash when opened. Download
  the `.zip` below (not the DMG) with `curl -fLO` (Safari deletes the zip
  when it unzips it), check it, move Breathbar to Applications and
  run `xattr -dr com.apple.quarantine /Applications/Breathbar.app` **before**
  the first open
  ([steps](https://github.com/guilhermeeng99/breathbar/blob/main/docs/install.md#manual-install)).
  Never turn off Gatekeeper.
- Updates download themselves; click **Restart to update** in the panel.

**Verify** (optional): in the download folder,
`shasum -a 256 -c SHA256SUMS.txt --ignore-missing`; for the installed app,
`codesign --verify --strict --deep -R='…'` with the certificate SHA-1 below
must print `signature OK`
([exact command](https://github.com/guilhermeeng99/breathbar/blob/main/docs/install.md#verify)).

**Em português:** instale com a linha do Terminal acima. Para baixar à mão, use
o `.zip` e rode o comando `xattr` acima antes de abrir o app pela primeira vez.
Passo a passo em
[install.pt-BR.md](https://github.com/guilhermeeng99/breathbar/blob/main/docs/install.pt-BR.md#install)
e [Instalar à mão](https://github.com/guilhermeeng99/breathbar/blob/main/docs/install.pt-BR.md#manual-install).
