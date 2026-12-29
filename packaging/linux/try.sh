#!/bin/bash
# Tries the AppImage in a container of CI the way a person does: opens it, presses keys, takes pictures, and takes its
# speaker away. Usage: try.sh x11|wayland APPIMAGE PICTURES
#
# It installs packages and is root, so never run it on a computer that somebody uses. The display is Xvfb. For Wayland,
# Weston draws into it, and has its keyboard, so that the same key presses go through Wayland.
set -euo pipefail
[ -n "${CI:-}" ] || {
  echo "this is only for a container of CI" >&2
  exit 1
}
desktop=$1 appimage=$2 pictures=$3
here=$(cd "$(dirname "$0")" && pwd)
export HOME=/root/person XDG_RUNTIME_DIR=/tmp/runtime DISPLAY=:7 LANG=C.UTF-8
mkdir -p "$HOME" "$pictures" "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
log=$HOME/.local/state/Qaraoke/qaraoke.log
app=/opt/Qaraoke.AppImage
app_pid=
cp "$appimage" "$app"
chmod +x "$app"

fail() {
  echo "FAILED: $1" >&2
  import -window root "$pictures/failed.png" 2>/dev/null || true
  cat "$log" /tmp/app.log 2>/dev/null >&2 || true
  { pactl list short sinks; pactl list sink-inputs; pw-link -l; } >&2 2>/dev/null || true
  exit 1
}

# Usage: wait_for WHAT SECONDS COMMAND...
wait_for() {
  local what=$1 end=$((SECONDS + $2))
  shift 2
  until "$@"; do
    [ "$SECONDS" -lt "$end" ] || fail "no $what"
    sleep 0.2
  done
  echo "yes: $what"
}

add() {
  add_quietly "$@" || {
    tail -20 /tmp/add.log >&2
    fail "cannot install $*"
  }
}
add_quietly() {
  if command -v apt-get >/dev/null; then
    compgen -G "/var/lib/apt/lists/*Packages*" >/dev/null || apt-get update -q >/dev/null
    DEBIAN_FRONTEND=noninteractive apt-get install -qy --no-install-recommends "$@" >/tmp/add.log 2>&1
  else
    dnf install -qy --setopt=install_weak_deps=False "$@" >/tmp/add.log 2>&1
  fi
}

# What every desktop of the two systems has, and nothing else, so that a library that is not in the app is noticed.
has_its_libraries() {
  if command -v apt-get >/dev/null; then
    add libasound2t64 libfontconfig1 libxcb1 mesa-vulkan-drivers fuse3
  else
    add alsa-lib fontconfig libxcb mesa-vulkan-drivers fuse3
  fi
  (cd /tmp && "$app" --appimage-extract >/dev/null)
  local missing
  missing=$(ldd /tmp/squashfs-root/usr/bin/qaraoke | grep "not found" || true)
  [ -z "$missing" ] || fail "a library is not there: $missing"
  echo "yes: every library"
}

add_desktop() {
  local both=(openbox xdotool weston fontconfig pipewire wireplumber pulseaudio-utils wl-clipboard xclip)
  if command -v apt-get >/dev/null; then
    add "${both[@]}" xvfb x11-xkb-utils dbus pipewire-pulse imagemagick python3-dbus python3-gi x11-xserver-utils
  else
    add "${both[@]}" xorg-x11-server-Xvfb setxkbmap xkbcomp dbus-daemon pipewire-pulseaudio ImageMagick python3-dbus \
      python3-gobject-base xsetroot
  fi
}

paints_display() {
  xsetroot -solid "#ff00ff" 2>/dev/null
}

