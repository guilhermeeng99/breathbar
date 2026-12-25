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
    exec "$program"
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

echo "=== a start by hand, the first one on this computer"
start start
lives "$seconds"
more "panel: shown" 0 "the first run opens the panel (FR-1)"
picture start

hidden="$(count "hide requested (Escape)")"
asked=1
if [ "$system" = linux ]; then
  # The window manager then asks the window, as for its close button.
  wmctrl -F -c Breathbar || asked=0
else
  desktop -CloseWindow Breathbar || asked=0
fi
if [ "$asked" = 1 ]; then
  more "hide requested (Escape)" "$hidden" "a request to close hides the panel"
  lives 3
else
  echo "not checked: no window to close was found"
fi

shown="$(count "panel: shown")"
"$program" >"$logs/second.log" 2>&1 &
second=$!
for _ in $(seq 20); do
  kill -0 "$second" 2>/dev/null || break
  sleep 1
done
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
  clicks="$(count "Up on the icon")"
  bus "$item" /StatusNotifierItem org.kde.StatusNotifierItem.Activate 1200 10 >/dev/null
  more "Up on the icon" "$clicks" "a click from the desktop reaches the panel"
  lives 2
else
  # New icons are behind the arrow; the pictures below should show the glyph.
  desktop -ShowIcon breathbar || echo "the icon stays behind the arrow"
fi
echo "--- the log of the app"
cat "$log"
echo "---"
stop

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
