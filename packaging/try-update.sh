#!/bin/bash
# Tries an update from a local folder, on macOS, on Linux and in the Git Bash of Windows, after build.sh made the app. Makes
# two made-up versions of it, installs the first and starts it without a network. That one refuses a package that was
# changed, finds the second version by itself, and is replaced by it when it is closed as a person closes it. Each
# time, songs, settings and queue have to be there. On Windows it also removes the app.
#
# Everything is in a folder of its own, away from a Qaraoke that is installed. With DEVELOPER_ID and
# NOTARY_PROFILE, as in macos/pack.sh, macOS has to accept the app before and after. On Linux it needs X11 with a window
# manager, and wmctrl.
set -euo pipefail
cd "$(dirname "$0")/.."

old=0.0.1 new=0.0.2
work=$(mktemp -d)
running=
clean_up() {
  [ -z "$running" ] || kill "$running" 2>/dev/null || true
  # Windows holds the files of a program for a moment after its end.
  rm -rf "$work" 2>/dev/null || echo "left behind: $work" >&2
}
trap clean_up EXIT

fail() {
  echo "FAILED: $1" >&2
  [ ! -f "$log" ] || cat "$log" >&2
  exit 1
}

case $(uname -s) in
  Darwin)
    app=target/packaging/Qaraoke.app
    installed=$work/Applications/Qaraoke.app
    # What has to be the same in the app and after it is installed. The program is not, because it gets signed.
    parts=Contents/Resources
    data="$work/home/Library/Application Support/Qaraoke"
    log=$work/home/Library/Logs/Qaraoke/qaraoke.log
    mkdir -p "$work/home"

    pack() {
      local copy=$work/$1/Qaraoke.app
      mkdir "$work/$1"
      ditto "$app" "$copy"
      plutil -replace CFBundleShortVersionString -string "$1" "$copy/Contents/Info.plist"
      plutil -replace CFBundleVersion -string "$1" "$copy/Contents/Info.plist"
      packaging/macos/pack.sh "$copy" "$work/release-$1"
    }
    install() {
      ditto -x -k "$work/release-$old"/Qaraoke-*.zip "$work/Applications"
    }
    start() {
      HOME=$work/home sandbox-exec -p '(version 1)(allow default)(deny network-outbound (remote ip))' \
        "$installed/Contents/MacOS/qaraoke" "$@" &
    }
    close() {
      osascript -l JavaScript -e "ObjC.import('AppKit')
        \$.NSRunningApplication.runningApplicationWithProcessIdentifier($1).terminate" >/dev/null
    }
    version() {
      plutil -extract CFBundleShortVersionString raw "$installed/Contents/Info.plist"
    }
    look_at_the_signature() {
      codesign --verify --strict --deep "$installed" || fail "the signature is broken"
      [ -z "${DEVELOPER_ID:-}" ] || spctl --assess --type execute --verbose=2 "$installed" ||
        fail "macOS does not accept the app"
    }
    remove() {
      rm -rf "$installed"
    }
    inside() {
      echo "$installed/$parts"
    }
    # Of the app that runs, which is not the file any more when somebody replaced it.
    running_version() {
      version
    }
    ;;
  Linux)
    app=target/packaging/Qaraoke.AppDir
    installed=$work/apps/Qaraoke.AppImage
    parts=usr/bin
    data=$work/home/.local/share/Qaraoke
    log=$work/home/.local/state/Qaraoke/qaraoke.log
    mkdir -p "$work/home" "$work/apps"
    # It must be opened as people open it, and not unpacked.
    unset APPIMAGE_EXTRACT_AND_RUN XDG_DATA_HOME XDG_STATE_HOME XDG_CACHE_HOME
    offline=/sys/fs/cgroup/qaraoke-offline
    # Only on a computer of CI, because this needs an administrator.
    [ -z "${CI:-}" ] || {
      sudo mkdir -p "$offline"
      sudo iptables -A OUTPUT ! -o lo -m cgroup --path qaraoke-offline -j REJECT
    }

    pack() {
      packaging/linux/pack.sh "$app" "$1" "$work/release-$1"
    }
    install() {
      cp "$work/release-$old"/*.AppImage "$installed"
      # As the notes of a release say.
      chmod +x "$installed"
    }
    start() {
      (
        # Not in the pipe, where it would be the number of `echo`.
        me=$BASHPID
        [ -z "${CI:-}" ] || echo "$me" | sudo tee "$offline/cgroup.procs" >/dev/null
        HOME=$work/home exec "$installed" "$@"
      ) &
    }
    close() {
      # As the cross of the window does.
      wmctrl -x -c dev.fourbite.qaraoke
    }
    unpack() {
      rm -rf "$work/inside"
      mkdir "$work/inside"
      (cd "$work/inside" && "$installed" --appimage-extract "$@" >/dev/null)
    }
    version_in() {
      sed -n 's|.*<version>\(.*\)</version>.*|\1|p' "$1/sq.version"
    }
    version() {
      unpack usr/bin/sq.version && version_in "$work/inside/squashfs-root/usr/bin"
    }
    running_version() {
      version_in "$(dirname "$(readlink "/proc/$1/exe")")"
    }
    inside() {
      unpack
      echo "$work/inside/squashfs-root/$parts"
    }
    look_at_the_signature() {
      # There is none. But nothing of the computer that built it must be needed.
      ! LD_LIBRARY_PATH='' ldd "$app/usr/bin/qaraoke" | grep "not found" || fail "a library is not there"
    }
    remove() {
      rm "$installed"
    }
    ;;
  *)
    work=$(cygpath -ml "$work")
    app=target/packaging/Qaraoke
    installed=$work/app
    parts=.
    data=$work/local/Qaraoke
    log=$data/logs/qaraoke.log
    mkdir -p "$work/local"

    pack() {
      packaging/windows/pack.sh "$app" "$1" "$work/release-$1"
    }
    install() {
      local setup
      setup=$(echo "$work/release-$old"/*-setup.exe)
      grep -qa 'level="asInvoker"' "$setup" || fail "the setup asks for an administrator"
      "$setup" --silent --installto "$installed" --log "$work/setup.log" || {
        cat "$work/setup.log"
        fail "the setup"
      }
      ! grep -i "hook exited\|hook.*fail" "$work/setup.log" || fail "the app did not end well for the setup"
      # Only on a computer of CI, because this needs an administrator.
      [ -z "${CI:-}" ] || netsh advfirewall firewall add rule name=try-update dir=out action=block \
        "program=$(cygpath -w "$installed/current/qaraoke.exe")" || fail "the network is not blocked"
    }
    start() {
      LOCALAPPDATA=$(cygpath -w "$work/local") "$installed/current/qaraoke.exe" "$@" &
    }
    close() {
      # Without /F, it asks the window to close.
      taskkill //PID "$(cat "/proc/$1/winpid")" >/dev/null
    }
    version() {
      sed -n 's|.*<version>\(.*\)</version>.*|\1|p' "$installed/current/sq.version"
    }
    look_at_the_signature() {
      # There is none yet. But Windows does not come with the C runtime.
      ! grep -qai 'vcruntime140' "$installed/current/qaraoke.exe" || fail "it needs the C runtime"
    }
    remove() {
      "$installed/Update.exe" --silent uninstall
      [ ! -e "$installed/current" ] || fail "the app is still there after it was removed"
    }
    inside() {
      echo "$installed/current"
    }
    ;;
esac

kept() {
  cargo run --locked --quiet -p qaraoke-library --example kept -- "$1" "$data" "$work/songs"
}

# Every file of the app that was built is in the one that is installed.
look_inside() {
  local from=$app/$parts to file
  to=$(inside)
  for file in GeneralUser-GS.sf2 "Licenses/Rust packages.txt" Licenses/Velopack.txt; do
    [ -s "$from/$file" ] || fail "$file is not in the app"
  done
  while IFS= read -r file; do
    cmp "$from/$file" "$to/$file" || fail "$file is not as it was"
  done < <(cd "$from" && find . -type f)
}

# Starts the app until it has read the song, which can take a while on a slow computer.
sing() {
  local starts_before=0 pause
  [ ! -f "$log" ] || starts_before=$(grep -c ' starts on ' "$log")
  for pause in 5 10 20 40; do
    start
    running=$!
    sleep "$pause"
    kill -0 "$running" 2>/dev/null || fail "the app ended by itself"
    kill "$running"
    wait "$running" 2>/dev/null || true
    running=
    if kept check; then
      [ "$(grep -c ' starts on ' "$log")" -gt "$starts_before" ] || fail "the app did not start"
      return
    fi
  done
  fail "something is gone"
}

# Starts the app with these versions to choose from, waits until its log says this, and closes it.
offer() {
  local folder=$1 text=$2 before
  before=$(grep -c "$text" "$log" || true)
  start --updates "$folder"
  running=$!
  for _ in {1..60}; do
    [ "$(grep -c "$text" "$log" || true)" = "$before" ] || break
    kill -0 "$running" 2>/dev/null || fail "the app ended by itself"
    sleep 1
  done
  [ "$(grep -c "$text" "$log" || true)" -gt "$before" ] || fail "the app never said: $text"
  [ "$(version)" = "$old" ] || fail "the app was replaced while it was open"
  close "$running"
  for _ in {1..20}; do
    kill -0 "$running" 2>/dev/null || break
    sleep 1
  done
  ! kill -0 "$running" 2>/dev/null || fail "the app does not close"
  wait "$running" 2>/dev/null || true
  running=
}

look() {
  [ "$(version)" = "$1" ] || fail "this is version $(version) and not $1"
  look_at_the_signature
  look_inside
  sing
  echo "version $1 is whole, starts without a network, and has the song, the settings and the queue"
}

for version in "$old" "$new"; do
  pack "$version"
done
kept fill
! kept check 2>/dev/null || fail "the song is there before the app has read it"

install
look "$old"

mkdir "$work/changed"
cp "$work/release-$new"/*.json "$work/release-$new"/*.nupkg "$work/changed/"
for package in "$work/changed"/*.nupkg; do
  printf 'changed' | dd of="$package" bs=1 seek=1000 conv=notrunc 2>/dev/null
done
offer "$work/changed" "is not the one in the list"
sleep 5
look "$old"
echo "a package that was changed is refused"

offer "$work/release-$new" "a newer version is ready"
if [[ $(uname -s) = Darwin || $(uname -s) = Linux ]]; then
  # Somebody opens it again at once. It waits for the updater, and is the new one then.
  start
  running=$!
fi
for _ in {1..60}; do
  [ "$(version 2>/dev/null || true)" != "$new" ] || break
  sleep 1
done
if [ -n "$running" ]; then
  sleep 5
  kill -0 "$running" 2>/dev/null || fail "the app that was opened again is gone"
  [ "$(running_version "$running")" = "$new" ] || fail "the app that was opened again is still the old one"
  kill "$running"
  wait "$running" 2>/dev/null || true
  running=
fi
look "$new"
remove
kept check || fail "something went away with the app"
echo "the update works"
