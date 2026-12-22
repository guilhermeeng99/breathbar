# SPEC-0001: Project scaffold

| Field | Value |
| --- | --- |
| Status | In progress (owner checks pending: AC-6, AC-7, one Web Inspector session on a `bun tauri build --debug` app, together with SPEC-0002 AC-19) |
| Milestone | M0 |
| Requirements | NFR-4 (CSP), NFR-6 (first slice), NFR-7 (test tooling), NFR-8, NFR-10 |
| Related ADRs | [ADR-0001](../architecture/decisions/0001-tauri-rust-react-stack.md), [ADR-0003](../architecture/decisions/0003-rust-owns-sampling.md), [ADR-0005](../architecture/decisions/0005-no-telemetry.md), [ADR-0007](../architecture/decisions/0007-languages.md), [ADR-0008](../architecture/decisions/0008-platform-target.md) |
| Branch / PR | `spec/0001-project-scaffold` / #2 |
| Created / Done | 2026-12-20 / — (was marked Done on 2026-12-20 with AC-6 and AC-7 open; reopened by the O-7 follow-up) |

## 1. Summary

Create the empty, buildable Breathbar project: a Tauri 2 app with a Rust core and a
React + TypeScript frontend, managed by Bun, with tests, strict TypeScript, a strict
Content Security Policy, the two locale files and pinned toolchains. The result is
a plain window that says "Breathbar" in the user's language.
[SPEC-0002](SPEC-0002-menu-bar-and-panel.md) turns it into a menu bar panel.

**M0 order:** SPEC-0001 (this, checked locally) → [SPEC-0003](SPEC-0003-continuous-integration.md)
(CI, then branch rules) → SPEC-0002 (built under CI). One branch and one PR per spec.

## 2. Scope

**In scope**
- Repository layout, manifests and config files listed in §3.1.
- Toolchain pins: Rust, Bun, Node (for Vitest), TypeScript.
- Supply-chain guards: `bunfig.toml` release-age delay, committed lockfiles.
- Security baseline: CSP, no global Tauri object, least-privilege capabilities.
- Identity: product name, bundle identifier, crate names (proposal for roadmap Q3).
- Placeholder app icon so the app builds until the real design lands (Q2, M1).
- Logging through `tauri-plugin-log` (local file and stdout only).
- Minimal i18n and the first strings in `locales/pt-BR.json` and `locales/en.json`.

**Out of scope**
- Tray, panel, Accessory mode, `LSUIElement`, the tray glyph and the panel commands
  (SPEC-0002).
- `ci.yml`, `dependabot.yml`, the locale key-parity test and branch rules (SPEC-0003).
- Settings storage, Zustand, Base UI components, lucide icons: added by the first
  spec that needs them (M1/M3), each with its one-line justification.
- Code signing beyond Tauri's default ad-hoc signature (SPEC-0024, M4).
- Updater, notifications, launch at login (M4/M6).

## 3. Design

### 3.1 Layout

