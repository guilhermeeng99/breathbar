# Installing Breathbar on a Mac

[Back to the README](../README.md) · For [Windows](install-windows.md) and
[Linux](install-linux.md) there is a preview, with its own guides.

<a id="install"></a>
## Install with one line in Terminal

You need **macOS 14 Sonoma or later**, a Mac with **Apple silicon** (M1 or
later) and an **admin account**. On a standard account, add
`--dir ~/Applications` (below).

Open **Terminal**
(Applications › Utilities), paste this line and press Return:

```sh
curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash
```

Prefer to read it first (it is short)?

```sh
curl -fsSLO https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh
less install.sh
bash install.sh
```

The script:

- downloads the latest release and its `SHA256SUMS.txt` from GitHub;
- checks the SHA-256 and that the app is signed by the Breathbar project
  certificate, and installs nothing if either check fails;
- copies `Breathbar.app` to `/Applications`, makes sure it carries no
  quarantine attribute, and opens it;
- asks for no password and never runs anything as administrator.

On a standard (non-admin) account, install into your own Applications folder:

```sh
curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash -s -- --dir ~/Applications
```

**Why Terminal?** Breathbar is free, so it has no paid Apple developer account:
it is signed with the project's own certificate but **not notarized by Apple**
([why](architecture/decisions/0011-free-distribution-self-signed.md)). A
browser marks every download as "from the internet" (the quarantine
attribute). On macOS 27, opening a marked app that is not notarized makes macOS
say it was not opened and **move it to the Trash**, with no "Open Anyway"
button. A file the script downloads is not marked, so this does not happen. If
you prefer not to use the script, [install it by hand](#manual-install).

If the script stops, it says why in one line. The last row is a macOS message,
not the script's:

| Message | What to do |
| --- | --- |
| no release published yet | GitHub did not name a latest release. Try again in a few minutes. |
| Breathbar is running | Quit it (panel › Quit Breathbar) and run the command again. |
| cannot write to /Applications | Use an admin account, or add `--dir ~/Applications`. |
| checksum mismatch / not signed by the Breathbar project certificate | Nothing was installed. Try again later; if it repeats, [open an issue](https://github.com/guilhermeeng99/breathbar/issues). |
| a newer Breathbar is installed | You already have a newer version; nothing to do. |
| this copy of the installer is not configured yet | You have an old copy of the script. Download it again with the command above. |
| could not reach GitHub Releases / could not download … | Check your connection (and any proxy or VPN) and run the command again. |
| needs a Mac with Apple silicon / needs macOS 14 Sonoma or later | Breathbar does not run on this Mac. |
| … is not Breathbar …; move it away first | Another app is named `Breathbar.app` in that folder. Rename it or move it to the Trash, then run the command again. |
| could not move the old Breathbar.app aside (is it open?) | Quit Breathbar and run the command again; the old version was kept. |
| warning: could not remove the previous version at … | Breathbar was installed. Move the `.Breathbar.app.old` folder it names to the Trash yourself. |
| macOS: "Breathbar" Not Opened, and the app (or the DMG) is moved to the Trash | It was downloaded in a browser and opened while still marked as quarantined. You do not need to get it back from the Trash: run the one-line install above (or follow [Manual install](#manual-install) from step 1). |

<!-- Option C, Homebrew: uncommented by the agent once the owner creates the tap (SPEC-0023 §3.7, O-8).
Not before it is re-tested on macOS 27: Homebrew always marks cask downloads as
quarantined, so the un-notarized app may be moved to the Trash (SPEC-0023 §3.11).
**Option C — Homebrew.**

```sh
brew install --cask guilhermeeng99/tap/breathbar
```

Homebrew asks you to trust the tap once. To uninstall:
`brew uninstall --cask breathbar` (add `--zap` to remove settings and history too).
-->

<a id="manual-install"></a>
## Manual install (without the script)

This does by hand what the script does. Use the **zip**, not the DMG.

1. In Terminal, in an empty folder, download `Breathbar_X.Y.Z_aarch64.zip`
   and `SHA256SUMS.txt` from the
   [latest release](https://github.com/guilhermeeng99/breathbar/releases/latest)
   with `curl -fLO <link>` (copy each link from the release page). Chrome or
   Firefox also work. Avoid Safari: by default it unzips the download and
   deletes the zip, so step 2 has nothing to check. If that happened, delete
   what Safari extracted and download the zip again with `curl -fLO`.
2. In Terminal, in that folder, check the download; the zip's line must say
   `OK`:

   ```sh
   shasum -a 256 -c SHA256SUMS.txt --ignore-missing
   ```

3. Double-click the zip to extract it and move **Breathbar** to
   **Applications**. **Do not open it yet.**
4. Check that it is signed by the project certificate. This must print
   `signature OK` and no error; if it prints anything else, delete the app
   and stop:

   ```sh
   codesign --verify --strict --deep -R='identifier "io.github.guilhermeeng99.breathbar" and certificate root = H"837aebe81bc46485be5924fcbf434da4593345fa"' /Applications/Breathbar.app && echo 'signature OK'
   ```
5. Remove the quarantine attribute from Breathbar, then open it from
   Applications:

   ```sh
   xattr -dr com.apple.quarantine /Applications/Breathbar.app
   ```

   If macOS asks whether Terminal may modify apps (App Management), allow it.

Why step 5: Breathbar is signed but **not notarized**, because notarization
needs a paid Apple account and the project is free. Without this step, macOS 27
says Breathbar was not opened and moves it to the Trash. The command removes
the "downloaded from the internet" mark from this one app only; it is the same
thing the installer does. Run it only on a `Breathbar.app` whose checksum and
signature you checked.

**Do not** change "Allow applications from" in System Settings › Privacy &
Security, and do not turn off Gatekeeper (`spctl --master-disable`). That
lowers the protection for every app on your Mac, and Breathbar does not need
it.

On older macOS versions, System Settings › Privacy & Security may show an
**Open Anyway** button after a blocked open. Do not rely on it: macOS 27 shows
none for an app that is not notarized.

The release also has a DMG with the same app. If you use it, run
`xattr -d com.apple.quarantine Breathbar_X.Y.Z_aarch64.dmg` in its folder
**before** opening it (otherwise macOS 27 moves the DMG to the Trash), drag
Breathbar to Applications, eject, then do steps 4 and 5.

<a id="first-launch"></a>
## First launch

Breathbar has no Dock icon: look for it in the **menu bar**. Click the icon to
see what is slowing your Mac down; everything else is in **Settings**.

If macOS instead says "Breathbar" Not Opened and moves it to the Trash, it was
opened while still quarantined: see the last row of the table in
[Install](#install).

<a id="updates"></a>
## Updates

Breathbar downloads new versions by itself. When one is ready, click **Restart to
update** at the bottom of the panel. Updates show no Gatekeeper prompt and keep Full Disk Access, because every version is signed with the same
certificate and files Breathbar downloads itself are not quarantined. Checking
for updates is the only network call Breathbar makes (no telemetry).

Running the terminal install again also updates Breathbar (quit it first). If
macOS asks whether Terminal may modify apps (App Management), allow it.

<a id="verify"></a>
## Verify your download

Optional, for the careful. In the folder where you downloaded the zip (or DMG)
and `SHA256SUMS.txt` from the release:

```sh
shasum -a 256 -c SHA256SUMS.txt --ignore-missing
```

Each file you have must print `OK`. To check that the installed app is
intact and signed by the project certificate (use
`~/Applications/Breathbar.app` if you installed with `--dir ~/Applications`):

```sh
codesign --verify --strict --deep -R='identifier "io.github.guilhermeeng99.breathbar" and certificate root = H"837aebe81bc46485be5924fcbf434da4593345fa"' /Applications/Breathbar.app && echo 'signature OK'
```

It must print `signature OK` and no error. The hash
`837aebe81bc46485be5924fcbf434da4593345fa` is the SHA-1 of the project
certificate,
[`packaging/macos/breathbar-codesign.cer`](../packaging/macos/breathbar-codesign.cer).
`codesign -d -r- /Applications/Breathbar.app` only prints the requirement
stored in the signature (for information); it does not check it.

<a id="uninstall"></a>
## Uninstall

1. In the panel, open **Settings** and turn off **Open at login**. Then choose
   **Quit Breathbar** in the panel.
2. Drag `Breathbar.app` from `/Applications` (or `~/Applications` if you
   installed with `--dir ~/Applications`) to the Trash.
3. Optional, to remove settings and history too: in Finder choose
   **Go › Go to Folder**, and move each of these to the Trash if it exists:
   - `~/Library/Application Support/io.github.guilhermeeng99.breathbar`
   - `~/Library/Logs/io.github.guilhermeeng99.breathbar`
   - `~/Library/Caches/io.github.guilhermeeng99.breathbar`
   - `~/Library/WebKit/io.github.guilhermeeng99.breathbar`
   - `~/Library/LaunchAgents/io.github.guilhermeeng99.breathbar.plist`
     (only on Macs where the login-item fallback was used)
4. Optional: in **System Settings › Privacy & Security › Full Disk Access**,
   select Breathbar and press **−**. Its notification settings go away with the
   app.

Finder and the Trash, not a terminal command, so a slip can be undone.
