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

## Decisions

- [ ] **Q2:** the app icon and the menu bar glyph. The current ones are
      placeholders (`src-tauri/icons/source/*.svg`).
