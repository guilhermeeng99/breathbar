# Changelog

All notable user-facing changes. Format based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.0.2] - 2026-12-26

### Changed
- Memory turns red only when macOS itself reports memory pressure. Until now, a
  short burst of data moved from memory to disk was enough, so "10 GB / 16 GB"
  could be red on a Mac that was fine. Such a burst is now amber, and it says "Your
  Mac is using the disk as extra memory" instead of "Not enough memory". It also no
  longer sends the "Your Mac is overloaded" notification (SPEC-0029).
- The Memory and Processor cards say why their number is not green, in one line. It
  adds "It's easing now." when the problem is over and the colour is about to follow.

### Fixed
- Quitting an app of which only tools are running (for example Xcode's `git`,
  started from a terminal while Xcode is closed) now lists the processes that will
  end, instead of saying that the app will ask about unsaved work.
- Command-line programs that live inside an app bundle, such as Homebrew's Python
  run from a terminal, can now be quit. The first try says that there is no app to
  answer; quitting again lists the processes that will end, and force quit is
  offered if they keep running.
- Quitting ends only the processes that the confirmation listed. One that started
  while the confirmation was open could be ended too.
- The quit confirmation closes when the app leaves the list, and the second click of
  a double click no longer confirms it.
- An app you are using is no longer reported as busy "in the background" when it
  was started from a terminal and has its own window, such as the Android emulator.
- The processor warning about a busy background app no longer goes away and comes
  back because of a single quieter moment.
- The notification about a busy background app names known macOS tasks in plain
  words ("Photos analysing the library") instead of the process name.
- With the lid closed, Breathbar stays paused while macOS does its own maintenance.
- When allowing the Downloads folder fails, the message says that the change was
  not saved, instead of "Couldn't open System Settings".
- With automatic update checks off, a failed check no longer promises to try again
  later.
- Installer: a version that does not exist, or a failed download, is reported as
  such on macOS 27 instead of ending in an unrelated error.

## [1.0.1] - 2026-12-22

### Changed
- New app icon (SPEC-0027): the menu bar's ring with a breath wave, on green,
  instead of the placeholder "B".

## [1.0.0] - 2026-12-21

> **Note (2026-12-24):** this section also keeps steps made before the first
> public release that a later entry of the same version undid. Version 1.0.0
> does **not** have: the welcome window; the visible verdict word, sentence and
> "Por que está assim" list, with their buttons; the Memória/Processador
> switch; the storage bar, forecast line, Detalhes, "Gerenciar armazenamento",
> "Mostrar todas" and the sentence for each category; the DMG with "Open
> Anyway" as the way to install. "Removed" and "Changed" say what replaced them.

### Removed
- The welcome window on first launch (SPEC-0026, owner decision): Breathbar
  now just appears in the menu bar. Launch at login, language and every other
  option are in Settings. Settings files from earlier versions keep working.

### Changed
- New look (SPEC-0025): the panel's sections are rounded cards, with the main
  number large and less text around it; memory and processor have their own
  cards, storage lists its largest folders the same way with an "Others" row
  that makes the list add up to the used space (no disk bar, forecast or
  details), the verdict card is gone (the menu bar icon shows the level; VoiceOver
  still reads it); the footer is a row of icon buttons.
  Settings is now a sidebar with pages (General, Menu bar, Notifications,
  Storage, Updates, About), segmented controls and switches. The onboarding
  window uses the same style.
- Install guide (SPEC-0023): the READMEs and the release notes now lead with
  the one-line terminal installer. Why: Breathbar is free, so it is signed but
  not notarized by Apple, and on macOS 27 an app like that downloaded in a
  browser is moved to the Trash when opened, with no "Open Anyway" button. The
  installer's download is not quarantined, so it opens normally. A manual
  alternative remains: download the zip, check it, and run
  `xattr -dr com.apple.quarantine /Applications/Breathbar.app` before the first
  open. Never turn off Gatekeeper. Updates are unchanged: they install with no
  prompt.

### Added
- Releases (SPEC-0021, SPEC-0024): each version is published on GitHub
  Releases as a zip and a DMG with `SHA256SUMS.txt`, signed with the project's
  own certificate (`packaging/macos/breathbar-codesign.cer`, SHA-1
  `837aebe81bc46485be5924fcbf434da4593345fa`) and not notarized by Apple.
  Every version uses the same certificate, so updates keep Full Disk Access
  and launch at login.
- In-app updates (SPEC-0022): once a day Breathbar asks GitHub whether there
  is a new version, downloads it in the background and checks its signature;
  the panel then shows "Versão X pronta." with **Reiniciar para atualizar**.
  Nothing about you or your Mac is sent. Ajustes gains "Atualizações" with an
  on/off switch (on by default), **Procurar agora** and the current status.
