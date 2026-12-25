# Installing the Breathbar preview on Linux

[Back to the documentation](README.md)

**This is a preview.** Nobody on the project has a Linux computer: the packages were built
and started on GitHub's computers only. You need an **x86_64** computer (Intel or AMD) with
**glibc 2.35 or later**: Ubuntu 22.04, Mint 21, Debian 12, Fedora 36, or newer. `ldd
--version` tells yours. Breathbar for the Mac has its [own guide](install.md).

| Your system | Package |
| --- | --- |
| Ubuntu, Mint, Debian | the `.deb` |
| Fedora, Arch and others | the AppImage |

`X.Y.Z-preview.N` below is the version of the preview you downloaded.

## 1. Download and check

From the page of the preview on
[GitHub Releases](https://github.com/guilhermeeng99/breathbar/releases), download your
package and `SHA256SUMS.txt` into the same folder. In a terminal, in that folder:

```sh
sha256sum -c SHA256SUMS.txt --ignore-missing
```

The line of your package must say `OK`. **If it does not, delete the file and
[tell us](https://github.com/guilhermeeng99/breathbar/issues).** Do not open it.

## 2. Install

### The `.deb`

```sh
sudo apt install ./Breathbar_X.Y.Z-preview.N_amd64.deb
```

Only this step asks for your password; Breathbar never does. Then open **Breathbar** from
the list of programs.

### The AppImage

Give it a name that stays the same, and make it executable:

```sh
mkdir -p ~/Applications
mv Breathbar_X.Y.Z-preview.N_amd64.AppImage ~/Applications/Breathbar.AppImage
chmod +x ~/Applications/Breathbar.AppImage
~/Applications/Breathbar.AppImage
```

If it says that FUSE is missing, start it like this:

```sh
~/Applications/Breathbar.AppImage --appimage-extract-and-run
```

"Open at login" cannot add those words, so it does nothing on such a computer.

### The icon and "Open at login"

The first time, the panel opens by itself. Later, look for the icon in the bar with the
clock, and click it to open the panel.
**GNOME** needs the
[AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/)
to show such icons; Ubuntu has it. Without an icon, opening Breathbar once more shows the
panel.

To open it with your session, turn on **Open at login** in the Settings of Breathbar.
Breathbar never turns it on by itself.

## Update

A preview does not update itself. Quit Breathbar, download the new preview and check it as
above. Then:

- `.deb`: install the new one with the same command.
- AppImage: replace the file **under the same name**. With another name, "Open at login"
  shows off and the old file still starts.

## Good to know

- Breathbar sends nothing to anybody.
- Plain i3 and sway do not read autostart files, so "Open at login" does nothing there.
- If the window is empty (some NVIDIA drivers), start it with
  `WEBKIT_DISABLE_DMABUF_RENDERER=1`:

  ```sh
  WEBKIT_DISABLE_DMABUF_RENDERER=1 breathbar   # or the path of the AppImage
  ```
- The AppImage has its own copy of WebKitGTK, the part that draws the panel. It gets
  security fixes only with a new preview; the `.deb` uses the copy of your system.

## The log

If something is wrong, the log helps us:

```text
~/.local/share/io.github.guilhermeeng99.breathbar/logs/Breathbar.log
```

**Read it before you send it.** Then use the
[bug form](https://github.com/guilhermeeng99/breathbar/issues/new?template=bug_report.yml).

## Remove

1. Turn **Open at login** off in the Settings of Breathbar, and quit it.
2. `.deb`: `sudo apt remove breathbar`. AppImage: delete the file.
3. To remove your settings and the log too, delete the folder
   `io.github.guilhermeeng99.breathbar` in `~/.local/share` and in `~/.cache`.