start_desktop() {
  # Without the last option, it forgets its colour when the program that set it ends.
  Xvfb :7 -screen 0 1600x900x24 -noreset >/tmp/xvfb.log 2>&1 &
  wait_for "display" 10 paints_display
  DBUS_SESSION_BUS_ADDRESS=$(dbus-daemon --session --fork --print-address)
  export DBUS_SESSION_BUS_ADDRESS
  python3 "$here/screensaver.py" >/tmp/display-on 2>/tmp/screensaver.log &
  pipewire >/tmp/pipewire.log 2>&1 &
  sleep 0.5
  wireplumber >/tmp/wireplumber.log 2>&1 &
  pipewire-pulse >/tmp/pulse.log 2>&1 &
  wait_for "sound server" 20 has_server
  add_speaker
}

has_server() {
  pactl info >/dev/null 2>&1
}

add_speaker() {
  speaker=$(pactl load-module module-null-sink sink_name=speaker sink_properties=device.description=Speaker)
  pactl set-default-sink speaker
}

# Usage: open_app KEYBOARD. Weston takes the keyboard when it starts.
open_app() {
  setxkbmap "$1"
  if [ "$desktop" = wayland ]; then
    printf '[shell]\nbackground-color=0xffff00ff\npanel-position=none\nlocking=false\n[core]\nidle-time=0\n' \
      >"$HOME/weston.ini"
    weston --backend=x11 --socket=wayland-7 --width=1600 --height=900 --config="$HOME/weston.ini" \
      >/tmp/weston.log 2>&1 &
    weston_pid=$!
    wait_for "Wayland" 10 test -S "$XDG_RUNTIME_DIR/wayland-7"
    WAYLAND_DISPLAY=wayland-7 "$app" >/tmp/app.log 2>&1 &
  else
    [ -n "${openbox_started:-}" ] || {
      openbox >/tmp/openbox.log 2>&1 &
      openbox_started=yes
    }
    "$app" >/tmp/app.log 2>&1 &
  fi
  app_pid=$!
  wait_for "window" 30 has_window
  xdotool mousemove 800 450 click 1
  sleep 1
}

# The app is dark, and all around it is pink.
colour() {
  import -window root -crop "1x1+$1+$2" -depth 8 txt:- | grep -o '#[0-9A-F]\{6\}' | head -1
}
has_window() {
  kill -0 "$app_pid" 2>/dev/null || fail "the app ended by itself"
  [ "$(colour 800 700)" != "#FF00FF" ] && [ "$(colour 800 700)" != "#000000" ]
}
fills_display() {
  local place
  for place in "0 0" "1599 0" "0 899" "1599 899"; do
    # shellcheck disable=SC2086 # two numbers
    [ "$(colour $place)" != "#FF00FF" ] || return 1
  done
}
does_not_fill_display() {
  ! fills_display
}

close_app() {
  kill "$app_pid"
  wait "$app_pid" 2>/dev/null || true
  [ -z "${weston_pid:-}" ] || {
    kill "$weston_pid"
    wait "$weston_pid" 2>/dev/null || true
    rm -f "$XDG_RUNTIME_DIR"/wayland-7*
  }
}

# Keys are the names of X, or the numbers of keys, which are the same in every layout.
press() {
  local key
  for key in "$@"; do
    xdotool key --delay 40 "$key"
  done
  sleep 0.7
}

picture() {
  kill -0 "$app_pid" 2>/dev/null || fail "the app ended by itself"
  import -window root "$pictures/$1.png"
  echo "picture: $1"
}

# Usage: looks_like ONE OTHER PART. Clocks and notices move, so one part in 200 may differ.
looks_like() {
  local points
  points=$(compare -metric AE -fuzz 5% "$pictures/$1.png" "$pictures/$2.png" null: 2>&1 || true)
  points=${points%% *}
  [ "$(printf '%.0f' "$points")" -lt $((1600 * 900 / 200)) ]
}

