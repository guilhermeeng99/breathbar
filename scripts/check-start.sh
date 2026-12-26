#!/usr/bin/env bash
# Starts a built Breathbar on a CI computer and fails when it does not stay open
# (SPEC-0030 §3.7) or does not open, hide and find its first copy as SPEC-0033
# says. A panic in `setup` passes every test and every build.
#
#   scripts/check-start.sh <debug program> [seconds] [folder for pictures]
#
# With a folder, it also saves what the screen shows: the start as a person sees
# it, then the panel and Settings, light and dark, so that somebody without such a
# computer can look at them. Only for CI: it starts the app for real, changes the
# colours of the desktop, and on Linux brings a window manager.
set -euo pipefail

program="$1"
seconds="${2:-20}"
pictures="${3:-}"
here="$(cd "$(dirname "$0")" && pwd)"
logs="$(mktemp -d)"
case "$(uname -s)" in
  Linux) system=linux ;;
  MINGW* | MSYS*) system=windows ;;
  *) echo "only for the CI computers with Windows and Linux" >&2; exit 2 ;;
esac

app=
second=
log=
helpers=()
# What the next program gets, such as --login.
arguments=()
# Ends a program of this script. A signal of the shell may not reach a program of
# Windows, nor its web view.
end() {
  if [ "$system" = windows ] && [ -r "/proc/$1/winpid" ]; then
    taskkill //F //T //PID "$(cat "/proc/$1/winpid")" >/dev/null 2>&1 || true
  fi
  kill "$1" 2>/dev/null || true
}
# Ends what this script started, nothing else.
cleanup() {
  for pid in $app $second ${helpers[@]+"${helpers[@]}"}; do end "$pid"; done
}
trap cleanup EXIT

fail() {
  echo "--- the log of the app"
  cat "$log"
  echo "FAIL: $1"
  exit 1
}

desktop() { powershell -NoProfile -ExecutionPolicy Bypass -File "$(cygpath -w "$here/check-start.ps1")" "$@"; }

# start <name> [VARIABLE=value ...]
start() {
  log="$logs/$1.log"
  shift
  (
    export RUST_BACKTRACE=1
    for pair in "$@"; do export "${pair?}"; done
    exec "$program" ${arguments[@]+"${arguments[@]}"}
  ) >"$log" 2>&1 &
  app=$!
}

# The app must live for so many seconds, without a panic in any thread.
lives() {
  for _ in $(seq "$1"); do
    sleep 1
    if ! kill -0 "$app" 2>/dev/null; then
      wait "$app" && code=0 || code=$?
      app=
      fail "the app closed by itself (exit code $code)"
    fi
  done
  ! grep -q "panicked at" "$log" || fail "a thread of the app panicked"
}

stop() {
  end "$app"
  wait "$app" 2>/dev/null || true
  app=
  # The web view and the name on the bus go a moment later.
  sleep 2
}

picture() {
  [ -n "$pictures" ] || return 0
  mkdir -p "$pictures"
  local file="$pictures/$1.png"
  if [ "$system" = linux ]; then
    import -window root "$file" || echo "no picture of $1"
  else
    desktop -Picture "$(cygpath -aw "$file")" || echo "no picture of $1"
  fi
}

# How often a text is in the log so far.
count() { grep -cF "$1" "$log" || true; }

# more <text> <count before> <what it means>
more() {
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    [ "$(count "$1")" -gt "$2" ] && { echo "ok: $3"; return; }
    sleep 1
  done
  fail "not seen in the log: $3"
}

# Whether the panel is open now, by the last line about it.
is_open() { grep -E "panel: (shown|hidden)" "$log" | tail -1 | grep "shown" >/dev/null; }

# Whether the desktop shows the window of the panel: what counts for a person.
on_screen() {
  if [ "$system" = linux ]; then
    wmctrl -l | grep " Breathbar$" >/dev/null
  else
    desktop -Visible Breathbar
  fi
}

# As the close button or Alt+F4 does.
ask_to_close() {
  on_screen || fail "the log says that the panel is open, and no window is there"
  if [ "$system" = linux ]; then
    # The window manager then asks the window.
    wmctrl -F -c Breathbar
  else
    desktop -CloseWindow Breathbar
  fi || fail "the window cannot be asked to close"
}

# A second start, which has to end by itself.
start_again() {
  "$program" >"$logs/second.log" 2>&1 &
  second=$!
  for _ in $(seq 20); do
    kill -0 "$second" 2>/dev/null || break
    sleep 1
  done
}

# The first copy has to end by itself, without an error.
ends() {
  for _ in $(seq 15); do
    kill -0 "$app" 2>/dev/null || break
    sleep 1
  done
  if kill -0 "$app" 2>/dev/null; then fail "it stays, and nobody can reach it: $1"; fi
  wait "$app" || fail "it ended with an error: $1"
  app=
  echo "ok: $1"
}

# light or dark, for the page and, on Windows, for the taskbar.
theme() {
  if [ "$system" = windows ]; then
    desktop -Theme "$1"
    return
  fi
  # WebKitGTK reads the variable, GTK the file.
  export XDG_CONFIG_HOME="$logs/config"
  mkdir -p "$XDG_CONFIG_HOME/gtk-3.0"
  if [ "$1" = dark ]; then
    export GTK_THEME=Adwaita:dark
    printf '[Settings]\ngtk-application-prefer-dark-theme=1\n' >"$XDG_CONFIG_HOME/gtk-3.0/settings.ini"
  else
    export GTK_THEME=Adwaita
    printf '[Settings]\ngtk-application-prefer-dark-theme=0\n' >"$XDG_CONFIG_HOME/gtk-3.0/settings.ini"
  fi
}

