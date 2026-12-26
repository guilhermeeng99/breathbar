# Testing a preview on Windows or Linux

Breathbar for Windows and Linux is a preview. Nobody on the project has a Windows or Linux
computer, so everything on this page is still unproven: thank you for trying it. Get it
from the website, for [Windows](https://guilhermeeng99.github.io/breathbar/#install-windows) or
[Linux](https://guilhermeeng99.github.io/breathbar/#install-linux). You need no knowledge of the
project.

- [Installing on Windows](install-windows.md)
- [Installing on Linux](install-linux.md)

## For any friend

About 20 minutes, then a few days of normal use. Write down what you see, also when it is
fine. A step that does not work is a good result: note it and go on.

- [ ] **1. Your computer.** Note the system and its version, the preview number and, on
      Linux, the desktop (GNOME, KDE, …) and whether the session is X11 or Wayland.
- [ ] **2. Install.** Check the file and install it with the guide alone, without asking
      us. Copy each warning word for word, and note where the guide was not clear.
- [ ] **3. The icon.** Find it near the clock (on Windows, perhaps behind the arrow). Point
      at it, then click it (on GNOME, double-click): the panel opens next to it.
- [ ] **4. The numbers.** Compare the memory with Task Manager or the system monitor, and
      the free disk space with File Explorer or Files. Note both numbers of each pair.
      Windows counts 1 GB as 1,024 MB and Breathbar as 1,000 MB, so 100 GB here is 93 GB
      there. That is expected.
- [ ] **5. Quit and scan.** Quit a program that has nothing unsaved. Then scan the storage
      and open one of the folders it shows.
- [ ] **6. Settings.** Change the language and the text size. Note odd words, and names of
      pages of Windows that are not the names you see there.
- [ ] **7. Start with the computer.** Turn on "Start with Windows" or "Open at login", sign
      out and in: the icon is there and no window opened.
- [ ] **8. Windows only.** Turn Breathbar off in Task Manager › Startup apps. The Settings of
      Breathbar now show a note and a button, and the button opens the right page.
- [ ] **9. Notifications.** In the next days, did one appear? With sound? Did a click on it
      open the panel?
- [ ] **10. Sleep.** Let the computer sleep for 10 minutes. No notification arrives at once
      after it wakes.
- [ ] **11. Its own weight.** After an hour with the panel closed, note the memory and the CPU
      of Breathbar in Task Manager or the system monitor.
- [ ] **12. Remove it** with the guide, but first copy `Breathbar.log` to another folder: you
      send it at the end. Breathbar is gone from the list of programs that start with the
      computer.

Then send your notes and the log with the
[bug form](https://github.com/guilhermeeng99/breathbar/issues/new?template=bug_report.yml),
also if nothing went wrong. **Read the log before you send it**, and drag the file
`Breathbar.log` into the form: its text is too long to paste. The guide says where it is. The
form needs a GitHub account, which is free. Without one, give your notes and the log to the
person who told you about the preview.

## For a careful tester

One box for each criterion that only a real computer can prove. The number at the end
is the criterion in its spec. Each port pull request writes its own boxes here.

### Windows

Breathbar's GB for disks is 1,000,000,000 bytes, as on a Mac. Windows also writes "GB"
but counts 1,073,741,824, so 100 GB here is 93 GB there. That is not an error.

The panel shows the five apps that use the most. If the app of a test is not there, close
others, or give it something large to open.

- [ ] **Numbers.** Open Task Manager › Performance beside Breathbar's panel. Memory: "In
      use" agrees within 5%. Processor: start something heavy that lasts (a video
      conversion), wait 20 seconds: both agree within 10 points. Disk: File Explorer ›
      This PC › right-click the drive › Properties: the free **bytes** divided by
      1,000,000,000 agree within 1%. (0031 AC-11)
- [ ] **Sleep.** Let the computer sleep for 10 minutes and wake it. The log has one line
      with "resumed" for it. No colour change and no notification comes from the sleep.
      (0031 AC-12)
- [ ] **Too little memory.** Open browser tabs until the computer feels slow: the icon turns
      amber or red. In a day of normal use it stays calm. Send the log lines with
      "calibration": they hold only numbers. (0031 AC-13)
- [ ] **Lock screen.** Keep a program that works hard in front (a video conversion), lock the
      computer with Windows+L for 10 minutes and sign in again. No notification says that it
      used the processor in the background. (0031 §3.8)
- [ ] **Names of system tasks.** While Windows installs an update, scans for viruses or
      makes a backup, look in Task Manager › Details for `TiWorker.exe`,
      `TrustedInstaller.exe`, `MoUsoCoreWorker.exe`, `SetupHost.exe`, `CompatTelRunner.exe`,
      `defrag.exe`, `wbengine.exe` and `OneDrive.exe`. Tell which ones you saw.
      (0031 §3.9)
- [ ] **Apps and names.** Open a browser with several tabs, a code editor, a chat app and an
      app from the Microsoft Store. Each has **one** row in the Memory card, with the name you
      know it by and its icon. Then open Command Prompt and run
      `powershell -Command "$x = 'a' * 500MB; Read-Host"`, which takes about 1 GB until you
      press Enter: "powershell" has a row of its own, not inside the terminal's. Write down
      every row whose name or icon is wrong or missing, and every app with two rows.
      (0032 AC-14)
- [ ] **Memory of an app.** In Task Manager › Details, right-click a column title › Select
      columns › "Memory (active private working set)". Open an app in Breathbar's panel and
      choose three of its processes that are not busy: the numbers agree within 10%. Minimised
      apps from the Store may show 0 there and more here. Try Windows 10 and 11. (0032 AC-14)
- [ ] **What a look costs.** Start Breathbar and leave the panel closed for 11 minutes. The
      log has one line `processes: median refresh … ms`: 50 or less. Send that line; it holds
      only numbers. (0032 AC-18)
- [ ] **Closing asks first.** Draw something in Paint and do not save it. (Notepad also asks,
      but the one of Windows 11 keeps the text without asking.) In Breathbar's panel open the
      row of Paint and choose "Close". The confirmation says that its windows will close, and
      then Paint asks about the drawing. Cancel in Paint: it stays open with the drawing.
      After 5 seconds the row says that it is still running and offers "End task…". Choose
      it, read the second question and cancel. (0032 AC-15)
- [ ] **Apps near the clock.** Do the same with an app that stays near the clock when its
      window closes, such as Discord, Telegram or Steam. Its window goes, and the row then
      offers "End task…". Only the second confirmation ends the app: no process of it is
      left in Task Manager. Its icon near the clock can stay until the pointer moves over it.
      (0032 AC-15)
- [ ] **A game and its starter.** Start a game from GOG Galaxy, or from another starter that
      keeps its games below its own folder. As soon as you have pressed Play, before the
      window of the game is there, close the starter from Breathbar's panel. When the game
      is on screen, choose "End task…" in the row of the starter and confirm, within two
      minutes. The starter ends and the game keeps running. (0032 AC-10)
- [ ] **No window, no question.** Run the `powershell` line of the box "Apps and names" and
      close that row. The title is "End powershell?", the button is red, one process is
      listed, and the text says that it happens at once. Confirm: it ends, and the window of
      Command Prompt stays. (0032 AC-15)
- [ ] **Programs of the administrator.** Right-click a large app › Run as administrator. It
      has no row of its own. (0032 AC-15)
- [ ] **One of two.** With Outlook and Word: open a Word attachment from a mail, then close
      Outlook from Breathbar. Word stays open with the document. (0032 AC-15)
- [ ] **Clicks.** Click the Breathbar icon near the clock (it may be behind the arrow `^`):
      the panel opens beside the taskbar, near the icon. Click it again: it closes and does
      not blink. Click it twice quickly: it ends open. Then open it and close it with Esc, with
      a click on the desktop, and with Alt+F4: each time the icon stays. The right button
      only opens the menu. If you can, repeat with the taskbar on another side or hidden
      automatically, with a second screen, and with Settings › Accessibility › Text size at
      150%: the panel is whole, with no scroll bar at its side. Try Windows 10 and 11.
      (0033 AC-11)
- [ ] **Icon.** You can read the icon on the taskbar. In Settings › Personalization › Colors
      change between Light and Dark: within a minute the icon changes too, without a new
      start. If you know Narrator: it reads the state ("Breathbar", then for example "All
      good") on the icon. (0033 AC-12)
- [ ] **Only once.** With Breathbar open, start it again from the Start menu: the panel of
      the first one opens. With its Settings open, the same brings Settings to the front.
      Task Manager › Details shows one `breathbar.exe`. (0033 AC-15)
- [ ] **Quiet.** Quit Breathbar and leave the computer alone for 12 minutes while
      `powershell -ExecutionPolicy Bypass -File scripts\measure-idle.ps1` runs from a copy
      of the project. Send all of what it prints; then once more with `opened` at the end.
      It prints no name of you, your computer or your files. (0033 AC-16)
- [ ] **Storage rows.** Wait for the first scan (the Storage card stops saying that it is
      checking). Compare the rows with Settings › System › Storage, or with the Properties
      of each folder. Compare **bytes**: Windows writes "GB" but counts 1,024 MB in one, so
      its number is about 7% lower. Write down which rows are there, above all Recycle Bin and
      System update files, with something in the bin. Try it with a normal user, not an
      administrator, if you can. With Docker Desktop or WSL running, download something large
      in it and check again: its row grows, and agrees with the Properties of its `.vhdx`
      file. (0034 AC-13)
- [ ] **Show in File Explorer.** Use the button of every row. The right folder opens with the
      item selected, in front, and the panel closes; Recycle Bin opens as the bin itself.
      (0034 AC-13)
- [ ] **The two buttons below.** Task Manager opens, also when Windows asks for permission
      first, and Storage opens in Settings. Both are in front. (0034 AC-13)
- [ ] **A quiet scan.** Copy the line of the log `scan: … done in … ms, cpu … ms` of the first
      scan. Meanwhile the computer stays as fast as before. (0034 AC-14)
- [ ] **OneDrive downloads nothing.** Only with OneDrive "files on demand". Choose a folder with
      files that have the cloud symbol, and one more folder named `node_modules` that is only
      in the cloud. Turn on `node_modules` in Breathbar's settings and check again. After the
      scan every file and folder still has the cloud symbol, and OneDrive shows no new
      download. (0034 AC-15)
- [ ] Do steps 2, 7, 8, 9, 10 and 12 above on Windows 11. In step 7 the value `Breathbar`
      in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` is the installed program,
      in quotes, with `--login`; in step 9 the sender is "Breathbar" with its icon and there
      is no sound; after step 12 the value is gone. (SPEC-0035 AC-13)
- [ ] Install a second preview over the first, with "Do not uninstall": "Start with Windows"
      is still on, and Breathbar shows the new version. (SPEC-0035 AC-13)
- [ ] With Windows in Portuguese, compare "Configurações › Aplicativos › Inicialização" and
      "Configurações › Sistema › Notificações" with the names on the screen. They should be
      the same. (SPEC-0035 AC-13)
- [ ] Give the link of a preview to somebody new to the project and say nothing else. They
      install it with the guide alone. (SPEC-0035 AC-15)

### Linux, GNOME

- [ ] **Numbers.** Open the system monitor beside Breathbar's panel. Memory agrees within
      5%, and the processor within 10 points after 20 seconds of something heavy. Disk:
      the "Avail" of `df -B1 ~` divided by 1,000,000,000 agrees within 1%. (0031 AC-11)
- [ ] **Sleep.** Suspend for 10 minutes and wake it. The log has one line with "resumed" for
      it. No colour change and no notification comes from the sleep. (0031 AC-12)
- [ ] **Too little memory.** Open browser tabs until the computer feels slow: the icon turns
      amber or red. In a day of normal use it stays calm. Send the log lines with
      "calibration": they hold only numbers. (0031 AC-13)
- [ ] **App in front, Wayland.** Let an app keep one processor core busy for 10 minutes,
      first in front, then minimised. Breathbar never says that it uses the processor "in
      the background". The log says once that the app in front is not known. (0031 AC-14)
- [ ] **Names of system tasks.** During an update, `ps -e -o comm` shows some of: `apt`,
      `apt-get`, `dpkg`, `unattended-upgr`, `dnf`, `dnf5`, `rpm-ostree`, `pacman`, `zypper`.
      At other times: `updatedb.plocat`, `updatedb.mlocat`, `mandb`, `fstrim`, `dkms`,
      `restic`, `borg`, `duplicity`, `timeshift`. Tell which ones you saw. (0031 §3.9)
- [ ] **Apps and names.** Open Firefox with several tabs, a Flatpak app, and a Snap or an
      AppImage. Each has **one** row in the Memory card, with the name and icon of its menu
      entry. Run `python3 -c "x = b'a' * 10**9; input()"` in a terminal, which takes about
      1 GB until you press Enter: it has a row of its own, not inside the terminal's. On
      Ubuntu open Files from the dock: it has a row too. Write down every row whose name or
      icon is wrong or missing, and every app with two rows. (0032 AC-16)
- [ ] **Opened by another app.** Click a link in a chat app (Slack, Discord, Telegram) and
      open a document from Files. The browser and the office program have rows of their own,
      not inside the chat app or Files. Do the same from a Flatpak or Snap app. Quit nothing:
      the rows are the test. (0032 AC-16)
- [ ] **Games.** Start a game from Steam, Lutris, Heroic, Bottles or Prism Launcher, one for
      Windows if you can, and close the launcher's window so that only its icon stays. The
      game has a row of its own, beside that of the launcher. If the confirmation of the
      launcher's row lists processes, the game is not among them; cancel it. Write down the
      name of the game's row. Do it with one launcher that is a Flatpak too. (0032 AC-16)
- [ ] **A closed terminal.** Run `tmux` in a terminal, close the window, open a new one. If the
      confirmation of the terminal's row lists processes, `tmux` is not among them; cancel
      it. (0032 AC-16)
- [ ] **Programs in Python.** With two or more icons near the clock that are Python programs
      (Blueman, Ulauncher, Mint's update manager): each one that is in the Memory card has a
      row with its own name. No row is called "python3". (0032 AC-16)
- [ ] **What a look costs.** Start Breathbar and leave the panel closed for 11 minutes. The
      log has one line `processes: median refresh … ms`: 50 or less. Send that line; it holds
      only numbers. (0032 AC-18)
- [ ] **Closing asks first.** Start LibreOffice with `SAL_USE_VCLPLUGIN=gen libreoffice --writer`
      (this makes it an X11 window, also in a Wayland session), write a line and do not save.
      In Breathbar's panel open its row and choose "Quit". The confirmation says that its
      windows will close, and then LibreOffice asks about the text. Cancel there: it stays
      open with the text. (0032 AC-17)
- [ ] **A Wayland window.** In a Wayland session (`echo $XDG_SESSION_TYPE` prints it) open
      Firefox from the dock with an empty page. The confirmation of its row lists its
      processes and says that unsaved work may be lost. Confirm: Firefox ends.
      (0032 AC-17)
- [ ] **With icons.** Ubuntu has them; other GNOMEs need the extension "AppIndicator and
      KStatusNotifierItem Support". One click on the icon opens a menu whose first line
      opens the panel; a double click opens the panel, near the top bar. You can read the
      icon on the bar. (0033 AC-13)
- [ ] **Without icons.** Turn that extension off and start Breathbar: a normal window opens,
      and its first line says that there is no tray icon. It stays when you click elsewhere,
      and closes with Esc or its close button. `breathbar --login` in a terminal opens
      nothing (quit Breathbar before with Ctrl+Q). Turn the extension on again while
      Breathbar runs and open it once more: now it is the panel without a frame.
      (0033 AC-14)
- [ ] **Without icons, size and Wayland.** With that extension off and the window open, change
      the scale in Settings › Displays from 100 % to 200 % and back: the window keeps its
      shape and no text is cut. In a Wayland session, quit it and run
      `GDK_BACKEND=wayland breathbar`: the window has a title bar with a close button.
      (0033 AC-14)
- [ ] **Only once.** With Breathbar open, start it again: the panel of the first one opens,
      or its Settings if they are open. `pgrep -c breathbar` prints 1. (0033 AC-15)
- [ ] **Quiet.** Quit Breathbar and leave the computer alone for 12 minutes while
      `scripts/measure-idle-linux.sh` runs from a copy of the project. Send all of what it
      prints; then once more with `opened` at the end. It prints no name of you, your
      computer or your files. (0033 AC-16)
- [ ] **Storage rows.** Wait for the first scan. Compare the rows with Disk Usage Analyzer, or
      with `du -s --block-size=1 <folder>`. Write down which rows are there, above all system
      update files, system logs, and Flatpak and Snap apps. With Docker installed, "Places I
      can't see" lists its folder. (0034 AC-13)
- [ ] **Show in file manager.** Use the button of every row. The right folder opens with the
      item selected and the panel closes; Trash opens as the trash itself, from the package
      and from the AppImage. On Wayland, tell whether the window comes to the front.
      (0034 AC-13)
- [ ] **The two buttons below.** The system monitor and Disk Usage Analyzer open. Without one of
      them installed, its button is not there after Breathbar starts again. From the AppImage,
      quit Breathbar while they are open: they go on working. (0034 AC-13)
- [ ] **A quiet scan.** Copy the line of the log `scan: … done in … ms, cpu … ms` of the first
      scan. Meanwhile the computer stays as fast as before. (0034 AC-14)
- [ ] Do steps 2, 7, 9 and 12 above with the `.deb`, then again with the AppImage. After
      step 7 `~/.config/autostart/io.github.guilhermeeng99.breathbar.desktop` names the
      program you installed; after step 12 the file is gone. In step 9 note the icon and
      whether there was a sound. (SPEC-0035 AC-14)
- [ ] Start the AppImage as the guide says and close the terminal: the icon stays, also a
      minute later. (SPEC-0035 AC-14)
- [ ] Only with an NVIDIA card: write down whether the panel is empty, and if it is, whether
      the way in the guide helps. (SPEC-0035 AC-14)
- [ ] With the AppImage and "Open at login" on, delete the AppImage without turning the switch
      off, then sign out and in: no message appears. (SPEC-0035 AC-14)
- [ ] Give the link of a preview to somebody new to the project and say nothing else. They
      install it with the guide alone. (SPEC-0035 AC-15)

### Linux, KDE

- [ ] **Numbers, sleep, memory.** The first three boxes of GNOME, here too.
      (0031 AC-11, AC-12, AC-13)
- [ ] **App in front, X11.** Choose the X11 session when you log in (without one, use another
      desktop that has it, such as Cinnamon or Xfce). Let an app keep one processor core
      busy in front for 10 minutes: Breathbar does not say "in the background". Minimise
      it and work in another app: about 6 minutes later it does. (0031 AC-14)
- [ ] **Apps and names.** Open Firefox with several tabs, a Flatpak app, a Snap or an AppImage,
      and Konsole with a tab that runs `python3 -c "x = b'a' * 10**9; input()"`, which takes
      about 1 GB until you press Enter. Each app has **one** row in the Memory card, with the
      name and icon of its menu entry, and Python has a row of its own, not inside Konsole's.
      Write down every row whose name or icon is wrong or missing, and every app with two rows.
      (0032 AC-16)
- [ ] **Opened by another app, games, a closed terminal, Python.** The four boxes of GNOME,
      here with Dolphin and Konsole. (0032 AC-16)
- [ ] **The terminal in Dolphin.** Press F4 in Dolphin and run the `python3` line from above in
      the panel that opens. Python has a row of its own, not inside Dolphin's. Quit nothing.
      (0032 AC-16)
- [ ] **What a look costs.** As on GNOME: the line `processes: median refresh … ms` says 50 or
      less after 11 minutes with the panel closed. (0032 AC-18)
- [ ] **Closing asks first.** As for GNOME, with `QT_QPA_PLATFORM=xcb kate` and a line that is
      not saved: Kate asks. (0032 AC-17)
- [ ] **A Wayland window.** As for GNOME, with Kate from the menu and nothing unsaved.
      (0032 AC-17)
- [ ] **Clicks.** One click on the icon opens the panel near the bar, one more closes it,
      and it does not blink. A click elsewhere and Esc close it too. The right button only
      opens the menu. The icon is readable on a light and on a dark bar. The same test counts
      on Cinnamon (Linux Mint): say which one you used. (0033 AC-13)
- [ ] **Only once** and **Quiet**: the same two boxes as for GNOME. (0033 AC-15, AC-16)
- [ ] **Storage rows, Show in file manager, a quiet scan.** The boxes of GNOME, here with
      Filelight and Dolphin. (0034 AC-13, AC-14)
- [ ] **The two buttons below.** Plasma's System Monitor and Filelight open, also when the tools
      of GNOME are installed too. (0034 AC-13)
- [ ] Do steps 2, 7, 9 and 12 above with the `.deb` or the AppImage, then again with the other
      one where the system takes both. In step 9 note the icon and whether there was a sound.
      (SPEC-0035 AC-14)
- [ ] Turn Breathbar off in System Settings › Autostart. The switch "Open at login" in
      Breathbar shows off; turn it on again and it starts at the next login. (SPEC-0035 AC-14)
