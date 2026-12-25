# ADR-0012: Windows and Linux, from the same repository, without touching macOS

- **Status:** Accepted (autonomous mode, 2026-12-25)
- **Date:** 2026-12-25
- **Extends:** [ADR-0008](0008-platform-target.md) (macOS stays 14+ on Apple Silicon)

## Context

The owner asked for Breathbar on Windows and Linux on 2026-12-25, so that friends
can use and test it, with one condition: it must not harm the Mac in any way.
[ADR-0008](0008-platform-target.md) and the [vision](../../product/vision.md) said
"macOS only (for now)".

A reading of the whole code showed that the health engine, the notification
policy, the scan rules, the panel DTOs and the React panel are already free of
macOS calls. What is tied to macOS is the edge: the sampler, the process reader,
quit, the tray and panel window, the directory reader, launch at login and the
packages. Nobody on the project has a Windows or Linux desktop, so the only
proof before a friend's computer is continuous integration.

## Decision

1. **One repository, one product, one version number.** The same Rust core, React
   panel, locale files and specs serve the three systems. No fork.
2. **macOS code stays where it is.** Windows and Linux code goes into sibling files
   behind `cfg(target_os)` (`memory.rs` stays; `memory_windows.rs` and
   `memory_linux.rs` are new). Shared code changes only when a rule must be shared,
   in its own pull request, with the macOS tests unchanged.
3. **Targets of the first version:** Windows 10 22H2 and Windows 11, x64; Linux
   x86_64 with glibc 2.35 or later (Ubuntu 22.04, Mint 21, Debian 12, Fedora, Arch),
   GNOME and KDE first, X11 and Wayland. No ARM64 yet.
4. **An unknown value is said to be unknown.** Where a system has no equivalent
   (heat on Windows, the app in front on Wayland), the rule that needs it stays
   quiet. We never fill the gap with a guess that can become a false alarm.
5. **No administrator or root rights at run time**, no new network call.
6. **Free and unsigned.** Windows gets a per-user NSIS installer, Linux an AppImage
   and a `.deb`. No paid certificate ([ADR-0011](0011-free-distribution-self-signed.md)
   still holds). The install guide says honestly that Windows will warn, and never
   tells anyone to turn a protection off.
7. **Previews first.** The first packages for friends have updates turned off. The
   updater and a joint release come later, in their own spec, because all systems
   would share one `latest.json` and a wrong entry would also stop updates on every
   installed Mac.
8. **System libraries:** on Windows `windows` (0.62), `windows-registry` and `png`
   (icons); on Linux `libc`, `gio`, `gtk` (icons, app in front), `x11-dl` (asking X11
   windows to close) and `rustix` (reading folders without following a link and without
   `unsafe` of ours); on both `dirs` (known folders). All are already in `Cargo.lock`
   through Tauri and go only into the Windows and Linux blocks of `Cargo.toml`. New crates
   only for what these cannot do: `tauri-plugin-single-instance`, and `ksni` through the
   `linux-ksni` feature of Tauri. macOS links none of them.

## Consequences

- Continuous integration gets two jobs, **Windows** and **Linux**. They are not
  required checks until the owner decides so, and then only by editing the ruleset.
- Every pull request that touches shared code has to prove that macOS did not
  change ([SPEC-0030](../../specs/SPEC-0030-windows-and-linux-foundation.md) §3.2).
- [ADR-0005](0005-no-telemetry.md) holds for Breathbar itself. On Windows the panel
  is drawn by Microsoft's WebView2, which follows the diagnostic data settings of
  Windows; the guide says so.
- [ADR-0009](0009-launch-at-login-smappservice.md) stays macOS only. Windows uses the
  per-user `Run` key and Linux an XDG autostart file, with no plugin.
- Tray, focus, fonts and notifications can only be judged on real computers. Until a
  friend confirms them, the documents say "not tested on a real computer".
- Rows and levels can differ from what another monitor shows, because each system
  counts memory in its own way. The [health model](../../product/health-model.md) says
  which number is used on each one.

## Alternatives considered

- **A separate app or fork for each system** — three products to keep in step.
- **Move the macOS code into a `platform/` folder** — a cleaner tree, but a large diff
  in code that works, for no gain on the Mac.
- **Electron or a native app per system** — heavier, or three user interfaces.
- **Flatpak and Snap packages** — the sandbox hides other programs, which is what
  Breathbar measures.
- **MSI** — normally installs for the whole computer and asks for administrator rights.
- **`.rpm`** — Fedora accepted a change that makes it refuse unsigned packages. Fedora
  users take the AppImage.