said() {
  [ "$(grep -c "$1" "$log" 2>/dev/null || true)" -ge "$2" ]
}
has_demo_song() {
  compgen -G "$HOME/.local/share/Qaraoke/Songs/*.kar" >/dev/null
}
display_is() {
  [ "$(tail -1 /tmp/display-on | cut -d ' ' -f 1)" = "$1" ]
}
copied() {
  if [ "$desktop" = wayland ]; then
    WAYLAND_DISPLAY=wayland-7 timeout 5 wl-paste --no-newline
  else
    timeout 5 xclip -o -selection clipboard
  fi
}
has_sound() {
  local loud
  loud=$(timeout 2 parec -d speaker.monitor --raw --format=s16le 2>/dev/null | tr -d '\0' | head -c 20000 | wc -c || true)
  [ "$loud" -ge 20000 ]
}

# How long the song is still heard after it was paused: the buffers of the app, of the server and of this recording. The
# server would keep two seconds if the app did not ask for less.
stops_at_once() {
  local late
  parec -d speaker.monitor --raw --format=s16le --rate=48000 --channels=1 --latency-msec=20 >/tmp/heard 2>/dev/null &
  local recorder=$!
  sleep 1.5
  xdotool key space
  sleep 2.5
  kill "$recorder"
  wait "$recorder" 2>/dev/null || true
  late=$(python3 - <<'PYTHON'
import array

with open("/tmp/heard", "rb") as recording:
    sound = recording.read()
heard = array.array("h", sound[: len(sound) // 2 * 2])
last = max((place for place, sample in enumerate(heard) if abs(sample) > 8), default=0)
print(2500 - (len(heard) - last) * 1000 // 48000 if last else 9999)
PYTHON
  )
  echo "after a pause, the song is heard for $late milliseconds"
  [ "$late" -lt 500 ] || fail "a new key would be heard too late"
  press space
  wait_for "sound after the pause" 10 has_sound
}

try_screens() {
  open_app us
  picture first-run
  press Return
  wait_for "demo song" 10 has_demo_song
  wait_for "speaker" 10 said "a speaker is open" 1
  wait_for "sound" 10 has_sound
  wait_for "display that stays on" 10 display_is on
  picture stage
  press F11
  wait_for "full screen" 10 fills_display
  picture full-screen
  press F11
  wait_for "window again" 10 does_not_fill_display
}

try_speaker() {
  local time
  stops_at_once
  for time in 1 2 3; do
    pactl unload-module "$speaker"
    wait_for "word about the lost speaker" 10 said "trouble: OutputLost" "$time"
    sleep 1
    # A server without a speaker plays into nothing. The song has to wait instead.
    ! said "a speaker is open" $((time + 1)) || fail "the song goes on into nothing"
    picture "speaker-lost-$time"
    add_speaker
    wait_for "speaker again" 10 said "a speaker is open" $((time + 1))
    wait_for "sound again" 10 has_sound
  done
  picture speaker-back
  press space
  wait_for "display that may go dark in a pause" 10 display_is over
  press Escape
}

try_thai() {
  local text
  press ctrl+2
  picture favourites
  press ctrl+1 ctrl+59
  picture settings
  close_app
  open_app th
  # The keys 2 and 3, and the one of the comma, as the layout Kedmanee has them.
  press ctrl+11
  picture favourites-with-thai-keys
  looks_like favourites favourites-with-thai-keys || fail "Ctrl and 2 do not open the favourites in Thai"
  press ctrl+10 ctrl+59
  picture settings-with-thai-keys
  looks_like settings settings-with-thai-keys || fail "Ctrl and the comma do not open the settings in Thai"
  press ctrl+59
  # น้ำใจ ที่รัก, by the places of the keys.
  press 32 43 26 60 40 65 46 32 30
  picture typed-thai
  press ctrl+38 ctrl+54
  text=$(copied)
  echo "typed: $text"
  [[ $text =~ ^[ก-๛\ ]{7,}$ ]] || fail "what was typed is not Thai: $text"
  echo "yes: Thai letters are in the search"
}

has_its_libraries
add_desktop
start_desktop
try_screens
try_speaker
try_thai
close_app
echo "the app works on $desktop"
