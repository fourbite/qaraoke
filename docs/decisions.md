# Decisions

Newest last. To change one, add a new entry that names the old one.

## 1. Rust and GPUI, on a fixed commit

2026-12-26. The whole app is Rust, with GPUI for the interface: it draws on the graphics card and runs
on macOS, Windows and Linux.

GPUI is not at 1.0, and version 0.3.0 places raised marks wrongly on macOS, which affects Thai. The
fix ([gpui#1002](https://github.com/zed-industries/gpui/pull/1002)) landed on 2026-12-25 and is not in
a release. So we depend on Git commit `9b5c8f975d1888f4d4c343af726f7a463d027bba` or a later one that
passes our Thai text test, and never on a branch. Move back to a released version when one has the fix.

## 2. RustySynth for sound, our own player around it

2026-12-26. RustySynth is pure Rust under the MIT license and plays SoundFonts. Its own sequencer can
change speed but not key, cannot seek and gives no lyrics, so we use only the synthesizer.

## 3. GeneralUser GS as the bundled SoundFont

2026-12-26. It is about 32 MB, covers General MIDI, and its license allows use in software projects.
Its author notes that the origin of some samples is not certain, so the SoundFont stays a separate,
replaceable file and its license ships with the app. If a problem appears, we can change it without
touching the app.

## 4. Songs and copyright

2026-12-26. Qaraoke ships only songs that anyone may share: old enough to be free of copyright, and
arranged by us. It never bundles, links to or downloads other songs, and issues and pull requests with
such songs are removed. The first demo song is "Auld Lang Syne", a traditional tune with words by
Robert Burns (1788). Thai words for it are added only after their rights are checked.

## 5. No update feature in 0.1

2026-12-26. Updates need a signed app, and signing is not ready. 0.2 adds them with
[Velopack](https://github.com/velopack/velopack), which can read GitHub Releases, so no server is
needed.

## 6. Apache-2.0

2026-12-26. The same license as GPUI. It allows free use and includes a patent grant.