- What takes up the most space (SPEC-0020): the storage section lists the
  biggest places (Downloads, Xcode, temporary app files, developer tool
  downloads, Time Machine copies, …) with their size and one plain sentence
  each, three at first and "Mostrar todas" for the rest. **Mostrar no
  Finder** shows the folder in Finder (only places Breathbar may look at;
  nothing is moved or deleted). Under the list: "Verificado há 3 h" and
  **Verificar de novo**. "Ver o que ocupa o disco" in the verdict now leads
  to this list.
- Install guide (SPEC-0023): the READMEs (English and Português) explain how
  to install Breathbar from the DMG, the one-time **Open Anyway** step, updates,
  how to verify a download and how to uninstall. A short terminal installer,
  `scripts/install.sh`, checks the download's SHA-256 and that it is signed by
  the project certificate before copying it to Applications; it never asks for
  a password and never closes a running app. Available from v1.0.0.
- Launch at login and onboarding (SPEC-0016): a first-launch window explains
  the three states, promises that nothing leaves your Mac, offers "Abrir ao
  iniciar sessão" (off by default) and the language, and "Começar" opens the
  panel under the icon. Ajustes gains the same switch, which follows what
  macOS says (with a button to Login Items when macOS needs your approval), and
  a "Sobre" group with the version and a link to the source code.
- Notifications (SPEC-0015): Breathbar tells you, rarely and silently, when
  the disk is almost full or full, when your Mac has been overloaded for 2
  minutes, or when an app has been using the processor in the background for
  5 minutes. At most 3 a day, never while the panel is open, never for short
  spikes or recovery; a click opens the panel. Ajustes has a "Notificações"
  group (on by default) with the muted apps, and every app in "Quem mais usa"
  can be expanded to tick "Não avisar sobre este app".
- Places I can't see (SPEC-0019): when macOS hides places like the Trash, Mail
  or iPhone backups, the storage section shows one quiet row, "Lugares que não
  consigo ver (N)". Opening it explains why, that it is optional, and how to
  give Breathbar Full Disk Access (**Abrir Ajustes**, then **Reabrir o
  Breathbar**). Breathbar never asks on its own: no prompt, no notification.
  New in Ajustes › Armazenamento: "Medir a pasta Downloads" (macOS asks once,
  right after you turn it on; also **Permitir** in the row) and "Procurar
  pastas node_modules nos projetos", both off by default.
- Display modes C and D (SPEC-0017): in Ajustes, "Ícone e um número" shows one
  number next to the icon — memory pressure, processor or free disk, your
  choice — and "Texto compacto" shows `CPU 12% · Mem 40% · 210 GB`. Numbers
  keep a steady width, and a number turns amber or red only when its own part
  of the Mac is not OK, in colours readable on light and dark menu bars. A note
  under "Texto compacto" explains what to do if the notch hides the icon.
- Quit and force quit (SPEC-0014): an app in "Quem mais usa" can be closed
  from the panel. Hover a row for **Sair**, or expand it (every app row now has
  a chevron) for **Sair do {app}**; after a short confirmation the app closes
  the normal way, so it can still ask to save. If it is still open about 5
  seconds later, **Forçar saída…** asks once more and says unsaved work is
  lost. When memory or the processor is the problem, the verdict card offers
  "Sair do {app}" for the app behind it. Finder, Dock, Breathbar and macOS's
  own parts can never be closed this way.
- Category scanner (SPEC-0018, no UI yet): once a day in the background, and
  on request, Breathbar measures app caches, Xcode, package caches, Docker,
  Trash, Downloads, iPhone backups, Mail and Messages attachments (and, if you
  opt in later, `node_modules` folders) and counts local Time Machine
  snapshots. It reads only folder metadata, never follows links or enters other
  volumes, and never touches a place that could show a privacy prompt
  (Desktop, Documents, iCloud, Photos, Downloads without your consent, Apple
  media caches); places it cannot see without Full Disk Access are reported,
  not hidden. Results are kept in a small file with sizes only, no paths.
- Settings window (SPEC-0013): "Ajustes" in the panel (or Cmd-,) opens a small
  window to choose the menu bar display (icon only, or icon plus a word when
  something is heavy), the text size (Normal / Grande / Muito grande) and the
  language (Sistema / Português (Brasil) / English). Changes apply at once to
  the menu bar, the panel and the window, and are kept across launches.
  Breathbar shows a Dock icon only while the window is open.
