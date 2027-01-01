#!/bin/bash
# Tries the AppImage in a container of CI the way a person does: opens it, presses keys, takes pictures, and takes its
# speaker and its microphone away. Usage: try.sh x11|wayland APPIMAGE PICTURES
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
  tail -n 40 "$log" /tmp/app.log /tmp/weston.log >&2 2>/dev/null || true
  { pactl list short sinks; pactl list short clients; pactl list sink-inputs; pactl list short sources; pactl list short source-outputs; pw-link -l; } >&2 2>/dev/null || true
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
    add "${both[@]}" xvfb x11-xkb-utils dbus pipewire-pulse libasound2-plugins imagemagick python3-dbus python3-gi x11-xserver-utils
  else
    add "${both[@]}" xorg-x11-server-Xvfb setxkbmap xkbcomp dbus-daemon pipewire-pulseaudio alsa-plugins-pulseaudio ImageMagick python3-dbus \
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
  start_server
}

start_server() {
  pipewire-pulse >>/tmp/pulse.log 2>&1 &
  server_pid=$!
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
    # The socket is there before Weston has started all of itself.
    sleep 2
    kill -0 "$weston_pid" || fail "Weston ended by itself"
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

is_running() {
  local result=0
  kill -0 "$app_pid" 2>/dev/null || {
    wait "$app_pid" || result=$?
    fail "the app ended by itself with $result"
  }
}

# The background of the app is `0B0B12`, and all around it is pink.
colour() {
  import -window root -crop "1x1+$1+$2" -depth 8 txt:- | grep -o '#[0-9A-F]\{6\}' | head -1
}
has_window() {
  is_running
  [ "$(colour 800 700)" = "#0B0B12" ]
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
# How large the window is: all that is not pink, with what the desktop draws around it.
window_size() {
  import -window root -transparent "#ff00ff" -trim -format "%wx%h" info:
}
has_window_size() {
  [ "$(window_size)" = "$1" ]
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

# Keys are the names of X, or the numbers of keys, which are the same in every layout. By its name, xdotool presses F11
# together with Alt on some systems.
f11=95
press() {
  local key
  for key in "$@"; do
    xdotool key --delay 40 "$key"
  done
  sleep 0.7
}

picture() {
  is_running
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
  loud=$(timeout 2 parec -d speaker.monitor --raw --format=s16le --latency-msec=50 2>/dev/null | tr -d '\0' | head -c 20000 | wc -c || true)
  [ "$loud" -ge 20000 ]
}

# PipeWire and PulseAudio take 64 connections for all programs together.
connections() {
  pactl list clients | grep -c 'application.name = "cpal-pulseaudio' || true
}
# Some, and not more than there were.
has_as_many_connections() {
  [ "$(connections)" -gt 0 ] && [ "$(connections)" -le "$1" ]
}
tell_connections() {
  echo "the app has $(connections) connections and $(find "/proc/$app_pid/task" -mindepth 1 -maxdepth 1 | wc -l) threads"
}

# How much sound the server keeps for the app, in bytes of two channels with four bytes each. It would be two seconds if
# the app did not ask for less, and a new key would be heard only after them.
keeps_little_sound() {
  local bytes
  bytes=$(pactl list sink-inputs | sed -n 's/.*pulse.attr.tlength = "\([0-9]*\)".*/\1/p' | head -1)
  echo "the server keeps $((${bytes:-0} / 8 / 48)) milliseconds"
  [ "${bytes:-0}" -gt 0 ] && [ "$bytes" -le $((48 * 8 * 60)) ]
}

try_screens() {
  local size
  open_app us
  picture first-run
  press Return
  wait_for "demo song" 10 has_demo_song
  wait_for "speaker" 10 said "a speaker is open" 1
  wait_for "sound" 10 has_sound
  wait_for "display that stays on" 10 display_is on
  picture stage
  size=$(window_size)
  echo "the window has $size"
  press "$f11"
  wait_for "full screen" 10 fills_display
  picture full-screen
  press "$f11"
  wait_for "window again" 10 does_not_fill_display
  # Weston leaves the size to the app.
  wait_for "size from before" 10 has_window_size "$size"
  picture window-again
}

try_speaker() {
  local time
  keeps_little_sound || fail "a new key would be heard too late"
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
  try_quick_speaker
  try_new_server
  try_microphone
  press space
  wait_for "display that may go dark in a pause" 10 display_is over
  press Escape
}

# As a USB device that resets: it is there again before the app looks the next time, under the same name.
try_quick_speaker() {
  local lost opened
  lost=$(grep -c "trouble: OutputLost" "$log")
  opened=$(grep -c "a speaker is open" "$log")
  pactl unload-module "$speaker"
  add_speaker
  wait_for "word about the speaker that came back at once" 10 said "trouble: OutputLost" $((lost + 1))
  wait_for "speaker that came back at once" 10 said "a speaker is open" $((opened + 1))
  wait_for "sound of the speaker that came back at once" 10 has_sound
}

# The app looks for its speaker twice a second, and the settings list all devices every two seconds.
# An old connection may stay when a speaker came or went, but not when nothing changed.
try_looks() {
  local before
  before=$(connections)
  tell_connections
  press ctrl+59
  sleep 60
  tell_connections
  has_as_many_connections "$before" || fail "each look takes another connection to the sound server"
  press ctrl+59
}

# The connection that the app keeps ends with the server, and it needs a new one.
try_new_server() {
  local lost opened
  lost=$(grep -c "trouble: OutputLost" "$log")
  opened=$(grep -c "a speaker is open" "$log")
  kill "$server_pid"
  wait "$server_pid" 2>/dev/null || true
  wait_for "word about the lost server" 10 said "trouble: OutputLost" $((lost + 1))
  start_server
  wait_for "speaker of the new server" 20 said "a speaker is open" $((opened + 1))
  wait_for "sound of the new server" 10 has_sound
  tell_connections
  [ "$(connections)" -gt 0 ] || fail "the app does not use the new sound server"
}

# Usage: add_microphone NAME. Gives what takes it away again.
add_microphone() {
  pactl load-module module-null-sink media.class=Audio/Source/Virtual sink_name="$1" \
    sink_properties=device.description="$1" channel_map=mono
}
has_microphone() {
  pactl list short sources | awk -v name="$1" '$2 == name { found = 1 } END { exit !found }'
}
# Nothing else records here while this is asked.
listens_to() {
  local number
  number=$(pactl list short sources | awk -v name="$1" '$2 == name { print $1 }')
  [ -n "$number" ] &&
    pactl list short source-outputs | awk -v number="$number" '$2 == number { found = 1 } END { exit !found }'
}
listens_to_nothing() {
  [ -z "$(pactl list short source-outputs)" ]
}

# The server moves the recording to another microphone and says nothing. This needs a song that plays.
try_microphone() {
  local chosen
  listens_to_nothing || fail "the app listens before anybody chose a microphone"
  chosen=$(add_microphone Chosen)
  wait_for "microphone" 10 has_microphone Chosen
  press ctrl+59
  # The page lists the devices every two seconds.
  sleep 3
  # The folder with its two rows, the speakers, and the row for no microphone are above the only one.
  press Down Down Down Down Down Down Return
  picture microphone
  wait_for "microphone that listens" 10 listens_to Chosen
  add_microphone Another >/dev/null
  wait_for "other microphone" 10 has_microphone Another
  sleep 1
  listens_to Chosen || fail "the app does not listen to the chosen microphone any more"
  pactl unload-module "$chosen"
  # Less than the five seconds after which a silent one counts as lost.
  wait_for "end of listening" 4 listens_to_nothing
  # The app tries the chosen one every two seconds, and never the other one.
  for _ in {1..25}; do
    listens_to_nothing || fail "the app listens to a microphone that nobody chose"
    sleep 0.2
  done
  picture microphone-away
  chosen=$(add_microphone Chosen)
  wait_for "chosen microphone again" 10 listens_to Chosen
  # As a USB device that resets: it is there again before the app looks the next time, under the same name.
  pactl unload-module "$chosen"
  add_microphone Chosen >/dev/null
  # Until that look, the server may let the app listen to the other one.
  sleep 1
  for _ in {1..25}; do
    ! listens_to Another || fail "the app listens to another microphone after the chosen one came back at once"
    sleep 0.2
  done
  wait_for "chosen microphone that came back at once" 10 listens_to Chosen
  press ctrl+59
}

try_thai() {
  local text
  # Two starts that differ only in the keyboard.
  close_app
  open_app us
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
  # By the places of the keys.
  press 32 43 26 60 46 65 41 30
  picture typed-thai
  press ctrl+38 ctrl+54
  text=$(copied)
  [ "$text" = "น้ำใส ดี" ] || fail "typed Thai and got $text"
  echo "yes: Thai letters are in the search"
}

# A computer without a sound server. The app looks for one in the folder of the session, and this one is empty. There is no
# sound card here, so ALSA itself gives the sound to the server, where it can be heard. Only X11 works without the folder.
try_alsa() {
  local server=$XDG_RUNTIME_DIR/pulse/native opened
  printf 'pcm.!default {\n  type pulse\n  server "unix:%s"\n}\n' "$server" >"$HOME/.asoundrc"
  opened=$(grep -c "a speaker is open" "$log")
  mkdir -p /tmp/no-server
  XDG_RUNTIME_DIR=/tmp/no-server open_app us
  wait_for "speaker of ALSA" 10 said "a speaker is open" $((opened + 1))
  pactl list sink-inputs | grep -q 'application.name = "ALSA' || fail "the sound does not come from ALSA"
  press ctrl+Right
  wait_for "sound through ALSA alone" 10 has_sound
  picture alsa
}

has_its_libraries
add_desktop
start_desktop
try_screens
try_speaker
try_looks
try_thai
close_app
if [ "$desktop" = x11 ]; then
  try_alsa
  close_app
fi
echo "the app works on $desktop"