Only what this spec creates. The [target layout](../architecture/overview.md#repository-layout-target)
fills in over later milestones.

```text
breathbar/
├── rust-toolchain.toml       # Rust pin (§3.3); at the root so cargo and CI find it
├── .cargo/config.toml        # [env] MACOSX_DEPLOYMENT_TARGET = "14.0" (root: cargo reads config from the cwd up)
├── package.json              # scripts, deps, "packageManager": "bun@1.4.5"
├── bun.lock                  # text lockfile, committed
├── bunfig.toml               # [install] minimumReleaseAge = 604800 (7 days)
├── .node-version             # 24
├── tsconfig.json             # app, tests and vite.config.ts; strict
├── vite.config.ts            # react + tailwind plugins, Vitest block
├── index.html
├── locales/
│   ├── pt-BR.json
│   └── en.json
├── src/
│   ├── main.tsx              # mounts <PanelApp/>
│   ├── styles.css            # @import "tailwindcss"; colour tokens
│   ├── app/panel-app.tsx     # "Breathbar" + placeholder line
│   ├── app/panel-app.test.tsx
│   ├── lib/i18n.ts           # pickLocale + t()
│   ├── lib/i18n.test.ts
│   └── test/setup.ts
└── src-tauri/
    ├── Cargo.toml / Cargo.lock
    ├── build.rs              # tauri_build with an app ACL manifest
    ├── Info.plist            # CFBundleLocalizations (SPEC-0002 adds LSUIElement)
    ├── tauri.conf.json
    ├── capabilities/main.json
    ├── icons/                # placeholder app icon, see §3.7
    └── src/
        ├── main.rs           # breathbar_lib::run()
        └── lib.rs            # builder, log plugin, run
```

### 3.2 Identity (proposal for Q3)

| Item | Value |
| --- | --- |
| Product name | `Breathbar` |
| Bundle identifier | `io.github.guilhermeeng99.breathbar` |
| npm package name | `breathbar` (`"private": true`, never published) |
| Cargo package / lib | `breathbar` / `breathbar_lib` (`crate-type = ["staticlib", "cdylib", "rlib"]`) |
| Version | `0.0.0` in `package.json`, `Cargo.toml` and `tauri.conf.json`, kept equal (the release spec, SPEC-0021, checks it) |

The identifier uses a namespace the owner controls for free (GitHub Pages). It is
effectively permanent: macOS ties settings, privacy grants and login items to it.
Approving this spec settles Q3.

### 3.3 Toolchains and versions

Versions were checked on 2026-12-20; sources are in the
[devlog](../devlog/2026-12-20-m0-specs.md). Rule: **ranges at the minor we target,
exact versions in the lockfiles.** Because of the 7-day release-age delay (§3.4),
`bun install` picks the newest version that is at least 7 days old. **On the day of
implementation, check every range with `npm view <pkg> time`: a range whose only
stable match is younger than 7 days cannot be installed.**

**Rust** (`rust-toolchain.toml`):

```toml
[toolchain]
channel = "1.100.1"
components = ["rustfmt", "clippy"]
targets = ["aarch64-apple-darwin"]
profile = "minimal"
```

`Cargo.toml`: `edition = "2024"`, `rust-version = "1.95"` (the highest MSRV among
planned crates: sysinfo 0.40 needs 1.95; tauri 2.13 needs 1.92).
`.cargo/config.toml` at the **repo root** sets `[env] MACOSX_DEPLOYMENT_TARGET = "14.0"`
so every crate is compiled for the bundle's minimum version. Cargo looks for config
from the current directory upwards, so at the root it applies whether cargo runs in
`src-tauri/` or with `--manifest-path` from the root.

Crates used in M0 (the "Added by" column says which spec adds each one):

| Crate | Requirement | Added by | Why |
| --- | --- | --- | --- |
| `tauri` | `2.13` (features `tray-icon`, `image-png`) | 0001 | Shell. ≥ 2.12 fixes tray left-clicks being swallowed on macOS 27. Tauri 3 is alpha; stay on 2.x. |
| `tauri-build` | `2.8` | 0001 | Build script |
| `tauri-plugin-log` | `2.10` | 0001 | Local log file for diagnosing problems; no network |
| `serde` / `serde_json` | `1` | 0001 | IPC DTOs |
| `log` | `0.4` | 0001 | Logging facade |
| `tauri-nspanel` | `2.1.1` (crates.io, not git) | 0002 | Non-activating panel. 2.1.1 fixes the style-mask abort and "panel focuses like a window on macOS 27". Turns on tauri's `macos-private-api` itself. |
| `objc2` | `0.6.5` | 0002 | AppKit calls (status item label, frames, screens) |
| `objc2-foundation` / `objc2-app-kit` | `0.3.2` | 0002 | Same versions tauri uses, so only one copy is built |

macOS-only crates go under `[target.'cfg(target_os = "macos")'.dependencies]`.
**`tray-icon` is not a direct dependency**: tauri 2.13 pulls 0.27, and another
version would add a second copy.

Not added:
- **Never** (ADR-0003, ADR-0005, ADR-0009): `aptabase`, `reqwest`, `objc2-web-kit`
  (only used for Pacebar's WebKit keep-alive), `tauri-plugin-autostart`, a
  hand-made `tokio` runtime.
- **Not yet**: `tauri-plugin-store` (settings, M3), `tauri-plugin-notification`
  (M4), `tauri-plugin-updater` and `tauri-plugin-process` (M6),
  `tauri-plugin-opener` (when a link is opened, M3/M5).

Lints in `Cargo.toml`:

```toml
[lints.rust]
unsafe_op_in_unsafe_fn = "deny"

[lints.clippy]
undocumented_unsafe_blocks = "warn"   # every `unsafe` gets a `// SAFETY:` line
```

**JavaScript** (`package.json`). Bun installs packages and runs scripts; Vitest
itself runs on Node.

| Package | Range | Notes |
| --- | --- | --- |
| `react`, `react-dom` | `^19.3` | |
| `@types/react`, `@types/react-dom` | `^19.3` | React ships no type declarations |
| `@tauri-apps/api` | `~2.13.0` | Same minor as the crate |
| `tailwindcss`, `@tailwindcss/vite` | `^4.3` | Panel styling from day one |
| `typescript` | `^7.0` | Native compiler; only `tsc --noEmit` is used. `^7.1` would not install before 2026-12-25: its only stable release, 7.1.2, is younger than 7 days. `^7.0` installs 7.0.2 now and moves to 7.1.x later. Fallback if a tool needs the old JS API: `6.0.3`. |
| `vite` | `^8.4` | |
| `@vitejs/plugin-react` | `^6.3` | Needs vite 8 |
| `vitest` | `^5.1` | Needs Node ≥ 22.12 |
| `jsdom` | `^31.2` | Needs Node ≥ 24.15 (or ≥ 22.22.2). `^31.2`, not `^31.3`: see §9 |
| `@testing-library/react` | `^16.3` | |
| `@testing-library/dom` | `^10.4` | Required peer of the two above and below |
| `@testing-library/jest-dom` | `^8.0` | Imported as `@testing-library/jest-dom/vitest` |
| `@tauri-apps/cli` | `~2.13.1` | `bun tauri …` |

`"engines": { "node": ">=24.15" }` and `.node-version` = `24`. On the owner's Mac:
Node 26.9 is fine; Bun 1.4.3 must be upgraded to the pinned 1.4.5.

Scripts:

```json
{
  "dev": "vite",
  "build": "tsc --noEmit && vite build",
  "typecheck": "tsc --noEmit",
  "test": "vitest run",
  "test:watch": "vitest",
  "tauri": "tauri"
}
```

`test` is `vitest run` (one pass, also locally). Pacebar's plain `vitest` starts in
watch mode.

**TypeScript** (one `tsconfig.json`, no project references):
- Options: `target ES2022`, `module esnext`, `moduleResolution bundler`,
  `jsx react-jsx`, `strict`, `noUnusedLocals`, `noUnusedParameters`,
  `noFallthroughCasesInSwitch`, `noUncheckedIndexedAccess`, `isolatedModules`,
  `resolveJsonModule`, `noEmit`, `skipLibCheck`.
- **Why `skipLibCheck`.** Vite's and Vitest's own `.d.ts` files reference Node
  types (`node:http`, `NodeJS`), and `@types/node` is only an optional peer. Without
  the option, `tsc` fails inside `node_modules` (checked with TypeScript 7.1.2 on
  2026-12-20). Our own code is still fully checked.
- `paths { "@/*": ["./src/*"] }` with no `baseUrl` (TypeScript 7 rejects it).
- `types: ["vite/client"]`. TypeScript 7 defaults `types` to `[]`.
- `include: ["src", "vite.config.ts"]`, so tests and the Vite config are
  type-checked too (Pacebar excludes tests).
- No `vitest/globals`: tests import `describe`, `it` and `expect` from `"vitest"`.
  The jest-dom matchers come from `src/test/setup.ts`, which is part of the program.

**Vite / Vitest** (`vite.config.ts`, `defineConfig` from `vitest/config`):
- Server: port 1420 with `strictPort`, `clearScreen: false`,
  `envPrefix: ["VITE_", "TAURI_ENV_"]`, `server.watch.ignored: ["**/src-tauri/**"]`.
- Alias `@` → `"/src"` (root-relative, which Vite resolves against the project
  root; no Node APIs, so no Node types are needed).
- No `process.env` or other Node APIs in `vite.config.ts`.
- Test block: `environment: "jsdom"`, `setupFiles: ["./src/test/setup.ts"]`,
  `include: ["src/**/*.test.{ts,tsx}"]`, `clearMocks`, `restoreMocks`.
- No coverage threshold in M0. The health engine is tested in Rust (M2).

`src/test/setup.ts`:
- `import "@testing-library/jest-dom/vitest"`
- `afterEach(cleanup)`
- a `matchMedia` stub
- `vi.mock` of `@tauri-apps/api/core` (`invoke`) and `@tauri-apps/api/event`
  (`listen`), so components render outside Tauri

### 3.4 Supply chain

- `bunfig.toml`: `[install] minimumReleaseAge = 604800` (seconds = 7 days) and
  `minimumReleaseAgeExcludes = []`. Any exclusion needs a comment with the reason
  (e.g. a security fix) and the date it can be removed.
- `bun.lock` and `src-tauri/Cargo.lock` are committed. CI installs with
  `bun install --frozen-lockfile` and runs cargo with `--locked` (SPEC-0003).
- Dependabot is configured in SPEC-0003.

### 3.5 `tauri.conf.json` and security baseline (NFR-4, NFR-8)

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "Breathbar",
  "version": "0.0.0",
  "identifier": "io.github.guilhermeeng99.breathbar",
  "build": {
    "devUrl": "http://localhost:1420",
    "frontendDist": "../dist",
    "beforeDevCommand": "bun run dev",
    "beforeBuildCommand": "bun run build"
  },
  "app": {
    "withGlobalTauri": false,
    "windows": [
      { "label": "main", "title": "Breathbar", "width": 360, "height": 200, "resizable": false }
    ],
    "security": {
      "csp": {
        "default-src": "'self'",
        "script-src": "'self'",
        "style-src": "'self'",
        "img-src": "'self' data:",
        "font-src": "'self'",
        "connect-src": "ipc: http://ipc.localhost",
        "object-src": "'none'",
        "base-uri": "'none'",
        "form-action": "'none'",
        "frame-ancestors": "'none'"
      },
      "freezePrototype": true
    }
  },
  "bundle": {
    "active": true,
    "targets": ["app"],
    "icon": ["icons/32x32.png", "icons/128x128.png", "icons/128x128@2x.png", "icons/icon.icns", "icons/icon.png"],
    "macOS": { "minimumSystemVersion": "14.0" }
  }
}
```

- In M0 the window is a normal window, so this spec can be checked on its own.
  SPEC-0002 turns it into the hidden panel.
- **CSP only applies to built apps.** `bun tauri dev` loads the page straight from
  Vite, so no CSP is applied there on macOS. That is why there is no `devCsp`. The
  production CSP is checked on `bun tauri build --debug`, which embeds the assets,
  applies the CSP and keeps Web Inspector available. Tauri adds `'nonce-…'` and
  hash sources to `script-src`/`style-src` at build and run time. That is expected.
- **`freezePrototype`** blocks a class of prototype-pollution attacks, but it can
  break libraries that assign `toString` and similar properties onto plain objects.
  jsdom does not run it. So every spec that adds a frontend dependency repeats
  AC-7 on a built app.
- No remote origin anywhere. The updater (M6) is called from Rust, not the WebView.
  `assetProtocol` stays off.
- **Capabilities, least privilege.** `build.rs` declares an app ACL manifest:
  `tauri_build::try_build(Attributes::new().app_manifest(AppManifest::new().commands(&[])))`.
  With an empty list this registers no app ACL yet. The gate turns on when
  SPEC-0002 lists its three commands, and from then on every custom command must
  be granted in a capability.
- `capabilities/main.json` applies to window `main` only and grants
  `core:event:allow-listen` and `core:event:allow-unlisten`, nothing else. Nothing
  listens in SPEC-0001 yet. The grants come early so the capability's shape is set
  once, and SPEC-0002's `panel:shown` listener needs them.
- **No `core:default`**: window show, hide and resize happen in Rust.
- No telemetry, analytics plugin, local HTTP server or `reqwest` (ADR-0005).

`src-tauri/Info.plist` (Tauri merges it into the bundle):
`CFBundleLocalizations = ["pt-BR", "en"]` and `CFBundleDevelopmentRegion = "en"`.
Declaring the localizations is what lets the WebView report the user's languages
(see §3.8).

### 3.6 Logging

```rust
tauri_plugin_log::Builder::new()
    .clear_targets()
    .targets([
        Target::new(TargetKind::Stdout),
        Target::new(TargetKind::LogDir { file_name: None }),
    ])
    .max_file_size(5_000_000)
    .rotation_strategy(RotationStrategy::KeepSome(1))   // not KeepOne: that deletes the old log
    .level(if cfg!(debug_assertions) { LevelFilter::Debug } else { LevelFilter::Info })
    .level_for("tao", LevelFilter::Warn)
    .level_for("wry", LevelFilter::Warn)
    .build()
```

- Logs go to `~/Library/Logs/io.github.guilhermeeng99.breathbar/` and are kept as
  the active file plus one archive, up to 5 MB each.
- **No user data at `Info` or above.** Paths under the home folder and process
  names go to `Debug`, so the default log can be shared in a bug report.

### 3.7 App icon (placeholder until Q2)

> The placeholder "B" was replaced on 2026-12-22 by
> [SPEC-0027](SPEC-0027-app-icon.md); the file rules below still apply.

- Source: `src-tauri/icons/source/app-icon.svg`, a rounded square with a "B" drawn
  as a **path**, not `<text>`. Text would render with whatever fonts each machine
  has.
- Generated with `bun tauri icon src-tauri/icons/source/app-icon.svg`.
- Keep only the five files listed in `bundle.icon`, and delete the rest the command
  writes (`icon.ico`, `Square*Logo.png`, `StoreLogo.png`, `android/`, `ios/`).
- Commit the generated files. Tauri reads `icons/icon.png` at compile time, so CI
  needs them.
- The README marks the icon as a placeholder.

### 3.8 i18n (first slice of NFR-6)

- Locale files: `locales/pt-BR.json` and `locales/en.json`, nested JSON with English
  camelCase keys. First keys: `app.name`, `panel.placeholder` ("Em breve: como está
  o seu Mac." / "Coming soon: how your Mac is doing.").
- `pickLocale(languages: readonly string[])` in `src/lib/i18n.ts`:
  - Looks only at the **first** preferred language.
  - `pt` or `pt-*` gives `"pt-BR"`; anything else, or an empty list, gives `"en"`.
  - This matches FR-61's "system default".
  - The input is `navigator.languages`.
- `t(key, vars?)` replaces `{name}` placeholders. For a missing key it returns the
  key and calls `console.error`, so the gap is visible and never silently hidden.
- M1 moves the choice to Rust (`NSLocale.preferredLanguages`, same rule) so the
  tooltip and the panel never disagree. The rule and the files stay the same.

## 4. Acceptance criteria

Manual checks run on the owner's Mac (macOS 27, Apple Silicon). Results go in §7.

- [x] AC-1: On a clean clone, `bun install --frozen-lockfile` and then
      `bun tauri dev` open a window showing "Breathbar", with no errors in the
      terminal.
- [x] AC-2: `bun run typecheck`, `bun run test` and `bun run build` pass.
- [x] AC-3: In `src-tauri/`, these pass: `cargo fmt --check`,
      `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`.
- [x] AC-4: `bun tauri build` produces `Breathbar.app`, and in it:
      - `plutil -p Contents/Info.plist` shows
        `CFBundleIdentifier = io.github.guilhermeeng99.breathbar`,
        `LSMinimumSystemVersion = 14.0` and both `CFBundleLocalizations`;
      - `lipo -archs Contents/MacOS/breathbar` prints `arm64`.
- [x] AC-5: With macOS set to Português (Brasil) the window shows the pt-BR
      placeholder. With English it shows the English one.
- [ ] AC-6: On a `bun tauri build --debug` app, in Web Inspector:
      - `window.__TAURI__` is undefined;
      - the delivered CSP equals §3.5, except for Tauri-added `'nonce-…'` and
        `'sha256-…'` sources;
      - no remote origin appears.
- [ ] AC-7: On the same build, the console shows no CSP violation and no uncaught
      `TypeError` at load (the `freezePrototype` check).
- [x] AC-8: In the console, `await window.__TAURI_INTERNALS__.invoke("plugin:window|close")`
      rejects with a "… not allowed …" error, and the window stays open (core
      commands are not granted). `__TAURI_INTERNALS__` is always injected; it is
      what `@tauri-apps/api` uses.
- [x] AC-9: One check that `bun install` refuses a version younger than 7 days, for
      example `bun add typescript@7.1.2` before 2026-12-25. Result recorded in the
      devlog.
- [x] AC-10: Unit tests cover `pickLocale` and `t`:
      - `["pt-BR"]`, `["pt-PT"]` and `["pt"]` give pt-BR;
      - `["en-US", "pt-BR"]` and `["fr"]` give en;
      - an empty list gives en;
      - placeholder replacement;
      - a missing key returns the key and logs an error.
- [x] AC-11: `panel-app.test.tsx` renders the placeholder in both languages.
- [x] AC-12: No source file is over about 400 lines (NFR-10), and the keep-alive and
      telemetry checks are clean:
      - `rg -n "aptabase|reqwest|backgroundThrottling|beginActivity|NSAppSleepDisabled|inactiveSchedulingPolicy|\"csp\": null" src src-tauri/src src-tauri/tauri.conf.json src-tauri/capabilities`
        finds nothing;
      - `cargo tree -i reqwest --target aarch64-apple-darwin -e normal` reports no
        match.
- [x] AC-13: A release build writes its log to
      `~/Library/Logs/io.github.guilhermeeng99.breathbar/`.

## 5. Test plan

| AC | How verified | Automated? |
| --- | --- | --- |
| AC-1, AC-4, AC-5, AC-13 | manual | no |
| AC-2, AC-3 | locally now; CI runs them from SPEC-0003 on | locally / yes |
| AC-6, AC-7, AC-8 | manual, Web Inspector on `bun tauri build --debug` | no |
| AC-9 | manual, once | no |
| AC-10 | `src/lib/i18n.test.ts` | yes |
| AC-11 | `src/app/panel-app.test.tsx` | yes |
| AC-12 | review plus the two commands | partly |

## 6. Risks and open questions

- **TypeScript 7 is new** (native compiler). If an editor or tool breaks, fall back
  to `typescript@6.0.3` and record it in §9.
- **Release-age delay.** A range whose only stable match is younger than 7 days
  cannot be installed. Today that would be `typescript@^7.1`, which is why the
  range is `^7.0`. Every range is re-checked on the day of implementation.
- **The WebView's language list** depends on the bundle declaring its
  localizations (§3.5). If AC-5 fails anyway, pass the locale from Rust
  (`NSLocale.preferredLanguages`) now instead of in M1.
- **The placeholder icon** may end up in screenshots. It is replaced in M1 (Q2).
- **Q3 (bundle identifier)** is proposed here. Approving this spec settles it.

## 7. Verification

Run on 2026-12-20 on the owner's Mac (macOS 27.0.1, Apple Silicon), with Bun 1.4.5
(through `npx bun@1.4.5`; the installed Bun is 1.4.3), Node 26.9 and Rust 1.100.1.

| AC | Result |
| --- | --- |
| AC-1 | ✅ `bun install --frozen-lockfile` → 111 packages. `bun tauri dev`: Vite ready, app started, no errors. The dev window (360×200) exists. The unbundled dev binary could not be captured on screen, so its content was checked on the bundles below, which run the same frontend. |
| AC-2 | ✅ `typecheck`, `test` (2 files, 23 tests) and `build` pass. |
| AC-3 | ✅ `cargo fmt --check`, `clippy --all-targets --locked -D warnings` and `test --locked` pass. |
| AC-4 | ✅ `CFBundleIdentifier = io.github.guilhermeeng99.breathbar`, `LSMinimumSystemVersion = 14.0`, `CFBundleLocalizations = [pt-BR, en]`. `lipo -archs` gives `arm64`, binary `minos 14.0`. Signature is ad-hoc, as expected until SPEC-0024. |
| AC-5 | ✅ English with the system in en-US. Portuguese with the app launched as `--args -AppleLanguages "(pt-BR)"`, which overrides the preferred languages for that app only. The system language itself was not changed. |
| AC-6 | ◐ Partly. On a `--debug` bundle, a temporary in-page probe (not committed) showed: `window.__TAURI__` is `undefined`; `fetch("https://example.com/")` is blocked (`connect-src` violation); an injected inline script is blocked (`script-src-elem` violation). The literal header text was not read: Web Inspector could not be opened from automation. Re-checked by hand in SPEC-0002 AC-19. 2026-12-20, O-7 follow-up: still **open** (owner). Agent part re-run on `main` `5052245` with `tauri build --debug --no-bundle -- --locked` (not launched): the config embedded in the debug binary (`strings`) has exactly the ten §3.5 directives and values and nothing else; `withGlobalTauri` is `false`; the built `dist/` contains no `__TAURI__` reference and no remote origin (the only URL strings are XML namespace URIs, React's error-docs link and a Tailwind banner comment, none loaded). Missing: the **delivered** header read in Web Inspector (Network › document › Content-Security-Policy) and `window.__TAURI__` typed in its console. Needs the owner: Web Inspector is opened by right-click › Inspect, which automation cannot do here (§8); SPEC-0002 AC-19 has the same session in the owner checklist. |
| AC-7 | ◐ Partly. `Object.isFrozen(Object.prototype)` is `true`. The page rendered normally, and the probe saw no errors after load. The console itself was not inspected (same reason as AC-6). 2026-12-20, O-7 follow-up: still **open** (owner, same Web Inspector session as AC-6 and SPEC-0002 AC-19). Missing: the Console at load showing no CSP violation and no uncaught `TypeError`. |
| AC-8 | ✅ `__TAURI_INTERNALS__.invoke("plugin:window|close")` rejects with "window.close not allowed. Permissions associated with this command: core:window:allow-close…". |
| AC-9 | ✅ `bun add typescript@7.1.2` fails with "blocked by minimum-release-age: 604800 seconds"; `typescript@7.0.2` installs. |
| AC-10 | ✅ `i18n.test.ts`: `pickLocale` cases (pt-BR, pt-PT, pt, mixed case, en-US first, fr, "ptx", empty), translation, placeholders through `t` and through `interpolate`, missing keys, inherited keys (`__proto__`, `constructor`, …). |
| AC-11 | ✅ `panel-app.test.tsx` renders both languages. |
| AC-12 | ✅ Largest source file is 60 lines. The keep-alive/telemetry `rg` finds nothing. `cargo tree -i reqwest` → "nothing to print". `cargo tree -d` shows one version each of objc2 0.6.5, objc2-app-kit 0.3.2, objc2-foundation 0.3.2 and tray-icon 0.27.0. |
| AC-13 | ✅ `~/Library/Logs/io.github.guilhermeeng99.breathbar/Breathbar.log` gets `Breathbar 0.0.0 started`. |

Bundle sizes: release `Breathbar.app` 10.4 MB, debug 31.8 MB. Frontend bundle
220 kB JS (69 kB gzip) and 10.8 kB CSS.

## 8. Implementation log

- **Done:**
  - Scaffold as in §3: Tauri 2.13.1, React 19.3.1, TypeScript 7.0.2, Vite 8.4.2,
    Vitest 5.1.2, Tailwind 4.3.5.
  - Strict CSP and a capability with only event permissions.
  - Log plugin with rotation.
  - Placeholder icon generated from an SVG path.
  - i18n with `pickLocale`, `createTranslator` (returns `t`) and `interpolate`.
- **Problems → solutions:**
  - jsdom 31.3.0 was 30 minutes short of the 7-day delay at install time. Used
    `^31.2` (see §9).
  - `bun tauri icon` writes many extra files (Windows, Android, iOS). Deleted them
    and kept the five in `bundle.icon`.
  - Web Inspector could not be opened from automation (no right-click in the
    background; the debug shortcut did nothing). The CSP and permission checks ran
    as a temporary probe instead: `webview.eval` on page load, writing the results
    into the page. That code was removed and is not committed.
  - The log shows `web content process terminated` at `Debug` level at every debug
    start, including runs that render fine. It is harmless startup noise from
    WebKit.
  - A code review found that the key lookup followed the prototype chain, so
    `__proto__.__proto__.x` would throw. It now reads own properties only, with tests.
- **Follow-ups:**
  - Bump jsdom to `^31.3` with the first Dependabot PR.
  - Read the literal CSP header in Web Inspector during SPEC-0002 (AC-19).

## 9. Changes to this spec

| Date | Change | Why |
| --- | --- | --- |
| 2026-12-20 | jsdom range `^31.2` instead of `^31.3`: 31.3.0 (published 2026-12-13T09:27Z) was under 7 days old at install (08:57Z). `t` is the function returned by `createTranslator(locale, catalog?)`; the catalog can be injected for tests | Found during implementation and review |
| 2026-12-20 | Second review: `skipLibCheck` (verified with tsc), root-relative alias, `.cargo/config.toml` at the root, AC-8 command, app-ACL wording | Second review |
| 2026-12-20 | Revised after an independent review: tauri.conf.json written out, minimum macOS version, TypeScript range and `types`, React types, log rotation API, CSP checked on `--debug` builds, PR ownership with SPEC-0002/0003, locale source | Review found these gaps before implementation |
| 2026-12-20 | O-7 follow-up: status set from Done to "In progress (owner checks pending: AC-6, AC-7 …)". AC-6 and AC-7 re-examined: the embedded CSP and the built frontend were re-checked by the agent (§7), but both ACs need Web Inspector, so they stay open for the owner's Web Inspector session (with SPEC-0002 AC-19) | Requirements sweep v1.0: a spec with an open AC must not say Done |