# A desktop has both: a frame for normal windows, and transparent margins.
if [ "$system" = linux ]; then
  for helper in "openbox" "picom --backend xrender --config /dev/null"; do
    if command -v "${helper%% *}" >/dev/null; then
      $helper >/dev/null 2>&1 &
      helpers+=($!)
    fi
  done
  sleep 1
fi

if [ "$system" = linux ]; then
  export XDG_DATA_HOME="$logs/data"
  # A desktop without a tray opens the panel at every start, so only one with a
  # tray shows the first run. CI has none: the debug build is told that it has.
  echo "=== the first run, on a desktop with a tray"
  start first BREATHBAR_TRAY=yes
  lives 5
  more "panel: shown" 0 "the first run opens the panel (FR-1)"
  stop
  opens="a desktop without a tray gets the window"
else
  opens="the first run opens the panel (FR-1)"
fi

echo "=== a start by hand"
start start
lives "$seconds"
more "panel: shown" 0 "$opens"
is_open || fail "the panel closed by itself"
picture start

hidden="$(count "panel: hidden")"
ask_to_close
more "panel: hidden" "$hidden" "a request to close hides the panel"
for _ in 1 2 3 4 5; do on_screen || break; sleep 1; done
if on_screen; then fail "the window is still there after the panel was hidden"; fi
lives 3

shown="$(count "panel: shown")"
start_again
if kill -0 "$second" 2>/dev/null; then fail "a second start stays open too"; fi
wait "$second" || fail "the second start ended with an error"
second=
lives 1
more "panel: shown" "$shown" "a second start opens the panel of the first copy and ends"

if [ "$system" = linux ]; then
  # The icon as a desktop asks for it, and the click that a desktop sends.
  bus() { gdbus call --session --dest "$1" --object-path "$2" --method "$3" "${@:4}"; }
  item="$(bus org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus.ListNames |
    grep -o "org.kde.StatusNotifierItem-$app-[0-9]*" | head -1 || true)"
  [ -n "$item" ] || fail "the icon is not on the session bus"
  for property in Id Title Status; do
    echo "icon, $property: $(bus "$item" /StatusNotifierItem org.freedesktop.DBus.Properties.Get \
      org.kde.StatusNotifierItem "$property")"
  done
  # click <what the panel has to do> <what is then true>
  click() {
    local clicks lines
    clicks="$(count "Up on the icon: Some($1)")"
    lines="$(count "panel: $2")"
    bus "$item" /StatusNotifierItem org.kde.StatusNotifierItem.Activate 1200 10 >/dev/null
    more "Up on the icon: Some($1)" "$clicks" "a click from the desktop reaches the panel"
    more "panel: $2" "$lines" "the panel is then $2"
  }
  click Hide hidden
  lives 1
  click Show shown
  lives 2
else
  # New icons are behind the arrow; the pictures below should show the glyph.
  desktop -ShowIcon breathbar || echo "the icon stays behind the arrow"
fi
echo "--- the log of the app"
cat "$log"
echo "---"
stop

echo "=== a later start by hand"
if [ "$system" = linux ]; then start later BREATHBAR_TRAY=yes; else start later; fi
lives 5
more "start: $system" 0 "the start came to its end"
lives 1
[ "$(count "panel: shown")" = 0 ] || fail "a later start opens the panel too"
echo "ok: a later start opens nothing"
stop

# A person starts it again because nothing seems to happen. On Windows the first
# copy may just be making its web view; no call may get lost at any moment.
for after in 0.4 1.0; do
  echo "=== a second start after $after s"
  arguments=(--login)
  start "early-$after"
  arguments=()
  sleep "$after"
  start_again
  if ! kill -0 "$app" 2>/dev/null; then
    echo "not checked: the second start was faster than the first"
    end "$second"
  elif kill -0 "$second" 2>/dev/null; then
    fail "a second start stays open too"
  else
    more "panel: shown" 0 "a second start after $after s opens the panel"
    grep -F "asked for before the start was over" "$log" || true
  fi
  wait "$second" 2>/dev/null || true
  second=
  stop
done

if [ "$system" = linux ]; then
  echo "=== without a session bus"
  nowhere="DBUS_SESSION_BUS_ADDRESS=unix:path=$logs/nowhere"
  start no-bus "$nowhere"
  lives 8
  more "panel: shown" 0 "it opens its window"
  ask_to_close
  ends "without a session bus the close button ends it"
  arguments=(--login)
  start no-bus-login "$nowhere"
  arguments=()
  ends "without a session bus a login start does not stay"
fi

if [ -n "$pictures" ]; then
  fixture="$here/../src/test/fixtures/snapshot-strained.json"
  [ "$system" = linux ] || fixture="$(cygpath -aw "$fixture")"
  for look in "light en" "dark pt-BR"; do
    read -r colours language <<<"$look"
    theme "$colours"
    common=("BREATHBAR_LOCALE=$language" "BREATHBAR_PANEL_FIXTURE=$fixture")
    views=("panel BREATHBAR_OPEN=panel BREATHBAR_TRAY=yes" "settings BREATHBAR_OPEN=settings")
    # A desktop without a tray gets a normal window (SPEC-0033 §3.6).
    [ "$system" = windows ] || views+=("window BREATHBAR_OPEN=panel BREATHBAR_TRAY=no")
    for view in "${views[@]}"; do
      read -r -a parts <<<"$view"
      name="${parts[0]}-$colours"
      echo "=== a picture: $name"
      start "$name" "${common[@]}" "${parts[@]:1}"
      lives 10
      grep -E "panel: (asked|shown)|settings window|ERROR|WARN" "$log" || true
      picture "$name"
      stop
    done
  done
fi
echo "ok: the app starts, stays open and is there only once"
