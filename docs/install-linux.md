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

## 1. Download and check

In the commands, write the version in the name of your file in place of `X.Y.Z-preview.N`,
for example `1.0.1-preview.3`.

Download your package and `SHA256SUMS.txt` into the same folder. The
[website](https://guilhermeeng99.github.io/breathbar/#install-linux) has the packages and, under "All
files and checksums", the page on GitHub with everything. Right-click an
empty place in that folder, choose **Open in Terminal** ("Abrir no terminal"; or open a
terminal and go there with `cd`), and run:

```sh
LC_ALL=C sha256sum -c SHA256SUMS.txt --ignore-missing
```

The line of your package must say `OK`. (`LC_ALL=C` keeps the answer in English; without it
a system in Portuguese says `SUCESSO`.) **If it does not, delete the file and
[tell us](https://github.com/guilhermeeng99/breathbar/issues).** Do not open it.

## 2. Install

Write the version of your file in place of `X.Y.Z-preview.N`.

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
```

Then start it, now and whenever you want to open it again, with:

```sh
setsid -f ~/Applications/Breathbar.AppImage > /dev/null 2>&1
```

Started like this, it stays open when you close the terminal. If nothing opens, run
`~/Applications/Breathbar.AppImage` alone and read what it says. If FUSE is missing, start it
with one word more:

```sh
setsid -f ~/Applications/Breathbar.AppImage --appimage-extract-and-run > /dev/null 2>&1
```

"Open at login" cannot add that word, so it does nothing on such a computer.

### The icon and "Open at login"

The first time, the panel opens by itself. Later, look for the icon in the bar with the
clock, and click it to open the panel (on GNOME, also on Ubuntu, double-click it, or click it
and choose **Open Breathbar**, "Abrir o Breathbar").
**GNOME** needs the
[AppIndicator extension](https://extensions.gnome.org/extension/615/appindicator-support/)
to show such icons; Ubuntu has it. Without an icon, opening Breathbar once more shows the
panel.

To open it with your session, turn on **Open at login** ("Abrir ao iniciar sessão") in the
Settings of Breathbar. Breathbar never turns it on by itself.

## Update

A preview does not update itself. Quit Breathbar (right-click its icon, **Quit Breathbar**,
"Sair do Breathbar"; without an icon, open the panel and use the power button at its bottom
right), download the new preview and check it as above. Then:

- `.deb`: install the new one with the same command.
- AppImage: put the new file in place of the old one, **under the same name**, and make it
  executable too:

  ```sh
  mv Breathbar_X.Y.Z-preview.N_amd64.AppImage ~/Applications/Breathbar.AppImage
  chmod +x ~/Applications/Breathbar.AppImage
  ```

  With another name, "Open at login" shows off and the old file still starts.

## Good to know

- Breathbar sends nothing to anybody.
- Plain i3 and sway do not read autostart files, so "Open at login" does nothing there.
- **If the panel is empty** (some NVIDIA drivers): quit Breathbar first, because a second
  start only shows the panel of the first. Right-click its icon, or run `pkill -x breathbar`.
  Then start it like this; with the AppImage, write its path in place of `breathbar`:

  ```sh
  WEBKIT_DISABLE_DMABUF_RENDERER=1 setsid -f breathbar > /dev/null 2>&1
  ```

  "Open at login" starts it without this, and the panel is empty again: leave it off, and
  [tell us](https://github.com/guilhermeeng99/breathbar/issues) which graphics card you have.
- The AppImage has its own copy of WebKitGTK, the part that draws the panel. It gets
  security fixes only with a new preview; the `.deb` uses the copy of your system.

## The log

If something is wrong, the log helps us. This opens its folder:

```sh
xdg-open ~/.local/share/io.github.guilhermeeng99.breathbar/logs
```

**Read `Breathbar.log` before you send it**: everybody can open what you send. Then drag the
file into the field "Log" of the
[bug form](https://github.com/guilhermeeng99/breathbar/issues/new?template=bug_report.yml).

## Remove

1. Turn **Open at login** off in the Settings of Breathbar, and quit it.
2. `.deb`: `sudo apt remove breathbar`. AppImage: delete the file.
3. To remove your settings and the log too, delete the folder
   `io.github.guilhermeeng99.breathbar` in `~/.local/share` and in `~/.cache`.
