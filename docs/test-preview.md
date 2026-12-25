# Testing a preview on Windows or Linux

Breathbar for Windows and Linux is not released yet. Nobody on the project has a
Windows or Linux computer, so everything on this page is still unproven. There is
nothing to install today; the first preview comes with
[SPEC-0035](specs/SPEC-0035-windows-linux-packages.md), which also writes the short list
for any friend (its §3.8).

## For a careful tester

One box for each criterion that only a real computer can prove. The number at the end
is the criterion in its spec. Each port pull request writes its own boxes here.

### Windows

Breathbar's GB for disks is 1,000,000,000 bytes, as on a Mac. Windows also writes "GB"
but counts 1,073,741,824, so 100 GB here is 93 GB there. That is not an error.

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
- [ ] **What a look costs.** Start Breathbar and leave the panel closed for 11 minutes. The
      log has one line `processes: median refresh … ms`: 50 or less. Send that line; it holds
      only numbers. (0032 AC-18)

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
- [ ] **What a look costs.** As on GNOME: the line `processes: median refresh … ms` says 50 or
      less after 11 minutes with the panel closed. (0032 AC-18)
