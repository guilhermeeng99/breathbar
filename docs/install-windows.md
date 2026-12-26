# Installing the Breathbar preview on Windows

[Back to the documentation](README.md)

**This is a preview.** Nobody on the project has a Windows computer: the package was
built and started on GitHub's computers only. You need **Windows 10 22H2 or Windows 11**
on an **Intel or AMD** processor. Breathbar for the Mac has its [own guide](install.md).

## 1. Download and check

In the commands, write the version in the name of your file in place of `X.Y.Z-preview.N`,
for example `1.0.1-preview.3`.

Download two files into the same folder: `Breathbar_X.Y.Z-preview.N_x64-setup.exe` and
`SHA256SUMS.txt`. The [website](https://guilhermeeng99.github.io/breathbar/#install-windows) has the
installer and, under "All files and checksums", the page on GitHub with both. The browser may
ask whether to keep the installer; the next part says why.

Right-click an empty place in that folder, choose **Open in Terminal** ("Abrir no Terminal";
on Windows 10, hold Shift and choose **Open PowerShell window here**, "Abrir janela do
PowerShell aqui") and run:

```powershell
Get-FileHash .\Breathbar_X.Y.Z-preview.N_x64-setup.exe
```

Compare the long code with the line of the same file in `SHA256SUMS.txt`. Capital
letters do not matter. **If it differs, delete the file and
[tell us](https://github.com/guilhermeeng99/breathbar/issues).** Do not open it.

## 2. Windows does not know Breathbar

Breathbar is free and has no paid certificate, so Windows cannot say who made it.

- **"Windows protected your PC"**: choose **More info** ("Mais informações"), then **Run
  anyway** ("Executar assim mesmo"), but only if the file came from our page and the code
  matched. It can come back with every version.
- If **Smart App Control** is on (Windows 11), Windows blocks Breathbar, and there is no
  way to allow just one app. We do not ask you to turn it off.
  [Tell us](https://github.com/guilhermeeng99/breathbar/issues) that it stopped you: that
  helps us decide about a certificate.
- On a computer of a company or a school, its own rules may block Breathbar. We have no
  way around that, and you should not look for one.

## 3. Install

Run the installer. It asks for **no administrator password** and installs only for you,
in `%LOCALAPPDATA%\Breathbar`. If your computer does not have WebView2, the part of
Windows that draws the panel, the installer gets it from Microsoft.

The first time, the panel opens by itself. Later, look for the icon **near the clock**,
perhaps behind the small arrow. Point at it to read the details, click it to open the
panel.

To open it with Windows, turn on **Start with Windows** ("Iniciar com o Windows") in the
Settings of Breathbar. Breathbar never turns it on by itself.

## Update

A preview does not update itself. Quit Breathbar (right-click its icon, **Quit Breathbar**,
"Sair do Breathbar"), download the new preview, check it as above and run the installer.
When it asks what to do with the version you have, choose **Do not uninstall** ("Não
desinstalar"). The other choice, which is selected at first, works too, but it turns "Start
with Windows" off.

## Good to know

- Breathbar sends nothing to anybody. Microsoft's WebView2, which draws the panel, sends
  Microsoft its own required diagnostic data.
- Notifications appear only when Windows allows them: Settings › System ›
  Notifications ("Configurações › Sistema › Notificações").
- Windows counts 1 GB as 1,024 MB and Breathbar as 1,000 MB, so 100 GB in Breathbar are
  93 GB in Windows.

## The log

If something is wrong, the log helps us. Paste this address in File Explorer; it is the
folder of the log:

```text
%LOCALAPPDATA%\io.github.guilhermeeng99.breathbar\logs
```

**Read `Breathbar.log` before you send it**: everybody can open what you send. Then drag the
file into the field "Log" of the
[bug form](https://github.com/guilhermeeng99/breathbar/issues/new?template=bug_report.yml).

## Remove

Open Settings › Apps › Installed apps ("Configurações › Aplicativos › Aplicativos
instalados"; Windows 10: Apps & features, "Aplicativos e recursos"), find Breathbar and
choose Uninstall. It also takes Breathbar out of the programs that start with Windows.

**Delete the application data** ("Remover dados do programa") removes your settings and the
log too: the folder `io.github.guilhermeeng99.breathbar` in `%APPDATA%` and in
`%LOCALAPPDATA%`.