- Storage summary (SPEC-0012): the panel's Armazenamento section shows a bar of
  used space, space macOS frees on its own and free space, Finder's free number
  ("38 GB livres de 494 GB") with the disk-full forecast when there is one, the
  real free space when that is what makes the disk full ("3,0 GB realmente
  livres" with a short explanation), a "Disco quase cheio" / "Disco cheio" chip,
  and a Detalhes legend. "Gerenciar armazenamento" and the footer's "Ajustes de
  Armazenamento" open System Settings › Storage; "Monitor de Atividade" opens
  Activity Monitor.
- Top apps (SPEC-0011): the panel's "Quem mais usa" section lists the five apps
  using the most memory or processor, each with its own icon, a bar and one
  plain value ("6,1 GB", "Alto · 45%"), then "Outros apps" and "macOS
  (sistema)". The Memória/Processador switch starts on whatever the verdict is
  about, the list stays still while your pointer or keyboard is in it, and an
  app with helper processes expands to show them (up to 10). Icons are read
  only when the panel asks for them.
- Verdict and reasons (SPEC-0010): the top of the panel now says why the Mac
  feels the way it does. Next to the big word comes one plain sentence ("Falta
  memória: o Mac está usando o disco como memória extra.") and how long it has
  been like this ("há 4 min"); when the disk is the problem, a button opens
  System Settings › Storage. "Por que está assim" lists up to three causes, each
  with a shape for its severity and the app behind it ("Docker usa o processador
  em segundo plano há 7 min"), marks passing system work as "temporário", and
  says "Nada pesando agora" when all is well. VoiceOver hears a level change at
  most once a minute.
- Panel shell (SPEC-0009): the panel now shows how the Mac is doing in one big
  word ("Pesado", "Critical"…), updated every 2 seconds while it is open and
  never while it is closed. It says "Reading your Mac's data…" for the first
  second after launch, always reopens at the top, scrolls its body when it
  reaches 80% of the screen while the footer (Quit Breathbar) stays put, and
  follows light/dark, Increase contrast and Reduce motion. Groundwork for the
  verdict, top apps and storage sections that follow in M3.
- Health engine (SPEC-0007): the menu bar icon now follows the full health model
  instead of a single reading. Memory pressure must last a minute (30 s when
  critical), heavy swapping and swap growth count, a busy processor counts after
  2 minutes, and an app burning a whole core in the background for 5 minutes is
  named ("Docker is using the processor in the background"). A problem clears
  only after 3 calm minutes, so the icon no longer flickers, and the disk level
  has its own margins (back to OK at 30 GB). The tooltip names who is behind the
  problem, including "macOS (system)" and known temporary work such as Spotlight
  indexing ("Spotlight indexing (temporary)").
- Disk forecast (SPEC-0008): Breathbar remembers how much disk space was free
  once a day (in a small file on this Mac only) and, when the disk is filling up
  fast enough to be full within two weeks, the tooltip says so: "Disk: 38 GB free
  — full in ~8 days". It needs about a week of use before it can say anything.
- Menu bar status (SPEC-0006): the icon now shows how the Mac is doing. It stays
  the usual monochrome glyph when all is well, turns into an amber half-filled
  ring when the Mac is under strain and a red disc with an exclamation mark when
  it is critical, with a small disk badge when the disk is low. Hovering shows
  up to four lines in plain words (the reason, the app using the most memory,
  free disk space), and VoiceOver reads the same verdict. Breathbar and its panel now always use the same language.
- Process snapshot (SPEC-0005): Breathbar now knows which apps use the Mac's
  memory and CPU, measured the way Activity Monitor does, with helper processes
  grouped into the app you know. Commands started from a terminal or code editor
  (`node`, `cargo`, …) get their own row instead of blaming the terminal. Nothing
  new is shown yet; the menu bar tooltip uses it from SPEC-0006.
- Sampler (SPEC-0004): Breathbar now reads memory pressure, the memory breakdown,
  swap, total CPU, thermal state, Low Power Mode, uptime and disk space in the
  background, cheaply and without admin rights. It pauses while the Mac sleeps.
  Nothing new is shown yet; the menu bar uses these numbers from SPEC-0006.
- Log lines now carry millisecond UTC timestamps.
- Project documentation: vision, requirements, health model, UX spec,
  architecture, ADRs, roadmap and development process.
- Menu bar item and panel (SPEC-0002): Breathbar lives only in the menu bar; its
  icon opens a small panel under it (also over full-screen apps), which closes
  on a click outside, Esc or another click. Opening the app again from Finder
  shows the panel. The panel has a Quit button.
- Project scaffold (SPEC-0001): Tauri 2 + React + TypeScript app that builds and
  shows a placeholder window in Portuguese or English. No user-facing features yet.
- ADR-0011: free distribution (self-signed, not notarized); no public release
  before v1.0.0.

### Fixed
- The welcome window no longer cuts off **Começar** (Get started) at the
  bottom: the button sits in its own footer and the window is a little
  taller, at every text size (SPEC-0016).
- While the folders are being checked, the storage section says "Verificando
  as pastas…" once instead of twice, and no longer shows a "Verificar agora"
  that does nothing until the check ends (SPEC-0020).
