# Owner checklist

Things only the project owner can do or decide. They were collected while the
roadmap was built autonomously. Each item names the spec or question it
unblocks. Tick them off in a PR (or tell the agent and it will).

## Checks on your Mac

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
- [ ] **Optional, external display:** the panel opens under the icon on it (AC-9).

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

## Decisions

- [ ] **Q2:** the app icon and the menu bar glyph. The current ones are
      placeholders (`src-tauri/icons/source/*.svg`).
