# Contributing

Thank you for helping. Thai and English are both fine.

สรุปสั้น ๆ: เสนอไอเดียที่ [Discussions](https://github.com/fourbite/qaraoke/discussions) ถามสั้น ๆ หรือคุยกันใน [Discord](https://discord.gg/EfhAApyK5p)
แจ้งปัญหาที่ [Issues](https://github.com/fourbite/qaraoke/issues/new/choose) หรือ qaraoke@fourbite.dev
อยากเขียนโค้ด ให้บอกใน issue ก่อนเริ่ม และห้ามส่งไฟล์เพลงหรือเนื้อเพลงที่มีลิขสิทธิ์

## Ways to help

- **Something is wrong:** [open an issue](https://github.com/fourbite/qaraoke/issues/new/choose), or write
  to [qaraoke@fourbite.dev](mailto:qaraoke@fourbite.dev). If a song file makes the app close, report it
  [privately](SECURITY.md). [Bugs](docs/bugs.md) says how we decide what to fix first.
- **An idea or a question:** [Discussions](https://github.com/fourbite/qaraoke/discussions), or
  [Discord](https://discord.gg/EfhAApyK5p) for a quick one. What we decide is written down on GitHub, so that
  everyone can find it later.
- **Code:** pick an issue from the [board](https://github.com/orgs/fourbite/projects/2) and say in it that
  you want to work on it, so that two people do not build the same thing. For something new, start
  with an idea in Discussions. We may say no to a change that does not fit the
  [requirements](docs/SRS.md).

## Build and test

The [README](README.md#build-it) says what to install. Before you open a pull request, run:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Some things only a real speaker shows, and those tests are done by hand. **A program that opens the speaker, also a small
one for measuring, has to close its stream before it ends.** Drop the `Output`, or whatever else holds the stream. Do not call
`std::process::exit` while it is open, and do not kill the program: ask it to end, and let Ctrl + C only ask too, as the example
`play` does. Otherwise macOS can keep the session of the program, and its sound service `coreaudiod` stays busy with it until it is
started again. This gives the same number before and after:

```sh
pmset -g assertions | grep -c BuiltInSpeakerDevice.context
```

CI also looks at tests, complexity and duplicates of the code you changed. The [quality gate](.quality/README.md) says what it wants.

## Pull requests

- One issue for each pull request, with `Closes #N`.
- The title follows [Conventional Commits](https://www.conventionalcommits.org), for example
  `fix(song): read a file without a title`.
- A fix comes with a test that fails without it.
- A change you can see comes with a screenshot. For a change you can hear, say what you listened to.
- When a change makes a document wrong, fix the document too.

[AGENTS.md](AGENTS.md) has the rules for the code itself. They hold for people and for coding agents.

## What we cannot accept

- Songs, lyrics or instrument sounds without a license that lets everyone share them, also in tests
- Code copied from a GPL project. Qaraoke is under [Apache-2.0](LICENSE), and so is what you contribute
- Anything that needs the internet or an account to sing

Everyone here follows the [code of conduct](CODE_OF_CONDUCT.md).
