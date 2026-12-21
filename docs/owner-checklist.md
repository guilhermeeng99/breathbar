# Owner checklist

Things only the project owner can do or decide. They were collected while the
roadmap was built autonomously. Each item names the spec or question it
unblocks. Tick them off in a PR (or tell the agent and it will).

## Start here — path to v1.0.0

Every spec is implemented and merged (2026-12-20); Breathbar is
feature-complete for v1.0. What is left is below, in this order. Each step
links to its detailed section; the boxes live there, not here.

1. **Signing identity** (SPEC-0024): **done 2026-12-20** (SHA-1
   `837aebe81bc46485be5924fcbf434da4593345fa`, expires 2036-12-17). The agent
   committed the certificate and set `CERT_SHA1` and the README "verify" lines.
   Backup done (AC-12): p12 + password in the private Google Drive folder
   Projetos/Breathbar; the local folder is in the Trash. AC-10 (launch from
   `/Applications`) done 2026-12-20: SPEC-0024 is Done.
   → [SPEC-0024](#spec-0024-about-5-minutes)
2. **Updater key** (SPEC-0021): **done 2026-12-20** (key number
   `99FFF3C4B8AFBF6C`). The `signing` environment has the `main` and `v*`
   policies and the two updater secrets; the agent committed
   `plugins.updater.pubkey` and pinned its key number (SPEC-0021 AC-10).
   Backup: private Google Drive folder "Projetos/Breathbar/Chave de
   atualização (updater)" holds the key, the password, the `.pub` and a
   README (sizes checked); the local folder is in the Trash.
   → [SPEC-0021](#spec-0021-about-10-minutes)
3. **Confirm the release job layout**: **confirmed 2026-12-20** (keep the
   split jobs). SPEC-0021 was amended during
   implementation to split the release into `build` → `sign` → `updater-sign`
   → `release` jobs, so no install or build runs where the signing identity
   is ([SPEC-0021 §3.13](specs/SPEC-0021-release-workflow.md#313-amendment-job-layout-and-scripts-as-implemented-2026-12-20),
   [releasing §3](process/releasing.md#3-what-ci-does-githubworkflowsreleaseyml)).
4. **Checks on your Mac**, spec by spec, on builds signed with step 1's
   identity (`scripts/sign-local.sh`). Also remove the stale "Media & Apple
   Music" grant (SPEC-0018 section). → [Checks on your Mac](#checks-on-your-mac)
   **Partly done 2026-12-20** (signed release bundle in `/Applications`,
   [devlog](devlog/2026-12-20-owner-mac-check.md)). That run covered, without
   ticking any box below whose exact steps it did not follow: SPEC-0002 tray
   icon and panel basics (icon in the menu bar, panel opens from it);
   SPEC-0016 onboarding shown on first launch and done; SPEC-0020 a scan on
   the real home (26.5 s, no TCC prompt); SPEC-0017 modes A/B/C applied live
   and mode D hid the item behind the notch/overflow. It also found two UI
   bugs, fixed in the next PR: "Get started" clipped in onboarding (SPEC-0016
   AC-19) and "Checking folders…" shown twice (SPEC-0020). Re-check both on
   the next signed build.
5. **First rc tag**, never published: **done 2026-12-20**. Bump PR #44; the
   agent pushed `v0.1.0-rc.1` at your request; the draft (6 assets, checksums,
   signature and updater key verified) is **kept as a draft**; you tested its
   install on 2026-12-20 (SPEC-0023 §3.11) (SPEC-0021 AC-11, [runbook](process/releasing.md)).
   → [SPEC-0021](#spec-0021-about-10-minutes)
6. **Before publishing v1.0.0**: SPEC-0023's O-1, O-3a (`1.0.0-rc.1`), O-2,
   O-5 ✓, O-6 ✓ (SPEC-0022 AC-15), O-7. O-7 needs only the **pre-publish**
   ACs (requirements sweep, 2026-12-21). → [M6 — first public release](#m6--first-public-release)
7. **Publish v1.0.0** (O-3), then O-4 (follow the README on a clean Mac), O-8
   (Homebrew decision) and O-9 (uninstall); O-5b after v1.0.1. These are the
   **after publishing** ACs (SPEC-0021 AC-13, SPEC-0022 AC-16, SPEC-0023
   AC-11…AC-13, AC-15); they do not block O-7.
   → [M6 — first public release](#m6--first-public-release)

The open decisions (icon, Homebrew, …) are under [Decisions](#decisions).

## Checks on your Mac

### SPEC-0022 (M6 in-app updater), about 45 minutes

The agent ran the unit, mock-server and Vitest tests, AC-9, and (after
SPEC-0024's identity was created, 2026-12-20) AC-12/AC-13 with
`scripts/updater-e2e.sh`; the owner ran AC-15. Those runs use a throwaway
minisign key and a server on `127.0.0.1`; only AC-16 (after v1.0.1) uses the
real endpoint.

- [x] **AC-14:** the updater key, done in the
      [SPEC-0021 section](#spec-0021-about-10-minutes) below (its AC-10) on
      2026-12-20; the pubkey is committed and `EXPECTED_KEYNUM` pins
      `99FFF3C4B8AFBF6C`. Backup complete in the Drive folder (2026-12-20).
- [x] **AC-12 / AC-13 (needs the signing identity):** from the repository
      root, `scripts/updater-e2e.sh`. About 5 minutes: two signed debug builds,
      then the old 0.0.0 bundle (in a temp folder, never `/Applications`)
      checks 60 s after launch, downloads, installs itself and relaunches as
      0.0.1. The script ends with `PASS: AC-12/AC-13 (agent mode)`, the RSS
      line and `check-signature.sh` output. Note: the relaunch goes through
      LaunchServices, which does not pass the script's `--env` overrides, so
      0.0.1 runs for a few seconds with your real settings and history files
      (read, not rewritten unless they change); the script stops it before
      the scanner's 120 s launch delay. If a system prompt (App Management,
      password) appears, do not answer it in this mode: note it; it belongs to
      AC-15. Done by the agent 2026-12-20: `PASS: AC-12/AC-13 (agent mode)`
      (RSS idle 91.3 MB → Ready 109.0 MB, 13.2 MB package).
- [x] **AC-15 (before v1.0.0 is published; M6 exit criteria 2 and 3):** Move
      any `/Applications/Breathbar.app` away, then run
      `scripts/updater-e2e.sh --owner` and follow its prompts. No browser,
      DMG or `xattr`: the script copies the old 0.0.0 into `/Applications`
      itself, as the terminal installer does (no quarantine, SPEC-0023
      §3.11), checks its signature and opens it with your real data. You:
      grant Full Disk Access (System Settings › Privacy & Security › Full
      Disk Access, Breathbar on; you authenticate), check the storage
      section shows no hidden places, quit, press Enter. The script
      relaunches it; within about a minute click **Reiniciar para
      atualizar** in the panel footer, then quit 0.0.1 and reopen it from
      Finder, press Enter and answer whether any Gatekeeper prompt appeared.
      The script prints `PASS`/`FAIL` for: 0.0.1 installed, no quarantine,
      signature, same DR, Full Disk Access kept (read from the app's log),
      no Gatekeeper prompt. Note any App Management or password prompt during
      the swap. Then move `/Applications/Breathbar.app` to the Trash and
      remove its Full Disk Access entry (the script prints these steps; it
      does neither). The agent runs this only if you are present and ask it
      to; then it sets `BREATHBAR_E2E_AUTOCONTINUE_FILE` and you tell it when
      each step is done and the Gatekeeper y/n. You still do every System
      Settings click and authentication yourself. Done 2026-12-20: all six
      checks PASS, no Gatekeeper, App Management or password prompt.
- [ ] **On screen (any debug run of AC-12/AC-15):** the footer row reads
      "Versão 0.0.1 pronta." with a blue **Reiniciar para atualizar** above
      the links; Ajustes › Atualizações shows the switch (on), its hint,
      **Procurar agora**, and the status line. In a plain
      `bun tauri build --debug` app the status line reads "Atualizações
      desligadas nesta versão de desenvolvimento.".
- [ ] **AC-16 (after v1.0.1 is public; after publishing, does not block O-7):** a v1.0.0 installed with the README
      updates through the real endpoint; v1.0.1 opens with no Gatekeeper
      prompt and keeps Full Disk Access. (Listed again as O-5b in the M6
      sequence; one tick covers both.)
- [ ] **Decision (non-blocking):** should the onboarding mention the daily
      update check? Its current sentence stays true (SPEC-0022 §3.10).

### SPEC-0002, about 5 minutes

- [ ] **Light mode** (and a tinted menu bar if you use one): the glyph is
      readable (AC-2).
- [ ] **Reopen from the system:** double-click `Breathbar.app` in Finder while it
      runs, then open it from Spotlight. Both show the panel (AC-6).
- [ ] **Second desktop:** add one in Mission Control, switch to it and click the
      icon. The panel opens there (AC-8).
- [ ] **VoiceOver** (Cmd-F5): the icon reads "Breathbar"; inside the panel, the
      heading and the button are read (AC-13).
- [ ] **Web Inspector:** in a `bun tauri build --debug` app, right-click →
      Inspect Element.
      - The Console shows no red errors.
      - Network → the document → the `Content-Security-Policy` header matches
        SPEC-0001 §3.5 (AC-19, and SPEC-0001 AC-6/AC-7).
- [ ] **Hidden icon:** crowd the menu bar (notched MacBook) or hide the icon
      with a menu bar manager, then open Breathbar from Finder: the panel
      shows at the top-right of the screen under the pointer, without an
      arrow (AC-11).
- [ ] **Optional, external display:** the panel opens under the icon on it (AC-9).

### SPEC-0003 (CI), about 2 minutes

- [ ] **AC-10, Dependabot page:** on GitHub, Insights › Dependency graph ›
      Dependabot lists the three ecosystems (bun, cargo, github_actions). The
      agent cannot read this page (the API needs
      the `admin:repo_hook` scope). The other half of AC-10 (Dependabot's first
      PR passes CI) is an agent re-check once a PR exists. Note: Dependabot
      *alerts* are disabled for the repository; turning them on is your call
      and not part of AC-10.

### SPEC-0004, about 15 minutes

Build the debug app (`bun tauri build --debug`), open
`src-tauri/target/debug/bundle/macos/Breathbar.app`, and keep the log open:
`tail -f ~/Library/Logs/io.github.guilhermeeng99.breathbar/Breathbar.log`.
Log times are UTC.

- [ ] **Activity Monitor › Memory** next to a `sampler: sample` line: the pressure
      colour matches `pressure=` (green Normal, yellow Warn, red Critical);
      "Memory Used", "Wired Memory", "Compressed" and "Swap Used" match within
      ± 5%. Finder › Macintosh HD › Get Info "Available" matches `available=`
      within 1 GB. Keep both screenshots (AC-5).
- [ ] **App Nap:** Activity Monitor › CPU, add the "App Nap" column; note what it
      shows for Breathbar with the panel closed ("No" is a finding, not a
      failure) (AC-8).
- [ ] **Sleep and wake, twice:** Apple menu › Sleep, wait 1 minute, wake. The log
      shows `sampler: paused (will sleep)`, no `sampler: ran` line until
      `sampler: resumed (did wake)`, then a `sampler: ran [Fast,DiskFree,DiskAvailable…] on=Due`
      within 2 s (AC-9).
- [ ] **Low Power Mode:** turn it on in System Settings › Battery, then off. Each
      time, within 1 s: `sampler: ran [Fast] on=SystemChanged` (or `on=Due`) and a
      `sampler: sample` line with `low_power=true`, then `false` (AC-10).
- [ ] **Panel close cadence:** open the panel with the icon, wait 10 s, close it
      with a click outside. While open, `sampler: ran` lines come every 2 s; after
      closing, every 5 s again (AC-6, the closing half).

### SPEC-0005, about 10 minutes

From `src-tauri/`, with Activity Monitor open on **Memory**, View › All Processes.

- [ ] **Per-process memory:** run
      `cargo test --release -- --ignored dump_footprints --nocapture` (prints
      `FP <pid> <bytes>`). For the 5 largest processes you own, the "Memory" column
      matches the dump within ± 10% (AC-8).
- [ ] **One browser as a whole:** run
      `cargo test --release -- --ignored dump_snapshot --nocapture` (prints `ROW`
      lines: key, name, own row, bytes, CPU, pids). Add up the browser's processes in
      Activity Monitor; the sum matches its `ROW` bytes within ± 10% (AC-8).
- [ ] **AC-13, long-run memory on the release app (about 35 minutes), or
      decide to accept the debug run.** The agent ran it on a debug bundle with
      temp data at the forced 5 s cadence (365 refreshes in 30.3 min; median
      24 → 25 MiB, growth 1 MiB < 5 MB; SPEC-0005 §7) but the AC names the
      release build, whose data overrides are compiled out. To run it as
      written: quit the installed Breathbar, then
      `open -n --env BREATHBAR_FORCE_LEVEL=strained /Applications/Breathbar.app`,
      keep the Mac awake (`caffeinate -i -w <pid>`), keep the panel closed, and
      take `top -l 121 -s 5 -pid <pid> -stats pid,cpu,mem` at minute 5 and at
      minute 20 (drop the first sample of each). Pass: median `mem` grows
      < 5 MB. It uses your real settings and history and may post real
      notifications. **Or** tell the agent to amend AC-13 to accept the debug
      bundle run.

### SPEC-0006, about 15 minutes

Build the debug app (`bun tauri build --debug`). `APP` below is
`src-tauri/target/debug/bundle/macos/Breathbar.app`; quit each run from the
panel's Quit button before the next one.

- [ ] **Glyphs on a light and on a tinted / Liquid Glass menu bar:** run
      `open -n --env BREATHBAR_GLYPH_PREVIEW=<value> "$APP"` for each of `ok`,
      `ok-disk`, `strained`, `strained-disk`, `critical`, `critical-disk`. Each
      glyph is recognisable and the three levels differ by shape alone (try
      Accessibility › Display › Color Filters › Grayscale) (AC-17; the
      screenshots also close AC-13's glyph-preview step). The agent
      could only check the amber glyph on this Mac's dark, transparent bar.
- [ ] **Placeholder glyphs (Q2):** the shapes in `src-tauri/icons/source/tray/`
      are acceptable for now, or tell the agent what to change.
- [ ] **Tooltip:** hover the icon after launching with
      `open -n "$APP" --args -AppleLanguages "(pt-BR, en-US)"` and again with
      `"(en-US)"`. The tooltip shows the lines of the latest `tray: apply` line in
      the log, in that language (AC-14). Is the native tooltip enough (Q6)?
- [ ] **VoiceOver** (Cmd-F5) on the icon reads e.g. "Breathbar: Under strain —
      disk almost full" in the launch language (AC-18).
- [ ] **Finder:** Macintosh HD › Get Info › Available, rounded down, equals the
      tooltip's disk number (AC-15).
- [ ] **Activity Monitor:** launch with
      `open -n --env BREATHBAR_FORCE_LEVEL=strained "$APP"`; the tooltip's
      "{app} uses {size}" matches the app's Memory column (sum of its processes)
      within ± 10% (AC-16).
- [ ] **Memory units (D6):** confirm memory is shown in Activity Monitor units
      (binary, "16 GB" for a 16 GiB Mac) and disk in Finder units (decimal).

### SPEC-0009 (M3 panel shell), about 10 minutes

Build once: `bun tauri build --debug`, then
`APP=src-tauri/target/debug/bundle/macos/Breathbar.app`. Open the panel by
clicking the menu bar icon.

- [ ] **AC-25, Web Inspector:** in the open panel, right-click › Inspect
      Element › Console. Open, wait a few updates, scroll, press Esc, reopen.
      There is no CSP violation and no `TypeError` (Zustand with
      `freezePrototype`). The agent could not reach the context menu without
      screen control; the panel rendered and updated live, which suggests none.
- [ ] **AC-26, VoiceOver** (Cmd-F5): the heading ("Tudo certo" / "Pesado") is
      read first, the Quit button by its name, and the updates every 2 s are
      **not** announced.
- [ ] **AC-27, look and feel:** light and dark (System Settings › Appearance),
      then Accessibility › Display › Increase contrast and Reduce motion on.
      The card, its border, the heading and the Quit button read well in each.
- [ ] **AC-20, two-finger scroll (trackpad half):** launch with
      `open -n --env BREATHBAR_PANEL_FIXTURE=$PWD/src/test/fixtures/snapshot-critical-long.json "$APP"`
      (content taller than 80 % of the screen), open the panel from the icon
      and scroll the body with two fingers: it scrolls, the footer stays
      visible and the panel's top edge does not move. The agent checked the
      80 % cap and Page Down scrolling (window 392×786 at y 38 throughout) and
      AC-21 (reopens at the top); synthetic scroll events go where the real
      cursor is, so this half is yours.

### SPEC-0010 (M3 verdict and reasons), about 15 minutes

Build once: `bun tauri build --debug`, then
`APP=src-tauri/target/debug/bundle/macos/Breathbar.app`. Fixtures:
`open -n --env BREATHBAR_PANEL_FIXTURE=$PWD/src/test/fixtures/<file> $APP`, then
`open $APP` again to show the panel.

- [ ] **AC-17, VoiceOver** (Cmd-F5) on `snapshot-health-memory.json` and
      `snapshot-ok.json`: the `h1` verdict, the sentence with "há 4 min", the
      "Por que está assim" heading and each reason with its severity prefix
      ("Crítico: …") and "temporário" are read in order. On
      `snapshot-health-disk.json`, "Ver o que ocupa o disco" is announced as a
      button and Tab reaches it.
- [ ] **AC-18, announcements and colour:** in a normal debug run with the panel
      open, start `yes > /dev/null &` once per core (`sysctl -n hw.ncpu`) for
      3 min, then `killall yes`. VoiceOver says "Agora: Pesado. …" and later
      "Agora: Tudo certo. …", never more than once per minute. The amber and red
      words, the shapes and the chip read well in light and dark and with
      Accessibility › Display › Increase contrast on.

### SPEC-0011 (M3 top apps), about 15 minutes

Same debug build as SPEC-0009. Open the panel; "Quem mais usa" is the third
section.

- [ ] **AC-15, accuracy:** expand two of the top memory rows and compare each
      process's value with Activity Monitor › Memory (same names); within
      ± 10%.
- [ ] **AC-20, VoiceOver** (Cmd-F5): the heading "Quem mais usa"; the switch
      ("Mostrar por, Memória, selected"); a row button read as the app name and
      "collapsed"; its meter ("6,1 gigabytes, 38% da memória"); "expanded"
      after Enter; the "macOS (sistema)" note.
- [ ] **AC-21, look and feel:** bars, icons and the selected segment in light
      and dark, with Increase contrast on (2 px border on the selected
      segment) and with Reduce motion on (no bar or expand animation).
- [ ] **AC-11, tooltip:** hover a truncated name ("Google Chro…") for 2 s; the
      full name shows. If it does not, tell the agent (the §6 fallback puts the
      full name in the expanded list).

### SPEC-0012 (M3 storage summary), about 10 minutes

Build once: `bun tauri build --debug`. Low/Critical states without filling the
disk: `open -n --env BREATHBAR_FAKE_DISK=494:20:15 src-tauri/target/debug/bundle/macos/Breathbar.app`
(or `494:8:6`, `494:400:3`; decimal GB).

- [ ] **AC-19, VoiceOver** (Cmd-F5): the "Armazenamento" heading, the headline,
      the chip, the meter as "Uso do disco" with its value ("455 gigabytes
      usados (92%), …"), Detalhes expanded/collapsed, "Gerenciar armazenamento"
      and the two footer links are read; a failed open is announced ("Não
      consegui abrir os Ajustes do Sistema."). If WebKit does not expose
      `role="meter"`, tell the agent (fallback `role="img"`, SPEC-0009 §6).
- [ ] **AC-20, look:** in light and dark, the stripes read as "space macOS
      frees"; the Low/Critical colours and the chip look right next to the
      verdict card. **Decide:** keep the section's "Gerenciar armazenamento"
      next to the footer's "Ajustes de Armazenamento" (both open the same page),
      or drop one.
- [ ] **Older macOS (§6):** on a macOS 14 or 15 Mac, if one is available,
      "Gerenciar armazenamento" opens System Settings on the Storage page
      (`x-apple.systempreferences:com.apple.settings.Storage`; verified on
      macOS 27 only).
- [ ] **Light appearance on the device (AC-12):** the agent saved dark-mode
      screenshots of the bundle and light mode only from the browser preview
      (it does not change your Appearance setting).
- [ ] **AC-15, open targets by click:** with the log open, (1) open the panel
      from the **icon** and click **Gerenciar armazenamento**: System Settings
      opens on the Storage page, the panel hides and the log has
      `system_links: opened storage`; (2) from the icon again, the footer's
      **Monitor de Atividade** and **Ajustes de Armazenamento** each leave that
      app frontmost; (3) open the panel with `open "$APP"` (Reopen) and click
      the footer's **Ajustes de Armazenamento**: System Settings is frontmost.
      The agent checked the Reopen path for the manage button and Activity
      Monitor, and in the dev preview that each button sends the right command.
- [ ] **AC-16, keyboard on the bundle:** in the open panel, Tab goes through
      Gerenciar armazenamento → (storage list buttons) → Detalhes → Monitor de
      Atividade → Ajustes de Armazenamento in reading order, each with a
      visible focus ring; Enter activates each (Detalhes expands); Esc hides
      the panel. Passes in the dev preview (agent, 2026-12-20).

### SPEC-0013 (M3 settings window), about 25 minutes

The agent could not click the status item or the panel's "Ajustes" button
(the debug app is menu bar–only, and no full-screen control was granted), so
these on-screen ACs are yours. Build once: `bun tauri build --debug`, then
keep the log open: `tail -f ~/Library/Logs/io.github.guilhermeeng99.breathbar/Breathbar.log`.
Use a throwaway settings file, never your real one:

```bash
APP=src-tauri/target/debug/bundle/macos/Breathbar.app
open -n --env BREATHBAR_SETTINGS=/tmp/bb-settings.json --env BREATHBAR_FORCE_LEVEL=strained "$APP"
lsappinfo info -only ApplicationType "$(lsappinfo find bundleid=io.github.guilhermeeng99.breathbar)"
lsappinfo info -only name "$(lsappinfo front)"
```

- [ ] **AC-12, open:** click "Ajustes": the panel hides, one window "Ajustes do
      Breathbar" appears centred with no white flash; the Dock shows Breathbar;
      `lsappinfo` says `type="Foreground"`; the log has `dock: Regular` and
      `settings window: opened` and no `no ready signal`. Icon → Cmd-, again
      leaves one window (`focus existing`).
- [ ] **AC-13, close:** with TextEdit frontmost before opening, the red button
      closes the window; within 1 s the Dock icon is gone, `type="UIElement"`,
      log `settings window: closed` and `dock: Accessory`, and `lsappinfo front`
      is TextEdit. Same with Cmd-W.
- [ ] **AC-14, mode:** choosing B shows "Pesado" next to the icon within 1 s;
      A removes it. Quit, relaunch: B still chosen, `/tmp/bb-settings.json` is
      `{"version":1,…,"displayMode":"b"}`.
- [ ] **AC-15, text size:** Grande / Muito grande make the window and the panel
      text visibly larger; the panel grows and keeps its top edge; the window
      shows no clipped text in pt-BR and English (it fits the screen and
      scrolls where it is taller; every group is reachable).
- [ ] **AC-16, language:** English changes the window text and title at once;
      the tooltip is English; the next panel opening is English on its first
      frame. "Sistema" with `--env BREATHBAR_LOCALE=pt-BR` brings all three back.
- [ ] **AC-17, interplay:** with Settings open, click the icon: the panel shows;
      Esc hides it and Settings stays. `open "$APP"` with Settings open brings
      Settings forward (no panel); with Settings closed it shows the panel.
- [ ] **AC-18 (rest):** start with a file containing `{`; after one change the
      file is valid JSON again.
- [ ] **AC-19:** Cmd-Q in Settings quits (no panic in the log).
- [ ] **AC-20, guards:** `--env BREATHBAR_SETTINGS_NO_READY=1`: the window still
      appears within about 2 s, log `no ready signal, shown anyway`; closing it
      logs `dock: Accessory` and `type="UIElement"`. `--env
      BREATHBAR_SETTINGS_FAIL_BUILD=1`: no window, log has `could not be built`
      and `dock: Accessory`, no Dock icon, `type="UIElement"`.
- [ ] **AC-21, memory:** panel closed, note `footprint` of Breathbar plus its
      WebKit helpers and the WebContent count (as SPEC-0009 AC-24); open and
      close Settings, wait 60 s, measure again: same WebContent count, total
      within +10 MB and under 150 MB.
- [ ] **AC-22, keyboard only:** from the open panel, Cmd-, opens Settings with
      focus on the checked display radio; with Tab / Shift-Tab / arrows / Space
      change all three groups (each applies, focus ring visible, focus stays in
      the group); Cmd-W closes and the previous app is frontmost again.
- [ ] **AC-24, VoiceOver and look:** legends and options are read (C and D
      included, enabled since SPEC-0017), the error line is announced; light
      and dark look right; the Dock icon looks right.
- [ ] **AC-25, M3 checkpoint:** build a release bundle locally (`bun tauri
      build`, do not publish), open it from `src-tauri/target/release/bundle/macos/`:
      the icon appears, the panel has live data in every section, and the gear
      opens Settings, where a change applies. Possible evidence already: your
      SPEC-0024 AC-10 run on 2026-12-20 (signed `sign-local.sh` release bundle
      from `/Applications`: icon, panel with verdict, top apps and storage,
      Settings, modes A/B/C applied live; SPEC-0013 §7). If you accept that run
      as covering AC-25, tick this and tell the agent.

### SPEC-0018 (M5 category scanner), about 15 minutes

- [ ] **A prompt you may have seen (2026-12-20, ~18:07 UTC):** the agent's
      debug bundle asked for access to "Media & Apple Music" (or "your media
      library") while measuring `~/Library/Caches`, and someone clicked
      **Allow**. The scanner now skips the Apple Music/TV/iTunes caches. That
      grant belongs to an ad-hoc debug build that no longer exists; you may
      remove the "Breathbar" row in System Settings › Privacy & Security ›
      Media & Apple Music (the agent never changes privacy settings).
- [ ] **AC-13, no prompt without opt-in:** `scripts/sign-local.sh --debug`, then
      `open -n --env BREATHBAR_SCAN_DELAY_SECS=20 --env BREATHBAR_SCAN_CACHE=/tmp/bb-scan.json src-tauri/target/debug/bundle/macos/Breathbar.app`.
      Wait for `scan: Daily done` in
      `~/Library/Logs/io.github.guilhermeeng99.breathbar/Breathbar.log`. No
      dialog may appear (answer "Don't Allow" if one does and tell the agent
      which). `/usr/bin/log show --last 10m --predicate 'subsystem == "com.apple.TCC"' | grep AUTHREQ_PROMPTING`
      shows nothing for `io.github.guilhermeeng99.breathbar`.
- [ ] **AC-14, Finder:** Get Info on `~/Library/Developer` ("on disk") is within
      5 % of the `xcode` bytes in the log's `scan: Xcode …` line (debug build)
      plus anything else in that folder you know of; repeats at the M5 exit
      with Full Disk Access.

### SPEC-0020 (M5 storage section v2), about 30 minutes

Needs the SPEC-0024 identity (`scripts/sign-local.sh --debug`). The agent never
scanned your real home, never clicked in the panel and never touched a
privacy setting, so everything below is yours. "Mostrar no Finder" only
selects or opens folders; it never moves or deletes anything.
`LOG=~/Library/Logs/io.github.guilhermeeng99.breathbar/Breathbar.log`.

- [ ] **AC-12a, reveal without Full Disk Access:** with Full Disk Access
      **off** and "Medir a pasta Downloads" off, run the signed debug build
      (`open -n --env BREATHBAR_SCAN_DELAY_SECS=20 src-tauri/target/debug/bundle/macos/Breathbar.app`),
      wait for `scan: Daily done` in `$LOG`, open the panel. Trash,
      Downloads, Docker and Mail have no **Mostrar no Finder** (they are
      counted in "Lugares que não consigo ver"). Press it on the three
      largest rows that have it (e.g. Xcode, Arquivos temporários dos apps,
      Downloads de ferramentas): each time Finder comes forward showing the
      folder, the panel hides, and `$LOG` has `reveal: <Category> n path(s),
      w window(s)` with no path. Then **Verificar de novo**: "Verificando as
      pastas…", then "Verificado há menos de 1 min". No dialog may appear;
      `/usr/bin/log show --last 10m --predicate 'subsystem == "com.apple.TCC"' | grep AUTHREQ_PROMPTING`
      shows nothing for Breathbar.
- [ ] **AC-13a, accuracy (M5 exit):** right after that scan, for the two
      largest rows that do **not** say "pelo menos" and have the button,
      compare the exact bytes (`$LOG`'s `scan: <Category> Measured <n> B`
      debug line) with `du -skx <root> | awk '{print $1*1024}'` summed over
      that category's roots (e.g. `~/Library/Developer/Xcode/DerivedData`,
      `Archives`, `*DeviceSupport`, `~/Library/Developer/CoreSimulator/{Devices,Caches}`
      for Xcode; `~/Library/Caches` minus its package-cache subfolders for
      app files): within 1 %. Never run `du` on `~/.Trash`, `~/Downloads`,
      `~/Library/Mail` or `~/Library/Containers`. Finder › Get Info on the
      same folders: "on disk" within one display step of the panel's text.
- [ ] **AC-12b, with Full Disk Access (after SPEC-0019 AC-15/AC-17):** with
      Full Disk Access on and Downloads allowed: **Mostrar no Finder** on
      Lixeira opens the Trash window (if it opens a plain folder or nothing,
      tell the agent: Trash then falls back to selecting `~/.Trash`), on
      Downloads selects Downloads in your home folder. Then quit and
      relaunch, turn Full Disk Access **off** in System Settings, open the
      panel: Lixeira/Docker/Mail rows have no button, and revealing any
      remaining row raises no dialog.
- [ ] **AC-13b:** with Full Disk Access and Downloads on, the AC-13a
      comparison (±1 %, Get Info one step) for Downloads and Lixeira.
- [ ] **AC-14, keyboard and size:** run with
      `--env BREATHBAR_PANEL_FIXTURE=$PWD/src/test/fixtures/snapshot-scan-ready.json`
      (a reveal answers "Não consegui mostrar … Verifique de novo." there; that
      is expected). Tab: the header buttons → the reveal buttons → "Mostrar
      todas (8)" → "Lugares que não consigo ver (2)" → "Verificar de novo" →
      Detalhes, each with a visible focus ring; Enter and Space activate;
      Esc closes. At Grande and Muito grande nothing clips or overlaps and
      the reveal buttons sit below the about text.
- [ ] **Re-check (2026-12-20 fix):** during a first scan with no result,
      "Verificando as pastas…" shows once (under the heading) and the scan
      line offers no "Verificar agora"; during a rescan with rows, it shows
      once in the scan line (SPEC-0020 §8).
- [ ] **AC-15, VoiceOver and wording:** VoiceOver reads the list as a list
      with its count, each row's name, size, sentence and "Mostrar no
      Finder: {name}", the toggle's expanded state, and announces
      "Verificando as pastas…" then "Pastas verificadas.". Do the ten
      sentences (SPEC-0020 §3.7) read right, and are 3 rows before "Mostrar
      todas" the right default?
- [ ] **Decision, window cap:** a reveal opens at most 3 Finder windows (a
      category with many folders shows its 3 largest). Keep 3 or prefer 1?

### SPEC-0019 (M5 Full Disk Access), about 20 minutes

Needs the SPEC-0024 identity (created 2026-12-20; `scripts/sign-local.sh`). The agent never opens the privacy panes,
never grants or revokes access and never answers a prompt.
`LOG=~/Library/Logs/io.github.guilhermeeng99.breathbar/Breathbar.log`.

- [ ] **AC-13, no prompt without opt-in (with SPEC-0018's AC-13):** before
      starting, look at System Settings › Privacy & Security › Full Disk
      Access and note whether a "Breathbar" row exists. Build
      `scripts/sign-local.sh --debug`, run
      `open -n --env BREATHBAR_SCAN_DELAY_SECS=20 --env BREATHBAR_SCAN_CACHE=/tmp/bb-scan.json src-tauri/target/debug/bundle/macos/Breathbar.app`
      with "Medir a pasta Downloads" **off**, open the panel, wait for
      `scan: Daily done` in `$LOG`, open "Lugares que não consigo ver (N)".
      No dialog may appear; `/usr/bin/log show --last 15m --predicate 'subsystem == "com.apple.TCC"' | grep -E 'AUTHREQ_PROMPTING'`
      shows nothing for Breathbar. Look at the Full Disk Access list again:
      did a switched-off "Breathbar" row appear because of the probe? Tell the
      agent (it goes to §3.1-4 and §7).
- [ ] **AC-14, deep links:** in that row press **Abrir Ajustes**: System
      Settings opens at Privacy & Security › Full Disk Access (macOS 27; also
      14/15 if you have one). With Downloads denied (AC-17), the item's
      **Abrir Ajustes** opens Files and Folders, or Privacy & Security at the
      top (accepted); tell the agent which.
- [ ] **AC-15, grant and relaunch:** with the signed build in
      `/Applications`, follow the row's three steps and turn Breathbar on
      (click + if it is missing). Open the panel: the row now shows
      **Reabrir o Breathbar**; press it. The icon is back within 5 s, `$LOG`
      shows `privacy: relaunch requested` then `privacy: fda=Granted`, the FDA
      places leave the row, and about 2 minutes later `scan: … fullDiskAccess=true`
      with Trash/Mail measured.
- [x] **AC-16, FDA survives an update (M5 exit):** SPEC-0019 §3.9 steps 1–4
      (build A, grant, build B from a later commit or a local version bump,
      replace `/Applications/Breathbar.app`, open: `fda=Granted` with no visit
      to System Settings). Record both `codesign -d -r-` and CDHashes for §7.
      Done 2026-12-20 through SPEC-0022 AC-15 / O-6 (`fda=Granted` after the
      in-app update 0.0.0 → 0.0.1; SPEC-0019 §7).
      Then you may turn Full Disk Access off again.
- [ ] **AC-17, Downloads opt-in:** in the row's "Quais lugares" press
      **Permitir**: the macOS Downloads prompt appears right away with the
      purpose string in the app's language. "Don't Allow" → the item says
      "você não permitiu em Privacidade e Segurança › Arquivos e Pastas";
      allow it in Files and Folders (or `tccutil reset SystemPolicyDownloadsFolder io.github.guilhermeeng99.breathbar`
      if you prefer) and repeat with the Settings checkbox
      "Medir a pasta Downloads": "Allow" → Downloads is measured on the next
      scan.
- [ ] **AC-20, Settings height:** Ajustes at "Muito grande" in Português on a
      screen taller than ~1180 pt (or an external display): every group,
      "Armazenamento" included, shows without clipping; repeat
      at Normal and Grande. On a 13–14" laptop the window is clamped to the
      screen and scrolls (known).

### SPEC-0014 (M4 quit and force quit), about 25 minutes

The agent could not click the panel (no screen control), so every check that
activates **Sair** is yours. Only quit things you started for the test. Build
once (`bun tauri build --debug`), keep the log open
(`tail -f ~/Library/Logs/io.github.guilhermeeng99.breathbar/Breathbar.log`, UTC)
and build the fixture app into `/tmp` (the commands are at the top of
`scripts/manual/quit-fixture.swift`; it holds 3 GB and asks "Salvar
alterações?" when asked to quit).

```bash
APP=src-tauri/target/debug/bundle/macos/Breathbar.app
open -n /tmp/QuitFixture.app --args 3   # rank 1 in Memória (agent-checked)
open -n "$APP"; open "$APP"             # second `open` shows the panel
```

- [ ] **AC-11, unsaved changes (M4 exit):** hover the QuitFixture row → **Sair**
      → focus is on **Cancelar** → click **Sair**. The fixture shows its own
      "Salvar alterações?" alert (the panel may hide: that is expected). Leave
      the alert open, wait 5 s, open the panel: the row reads "QuitFixture ainda
      está aberto…" with **Forçar saída…** and **Deixar aberto**. **Forçar
      saída…** → the red **Forçar saída** → the fixture is gone within 5 s
      (`pgrep QuitFixture` prints nothing) and the row reads "QuitFixture
      fechou.". The log has `quit: force=false gui=1 signalled=0 gone=0`, then
      `quit: force=true gui=1 …` and possibly `quit: escalated=1`.
- [ ] **AC-12, plain processes:** in Terminal, `yes > /dev/null`; Processador
      view → row "yes" → **Sair** → the confirmation lists "yes (processo N)" →
      **Sair**: `pgrep -x yes` is empty within 4 s and Terminal is still open.
      During a `cargo build` in this repo, the own row of `rustc` lists
      "rustc (processo N)" lines (cancel there).
- [ ] **AC-13, keyboard only:** open the panel, Tab to the first app row, Enter
      expands it, Tab to "Sair do …", Enter: focus is on **Cancelar** (take a
      screenshot); Esc closes the confirmation and the panel stays open; a
      second Esc closes the panel.
- [ ] **AC-14, hardened runtime, no Automation prompt:** `scripts/sign-local.sh`, open the signed release bundle
      and repeat AC-11's graceful step. No "Breathbar wants to control
      QuitFixture" prompt may appear (if one does, answer **Don't Allow** and
      tell the agent; SPEC-0014 §6 then needs your decision on the fallback).
- [ ] **AC-16, English:** `open -n "$APP" --args -AppleLanguages '(en)'`: the
      confirmation ("Quit QuitFixture?", Cancel/Quit) and the force texts are
      English (the agent checked the status lines on a fixture).
- [ ] **AC-15, nothing while closed:** after AC-11, keep the panel closed for
      5 minutes: no new `quit:` line in the log.
- [ ] **AC-17, a real app:** TextEdit with System Settings › Desktop & Dock ›
      "Ask to keep changes when closing documents" on, a document typed into
      and not saved: **Sair** on TextEdit's row shows TextEdit's own save
      dialog.
- [ ] **AC-18, VoiceOver:** the action bar ("Sair do …"), the confirmation's
      title and body, Cancelar/Sair and the status line are read; the hover
      **Sair** is not.
- [ ] **AC-19, decide:** the copy's tone; the chevron now on every app row; the
      hover **Sair** over the bar; the red **Forçar saída** in light, dark and
      Increase contrast; and whether the verdict card's "Sair do {app}" stays
      secondary (grey, current) or becomes primary (blue, as UX §3 says).

### SPEC-0017 (M4 display modes C and D), about 15 minutes

The agent checked titles, colour runs, widths and labels from the debug log
(spec §7), but could not see this Mac's status item on screen or click
anything. Build once (`bun tauri build --debug`), use a throwaway settings
file, and keep the log open as in the SPEC-0013 section:

```bash
APP=src-tauri/target/debug/bundle/macos/Breathbar.app
mkdir -p /tmp/bb-scan-home
open -n --env BREATHBAR_SETTINGS=/tmp/bb-settings.json --env BREATHBAR_FORCE_LEVEL=strained \
  --env BREATHBAR_SCAN_HOME=/tmp/bb-scan-home --env BREATHBAR_SCAN_DELAY_SECS=3600 "$APP"
```

- [ ] **AC-9, on screen:** in Ajustes choose "Ícone e um número": within 1 s a
      number appears next to the amber glyph, coloured (Memória). Choose
      Processador: the number is plain. Choose "Texto compacto": `Mem 34%` is
      coloured, `CPU` plain (the disk part is coloured only if your disk is
      nearly full). Back to "Só o ícone": the text goes away.
- [ ] **AC-10, click:** in mode C, click on the number (not the glyph): the
      panel toggles. With C chosen, Ajustes shows no clipped text at Normal,
      Grande and Muito grande in Português (it fits the screen and scrolls
      where it is taller; every group is reachable).
- [ ] **AC-12, colours:** the coloured numbers are readable on a light bar, a
      dark bar, a tinted bar and Liquid Glass (switch System Settings ›
      Appearance yourself; the agent never changes it).
- [ ] **AC-12, notch (if you have a notched MacBook):** in mode D with the item
      hidden behind the notch, open Breathbar from Finder: the panel shows.
- [ ] **AC-12, VoiceOver:** the status item reads the same label in A, B, C
      and D ("Breathbar: Pesado — pouca memória"), without the number.
- [ ] **AC-12, wording:** the notch note under "Texto compacto" reads well.
- [ ] **Decide (spec §6):** colour per dimension (current) or the verdict
      colour for the whole title; and whether the label should include the
      number in mode C (would change FR-4).

### SPEC-0015 (M4 notifications), about 40 minutes

The agent verified the policy with tests and, on a debug bundle in **dry run**,
the log lines (`notify: mode dryRun`, `notify: dry run storageLow`, no re-fire
after a relaunch with a persisted state file, the real `notify-state.json`
never created). It did not post a real notification: that is your call, since
macOS may list Breathbar in System Settings › Notifications or ask about it.
Debug bundles post **nothing** unless both `BREATHBAR_NOTIFY_LIVE=1` and
`BREATHBAR_NOTIFY_STATE` are set. Build once and keep the log open:

```bash
bun tauri build --debug
APP=src-tauri/target/debug/bundle/macos/Breathbar.app
LSREG=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
mkdir -p /tmp/bb15/home
mdfind 'kMDItemCFBundleIdentifier == "io.github.guilhermeeng99.breathbar"'   # which copies exist
"$LSREG" -dump | grep -i breathbar                                           # which are registered
live() {  # extra --env pairs go after it
  open -n --env BREATHBAR_NOTIFY_LIVE=1 --env BREATHBAR_NOTIFY_STATE=/tmp/bb15/notify-state.json \
    --env BREATHBAR_SETTINGS=/tmp/bb15/settings.json --env BREATHBAR_SCAN_HOME=/tmp/bb15/home \
    --env BREATHBAR_DISK_HISTORY=/tmp/bb15/history.json "$@" "$APP"
}
tail -f ~/Library/Logs/io.github.guilhermeeng99.breathbar/Breathbar.log | grep --line-buffered notify:
```

Quit the instance between steps (`pkill -f "$PWD/$APP"`).

- [ ] **AC-14, delivery:** `live --env BREATHBAR_NOTIFY_TEST=storageLow`. The log
      shows `notify: mode live` and `notify: bundle id registered` (if it says
      "not known to Launch Services", run `"$LSREG" -f "$APP"` and relaunch).
      About 5 s later a silent banner "Disco quase cheio" / "Restam 18 GB
      livres. Veja o que está ocupando espaço." shows with Breathbar's name and
      icon. Note whether macOS asked for permission first and whether System
      Settings › Notifications now lists Breathbar. Repeat with
      `storageCritical`, `critical` ("…Quem mais usa: Google Chrome.") and
      `runaway` ("yes está pesando", "há 7 min").
- [ ] **AC-14, frontmost:** open Ajustes, keep it focused, and launch with
      `BREATHBAR_NOTIFY_TEST=storageLow` (the test hook ignores the policy):
      note whether a banner shows (expected: none; it goes straight to
      Notification Center).
- [ ] **AC-15, click:** click a banner, and separately its entry in
      Notification Center: the panel opens under the icon within 1 s (one
      panel; log `notify: click → panel`); clicking outside hides it and your
      previous app is frontmost again.
- [ ] **AC-16, storage end to end:** `rm -f /tmp/bb15/notify-state.json; live
      --env BREATHBAR_FAKE_DISK=500:20:18`: one "Disco quase cheio" banner with
      "Restam 20 GB livres". Quit and relaunch the same way: no banner, no
      `notify: dropped storageLow` line, and `/tmp/bb15/notify-state.json` has
      `"storageNotified":"low"`.
- [ ] **AC-17, runaway end to end:** `rm -f /tmp/bb15/notify-state.json; live`,
      then in a terminal you do not bring forward `yes > /dev/null &`. After 5–6
      min a banner "yes está pesando … há 5 min" (or 6). In the panel expand the
      `yes` row and check "Não avisar sobre este app": `/tmp/bb15/settings.json`
      lists it and Ajustes shows it under "Apps silenciados". With a fresh state
      file and `yes` restarted, after 5–6 min the log has `dropped runaway
      (muted)` and no banner. "Voltar a avisar" removes it. `killall yes`.
- [ ] **AC-18, energy:** with the panel closed and no Breathbar notification in
      Notification Center, `top -l 61 -s 10 -pid <pid> -stats pid,cpu,idlew`
      and `ps -M <pid> | wc -l`; then relaunch with
      `BREATHBAR_NOTIFY_TEST=storageLow,critical,runaway`, leave the three in
      Notification Center and measure again. Pass: average CPU < 1%, increase
      ≤ 0.1 points, idle wake-ups +≤ 1/s, threads +≤ 3 and back down once you
      clear them. If it fails, tell the agent: the fallback registers no click
      handler.
- [ ] **AC-19, Web Inspector:** in the panel and in Ajustes, the Console shows
      no error from the notification script, and
      `window.__TAURI_INTERNALS__.invoke("plugin:notification|notify", {options: {title: "x"}})`
      is rejected as not allowed.
- [ ] **AC-13, dev run:** `BREATHBAR_FAKE_DISK=500:20:18 bun tauri dev` logs
      `notify: mode dryRun` and `notify: dry run storageLow` and shows no banner.
- [ ] **AC-20a/b, signed bundle:** `scripts/sign-local.sh --debug`, then AC-14
      and AC-15 again on that bundle. With Focus / Do Not Disturb on, a test
      notification shows no banner and waits in Notification Center. Turning
      Breathbar off in System Settings › Notifications stops banners. The
      English strings (`BREATHBAR_LOCALE=en`) and the default "on" read well.
- [ ] **Fallback:** if no banner ever shows (after `bundle id registered` and the
      tested copy is the one `lsregister -dump` lists for the id), tell the agent:
      SPEC-0025 (UNUserNotificationCenter) is the planned fallback.
### SPEC-0016 (M4 launch at login and onboarding), about 30 minutes

The agent saw its debug onboarding window appear (English title on this Mac,
`type="Foreground"`, `onboarding: shown (first launch)`, fake login service)
but could not click into it: the window sat on another Space behind a
full-screen app and no full-screen control was taken. Use a throwaway settings
file and the fake login service, never your real file or Login Items:

```bash
S=$(mktemp -d); APP=src-tauri/target/debug/bundle/macos/Breathbar.app
open -n --env BREATHBAR_SETTINGS=$S/settings.json --env BREATHBAR_LOGIN_ITEM=off \
  --env BREATHBAR_DISK_HISTORY=$S/disk-history.json --env BREATHBAR_SCAN_HOME=$S \
  --env BREATHBAR_SCAN_CACHE=$S/cache "$APP"
tail -f ~/Library/Logs/io.github.guilhermeeng99.breathbar/Breathbar.log | grep -E "login item|onboarding|dock:|panel: hidden"
```

- [ ] **AC-12/AC-13, Começar:** the window is centred, no white flash. Click
      "Começar" (or Get started): the window closes, within 1 s the Dock icon
      is gone (`lsappinfo … type="UIElement"`), the panel opens under the icon
      and is still open 3 s later (no `panel: hidden (ResignedKey)`), and
      `$S/settings.json` has `"onboarded":true`. Quit, relaunch with the same
      `$S`: no onboarding.
- [ ] **AC-14:** fresh `$S`: close with the red button → no panel,
      `"onboarded":true`. Again with Cmd-W.
- [ ] **AC-15:** choose English in onboarding: text and window title change at
      once; the tray tooltip is English.
- [ ] **AC-16, fake states:** `BREATHBAR_LOGIN_ITEM=off`: switch on → checked,
      log `login item: Off → On`; open Settings from the panel while onboarding
      is open → its switch is on too. `=approval`: note + "Abrir Itens de
      Início de Sessão" opens System Settings at Login Items & Extensions
      (record the pane's on-screen name). `=unavailable`: disabled with
      "Disponível só no app instalado." `=fail`: the red error line + button.
- [ ] **AC-17, two windows:** onboarding open, open Settings from the panel:
      one Dock icon; close Settings → icon stays (`dock: kept Regular
      (onboarding open)`); close onboarding → icon gone. `open "$APP"` with
      onboarding open focuses it and shows no panel.
- [ ] **AC-18, keyboard only:** Tab: switch → Sistema/Português/English →
      Começar with a visible ring; Space toggles; arrows change the language;
      Return on Começar finishes.
- [ ] **AC-19, sizes:** onboarding and Settings at Normal / Grande / Muito
      grande, pt-BR and English: no clipped text. (2026-12-20 run: "Get
      started" was clipped at 610 pt, English, Normal; fixed with a footer
      and 665 / 780 / 990 pt heights, SPEC-0016 §8. Check it again.) Settings is now taller than
      most laptop work areas (with notifications, login, storage and "Sobre":
      1500 / 1860 / 2170 pt (`height_for`, with "Atualizações", SPEC-0022)), so it is clamped and scrolls there;
      say whether that is acceptable or you want a wider/two-column Settings
      window.
- [ ] **AC-21, memory:** after closing onboarding and 60 s, WebContent count
      back to the panel-only baseline, footprint within +10 MB.
- [ ] **AC-23:** VoiceOver reads the onboarding top to bottom and the approval
      note; light and dark look right; the §3.13 wording reads naturally.
- [ ] **AC-20 (you present; changes your real Login Items):** the ad-hoc
      re-signed debug bundle with the real SMAppService, steps 1–6 of SPEC-0016
      AC-20 (`sfltool dumpbtm` before/after, `lsregister -u`, delete the copy).
      Run it after AC-24–AC-26.
- [ ] **AC-24/AC-25 (signed build):** a certificate-signed build in
      `/Applications`: switch on, log out and in → Breathbar starts; replace it
      with a second signed build → still on and starts at login.
- [ ] **AC-26:** with the item on, switch Breathbar off in System Settings ›
      General › Login Items & Extensions, then focus Breathbar's Settings:
      record whether it shows the approval note or "off".

### SPEC-0007 / SPEC-0008 (M2), about 15 minutes

- [ ] **Accept the disk-low substitution (D13), or run AC-24 with storage Ok.**
      This Mac has ~13 GB available, so storage is Low and the verdict is already
      "Pesado" before any stress test; the agent's CPU stress test (SPEC-0007 §7)
      showed `health: cpu Ok → Strained` 134 s after starting `yes` × 10 and
      `health: cpu Strained → Ok` 184 s after stopping it, with
      `tray: process elevation on/off`, but the icon itself could not change.
      Tick this to accept that as the M2 exit, or free disk space above 30 GB and
      run AC-24 below.
- [ ] **AC-24, real workload:** on a release bundle (`bun tauri build`), open many
      browser tabs or do your usual heavy work. The icon turns amber/red when the
      Mac feels slow and goes back about 3 minutes after it recovers. Report in
      plain words whether that matched how the Mac felt.
- [ ] **Optional, AC-23 (memory):** `/usr/bin/memory_pressure -l warn` in a
      terminal with the debug app running; `health: memory Ok → Strained` about
      60 s after the first `pressure=Warn` sample, back ~3 min after Ctrl-C. The
      agent skipped it (SPEC-0007 §7).

## Signing identity

Needed for the M4 checks and the v1.0 release. Runbook:
[code signing](process/code-signing.md).

### SPEC-0024, about 5 minutes

- [x] From the repository root with the screen unlocked, run `scripts/create-signing-identity.sh --set-github-secrets`
      (or without the flag, see the third item). About 3 minutes; answer
      **Always Allow** if the keychain asks (AC-8).
- [x] Store `breathbar-codesign.p12` and `p12-password.txt` in your password
      manager (one entry, "Breathbar code signing"), then delete the output
      folder `~/Breathbar-signing-YYYYMMDD/`. The script prints the paths
      (AC-12). Done 2026-12-20: stored in the private Google Drive folder
      Projetos/Breathbar instead of a password manager (owner choice);
      `~/Breathbar-signing-20261220/` moved to the Trash (SPEC-0024 §7).
- [x] Create the `signing` environment on GitHub (branch policy: `main` only)
      and upload the two secrets into it: `--set-github-secrets` on the same
      run, or the `gh` commands the script prints, environment first (AC-13).
- [x] Leave `packaging/macos/breathbar-codesign.cer` in the working tree and tell
      the agent; it commits the public certificate, runs AC-8…AC-11 and AC-13,
      and sets `CERT_SHA1` in `scripts/install.sh` with the README "verify"
      lines (SPEC-0023). Done 2026-12-20: AC-8, AC-9, AC-11 (CI `signing-check.yml` green), AC-13 pass (SPEC-0024 §7).
- [x] **AC-10:** copy the signed release bundle from `scripts/sign-local.sh`
      to `/Applications`, open it (Open Anyway once), check the tray icon and
      panel, and that the log shows `sampler: sample` and a process snapshot
      with footprints (hardened runtime breaks nothing). Done 2026-12-20
      (CDHash `e0db8538…1012`; no Gatekeeper prompt for a local copy, so
      "Open Anyway" stays with SPEC-0023 O-2; SPEC-0024 §7; on macOS 27 there
      is no Open Anyway at all, SPEC-0023 §3.11). The
      `sampler: sample` line itself was not seen (it is debug-level): accepted
      on substitute evidence, `sampler: started` in the log plus the panel's
      live verdict and per-app numbers.

## Release (SPEC-0021..0023, M6) — only you tag and publish

Runbook: [releasing](process/releasing.md). Needs the SPEC-0024 identity first
(section above).

### SPEC-0021, about 10 minutes

- [x] The `release-tags` ruleset is live (id 30068266, created 2026-12-20 and
      checked against `.github/rulesets/release-tags.json`, SPEC-0021 AC-9):
      only admins can create, move or delete `v*` tags.
- [x] From the repository root, with your **admin** account active
      (`gh auth switch` to it), run
      `scripts/create-updater-key.sh --set-github-secrets` once. It creates the
      updater key, writes its public key into `src-tauri/tauri.conf.json`, adds
      the `v*` tag rule to the `signing` environment and uploads the two updater
      secrets. Without the flag it prints the `gh` commands instead (AC-10).
      Done 2026-12-20: key number `99FFF3C4B8AFBF6C`; `signing` has `main` +
      `v*` and the four secrets (checked read-only by the agent).
- [x] Back up `breathbar-updater.key` and `password.txt`: private Google Drive
      folder "Projetos/Breathbar/Chave de atualização (updater)" holds the key
      (348 bytes, the owner added it), the password, the `.pub` and a README;
      `~/Breathbar-updater-20261220/` moved to the Trash (2026-12-20). Losing
      either means installed copies can no longer auto-update.
- [x] The agent committed the pubkey and pinned its key number (2026-12-20).
- [x] First tag, after the agent's `0.1.0-rc.1` bump PR is merged, with your
      **admin** account still active (only admins may create or delete `v*`
      tags): `scripts/release.sh --tag 0.1.0-rc.1`. **A pushed tag is public**
      even though its release stays a draft (AC-11).
- [x] Check the draft: six assets, `shasum -a 256 -c` OK, signature and
      updater key verified by the agent (AC-11, 2026-12-20).
- [x] Install the draft's zip with the terminal installer from a local copy
      (`BREATHBAR_RELEASES_URL=file://<dir> bash scripts/install.sh --version
      0.1.0-rc.1`): "checksum OK", "signature OK", installed, the app launches
      with no Gatekeeper prompt and runs: onboarding shown, log normal (AC-12,
      reworded 2026-12-21). **Done
      2026-12-20 (macOS 27.0.1):** "Breathbar 0.1.0-rc.1 is installed",
      onboarding shown, log normal, Full Disk Access later Granted. The old
      wording (browser-downloaded DMG with **Open Anyway**) cannot pass on
      macOS 27: the DMG and the zip's app were moved to the Trash on open and
      there was no Open Anyway (SPEC-0023 §3.11).
- [x] Then **do not publish**: the `v0.1.0-rc.1` draft is kept as a draft (O-2
      no longer needs it, since its Gatekeeper shots were dropped). Delete it
      and its tag whenever you like (`gh release delete v0.1.0-rc.1
      --cleanup-tag`, then `git tag -d v0.1.0-rc.1`, admin account active), or
      keep it.
- [x] Switch `gh` back to the agent's account (`gh auth switch`). Done (agent
      account active on 2026-12-21).

### Each release from v1.0.0

- [ ] After the bump PR is merged, with your admin account active
      (`gh auth switch`): `scripts/release.sh --tag X.Y.Z`. Switch back to the
      agent's account when the release is done.
- [ ] Check the draft (runbook §4), then **Publish** it (not prerelease, set as
      Latest). For v1.0.0, first the order in "M6 — first public release"
      below (SPEC-0023 §3.9, SPEC-0021 AC-13); for every release, the "After
      Publish" items in [releasing](process/releasing.md#8-install-guide-spec-0023).
      The Homebrew tap (Q4) is O-8 below.

## M6 — first public release

From [SPEC-0023](specs/SPEC-0023-install-guide.md) §3.9, the same sequence as
SPEC-0021 AC-13 and SPEC-0022 AC-15/AC-16. **Before publishing:** O-1, O-3a,
O-2, O-5, O-6, O-7. **Then** O-3 publishes v1.0.0. **After publishing (do not
block O-7):** O-4, then O-8 and O-9; O-5b after v1.0.1. A problem found in O-4 is fixed in v1.0.1, never by editing
the published v1.0.0. The agent stops before each item.

**Reset O-1** (after O-3a, after O-2, after O-5/O-6, and before each of the two
O-4 installs), or revert the VM to its clean snapshot instead: quit Breathbar
(panel › Quit Breathbar); move `/Applications/Breathbar.app` (and
`~/Applications/Breathbar.app`, if any) to the Trash; move every
`~/Library/*/io.github.guilhermeeng99.breathbar` folder and
`~/Library/LaunchAgents/io.github.guilhermeeng99.breathbar.plist` to the Trash;
remove Breathbar from **System Settings › General › Login Items** and from
**Privacy & Security › Full Disk Access**. Otherwise a later install is an
upgrade, not a first install, and the checks below do not test what they claim.

- [ ] **O-1, clean test environment** (write down which): a macOS VM, a second
      Mac, or a new **admin** account on this Mac, after quitting Breathbar and
      moving `/Applications/Breathbar.app` to the Trash. Not a standard account
      (it cannot write `/Applications`, so the README flow would not be the one
      tested). Unblocks SPEC-0023 AC-11, AC-12, AC-17 and the screenshots.
- [ ] **O-3a, release-candidate install** (before publishing; the rc is never
      published). Already seen on `v0.1.0-rc.1` on your Mac (not a clean O-1),
      2026-12-20: the draft's zip and `SHA256SUMS.txt` fetched with `gh`,
      `BREATHBAR_RELEASES_URL=file://<dir> bash scripts/install.sh --version
      0.1.0-rc.1` printed "checksum OK", "signature OK", "Breathbar
      0.1.0-rc.1 is installed"; the app had only `com.apple.provenance`,
      opened with no prompt, showed the onboarding ("Get started" fully
      visible) and logged normally. The real O-3a below still runs on
      `1.0.0-rc.1` in O-1. Steps: `scripts/release.sh --tag 1.0.0-rc.1`; SPEC-0021's draft
      check; `gh release download v1.0.0-rc.1 --pattern 'Breathbar_*_aarch64.zip'
      --pattern SHA256SUMS.txt --dir <dir>/download/v1.0.0-rc.1`; copy `<dir>`
      into O-1 and run `BREATHBAR_RELEASES_URL=file://<dir> bash
      scripts/install.sh --version 1.0.0-rc.1` with no `BREATHBAR_CERT_SHA1`.
      Expect "checksum OK", "signature OK" and 1.0.0-rc.1 installed. Keep the
      draft until O-2 is done, then delete or keep it (AC-17). **Reset O-1.**
- [ ] **O-2, screenshots** of [the shot list](images/readme/SHOTS.md) in O-1, in
      both system languages, after O-3a: the panel (light, dark) and the menu
      bar strip, from the app O-3a installed. **The Gatekeeper shots cannot be
      taken** (2026-12-20, macOS 27.0.1, draft `v0.1.0-rc.1`): a
      browser-downloaded DMG or zip is moved to the Trash on open and System
      Settings shows no Open Anyway, only the "Not Opened" dialog; they are
      dropped (SPEC-0023 §3.11). Check each shot for personal data; commit
      them and uncomment their README lines (AC-3, AC-10). **Reset O-1.**
- [x] **O-5, updater:** SPEC-0022 AC-15 (`updater-e2e.sh --owner`: the
      script installs 0.0.0 in `/Applications` as the terminal installer does,
      no quarantine (SPEC-0023 §3.11); update from the local server; `PASS`
      for installed 0.0.1, no quarantine, signature, same DR, no Gatekeeper
      prompt). M6 exit 2. Done 2026-12-20 (SPEC-0022 AC-15 PASS).
- [x] **O-6, Full Disk Access** granted before that update is still granted
      after it, in the same run: the script's `PASS: Full Disk Access kept`
      line (SPEC-0022 AC-15, SPEC-0019 AC-16). M6 exit 3. Done 2026-12-20
      (`fda=Granted` before and after the update; SPEC-0019 AC-16).
      **Reset O-1** afterwards.
- [ ] **O-7, requirements sweep:** every P0/P1 row of `requirements.md` maps to
      a spec whose **pre-publish** ACs pass; post-publish ACs (SPEC-0021
      AC-13, SPEC-0022 AC-16, SPEC-0023 AC-11…AC-13 and AC-15's owner part)
      are marked "after publishing" and tracked under O-4/O-9/O-5b (and O-8).
      The agent prepares the table, you sign off. M6 exit 4.
      **Table updated (2026-12-21):** [requirements sweep](process/requirements-sweep-v1.0.md)
      (45 P0/P1 rows: 1 Covered, 43 Covered with owner checks pending (1 also
      with an agent re-check, SPEC-0003 AC-10), 1 Covered after publishing
      only (FR-65), 0 gaps). Its four 2026-12-20 decisions are taken (you approved all three
      proposals; bookkeeping fixed). What is left is its "Owner checks that
      block O-7" list and one agent re-check (Dependabot's first PR, SPEC-0003
      AC-10).
- [ ] **O-3, publish v1.0.0** (only after every item above): merge the
      release-prep PR; `scripts/release.sh --tag 1.0.0`; SPEC-0021's draft check
      (six assets); **Publish**, not prerelease, set as Latest; check that
      `https://github.com/guilhermeeng99/breathbar/releases/latest` opens
      `/releases/tag/v1.0.0`.
- [ ] **O-4, follow the README** (after publishing, does not block O-7) in O-1: **reset O-1**, install with the
      **manual path** following only `README.md` › Manual install (the zip
      downloaded with `curl -fLO`, checksum, `codesign --verify` printing
      `signature OK`, then
      `xattr -dr com.apple.quarantine /Applications/Breathbar.app` before the
      first open; Breathbar must open, not go to the Trash; the welcome window
      appears on first run); **reset O-1 again**, then install with the
      one-liner following only `README.pt-BR.md` (swap languages if time
      allows). The DMG is no longer a README path (SPEC-0023 §3.11). Also
      download the zip once in Safari with default settings and note whether
      it unzips it and deletes the zip (the README says so; confirm on
      macOS 27). Note any unclear step. The one-liner prints "checksum OK", ends
      with "Breathbar 1.0.0 is installed" (not "already installed", which
      means O-1 was not reset) and Breathbar opens with no Gatekeeper prompt.
      M6 exit 1, SPEC-0023 AC-11 and AC-12.
- [ ] **O-8, Homebrew (optional, after publishing, closes Q4 either way):** decide whether to ship
      the tap. If yes: create `guilhermeeng99/homebrew-tap`, put the output of
      `scripts/render-cask.sh 1.0.0 SHA256SUMS.txt` in `Casks/breathbar.rb`,
      run `brew audit --cask --online breathbar`, push, and test `brew install
      --cask guilhermeeng99/tap/breathbar` in O-1. Homebrew quarantines cask
      downloads, so on macOS 27 expect the app to be moved to the Trash on
      open (no Open Anyway, SPEC-0023 §3.11): test this **before** pushing,
      and if it happens, do not ship the tap. Tell the agent: it uncomments README Option C (SPEC-0023 AC-15).
- [ ] **O-9, uninstall** (after publishing, does not block O-7) in O-1 following the README: afterwards nothing named
      `io.github.guilhermeeng99.breathbar` is left in the listed places and
      there is no Login Items entry (AC-13). Note any other place the app
      created, so the README and the cask's `zap` list can be fixed.
- [ ] **O-5b, later** (after publishing, does not block O-7): when v1.0.1 is public, SPEC-0022 AC-16 (v1.0.0 →
      v1.0.1 through the real endpoint, no Gatekeeper prompt, Full Disk Access
      kept; the same box as AC-16 in the SPEC-0022 section). Confirmation
      only, not an exit gate.

## Decisions

- [ ] **Q2:** the app icon and the menu bar glyphs. The current ones are
      placeholders (`src-tauri/icons/source/app-icon.svg` and the six
      `src-tauri/icons/source/tray/*.svg`; redraws keep the file names and the
      palette test of SPEC-0006 AC-9).
