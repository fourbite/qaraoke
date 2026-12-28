#!/bin/bash
# Tries an update from a local folder, on macOS and in the Git Bash of Windows, after build.sh made the app. Makes
# two made-up versions of it, installs the first, starts it without a network, updates it to the second, starts
# that, and looks each time whether songs, settings and queue are still there. On Windows it also removes the app.
#
# Everything is in a folder of its own, away from a Qaraoke that is installed. With DEVELOPER_ID and
# NOTARY_PROFILE, as in macos/pack.sh, macOS has to accept the app before and after.
set -euo pipefail
cd "$(dirname "$0")/.."

old=0.0.1 new=0.0.2
id=dev.fourbite.qaraoke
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
        "$installed/Contents/MacOS/qaraoke" &
    }
    update() {
      HOME=$work/home "$installed/Contents/MacOS/UpdateMac" apply --silent --norestart --package "$1"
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
      LOCALAPPDATA=$(cygpath -w "$work/local") "$installed/current/qaraoke.exe" &
    }
    update() {
      "$installed/Update.exe" --silent apply --norestart --package "$1"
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
    ;;
esac

kept() {
  cargo run --locked --quiet -p qaraoke-library --example kept -- "$1" "$data" "$work/songs"
}

# Every file of the app that was built is in the one that is installed.
look_inside() {
  local from=$app/$parts to=$installed/$parts file
  [ -d "$installed/Contents" ] || to=$installed/current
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
update "$(echo "$work/release-$new/$id-$new"*-full.nupkg)"
look "$new"
remove
kept check || fail "something went away with the app"
echo "the update works"
