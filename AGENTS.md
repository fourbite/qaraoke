# Working in this repository

Read `docs/SRS.md`, `docs/architecture.md` and `docs/design.md` before you change behaviour. When a
change makes a document wrong, fix the document in the same pull request.

## Rules

- Offline first. No feature may need a network or an account to sing.
- The audio callback never allocates, locks, logs, reads files or panics.
- Song files are untrusted input. A broken file gives an error value, never a panic, an endless
  loop or an unbounded allocation.
- The lyric clock comes from the audio that was played, never from a wall clock or a frame count.
- Domain crates (`qaraoke-song`, `qaraoke-engine`, `qaraoke-library`, `qaraoke-plugins`, `qaraoke-plugin`,
  `qaraoke-remote`) never depend on GPUI.
- All interface text lives in one place, `words.rs` and the folder `words` beside it, in Thai and English. A new text comes with both.
  The web page has its own, `site/src/words.ts`, and so has the page on the phone, `phone/src/words.ts`.
- Never commit a song, lyric or SoundFont without a license entry in `THIRD_PARTY.md`. Test files
  are made for the test, never taken from a real collection.
- Never copy code from a GPL project. Reading one to learn a file format is fine; say so in the
  pull request.
- Comments say why, not what. No emoji in code.

## Pull requests

- A bug you find and do not fix gets an issue with the type Bug and a priority from `docs/bugs.md`.
- One issue, one pull request, titled with Conventional Commits, with `Closes #N`.
- A branch that only tries something is called `try/...`. Delete it when its pull request is merged or closed.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings` and
  `cargo test --workspace` pass.
- The Quality job passes on code you change in the crates. `.quality/README.md` has its rules, and says
  what to do when a line cannot be tested. A pull request merges after mutation passed on its last commit, which
  the label `ready-to-merge` starts.
- For the web page, `site/README.md` has the commands instead, and for the page on the phone `phone/README.md`.
- A fix comes with a test that fails without it. Time in tests comes from a fake clock.
- A change that people notice when they sing also goes into both languages of `docs/guide`, with the version it
  comes in, such as "from 0.2 on". So the guide is right for the version people have now, too.
- A change you can see comes with a screenshot. A change you can hear comes with a rendered-audio
  test, or a note of what was listened to.
- CI runs on GitHub-hosted runners only. This is a public repository: never add a self-hosted runner.
- When GitHub has no macOS runner and cancels that job, it starts again by itself, up to seven times, as long
  as its commit is the last one of the branch. A maintainer who cannot wait may run the same clippy, test and
  build commands on a Mac, on the pull request merged with main, and post the result there. The other jobs
  still have to pass. Never skip the macOS check.
