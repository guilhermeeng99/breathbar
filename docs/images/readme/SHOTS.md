# README pictures (SPEC-0028 §3.6)

Nobody takes these by hand. They are the app's real panel with made-up data,
rendered from the website's demo, so no personal app or file can show.

```bash
bun run site:dev            # in one terminal
bash site/shots/render.sh   # in another; needs Google Chrome
```

| File | Shows |
| --- | --- |
| `hero-light-{en,pt-BR}.png`, `hero-dark-{en,pt-BR}.png` | The README's main picture. GitHub picks light or dark |

The script also writes the link previews and the no-JavaScript panel in
`site/public/`. Run it again when the panel changes. Limits, checked by
`scripts/check-readme.sh`: ≤ 400 KB each, used by a README, with alt text.

The old list of owner screenshots (Gatekeeper dialogs, panel, menu bar strip) is in
[SPEC-0023](../../specs/SPEC-0023-install-guide.md) §3.6 and is no longer needed.
