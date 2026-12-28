# Qaraoke

Karaoke for a party at home. Open it, find a song, sing. Qaraoke plays MIDI karaoke files, works
fully offline, and is written in Rust with [GPUI](https://github.com/zed-industries/gpui).

โปรแกรมคาราโอเกะ MIDI สำหรับปาร์ตี้ที่บ้าน เปิดแล้วร้องได้เลย ทำงานแบบออฟไลน์ ฟรีและโอเพนซอร์ส

> **Status:** early development. There is nothing to download yet. See the
> [roadmap](docs/roadmap.md).

## What it does (0.1, in progress)

- Plays `.kar` files and NCN songs (`.mid` + `.lyr` + `.cur`)
- Shows Thai lyrics that fill in time with the music
- Finds songs by title, artist or code, and keeps a queue
- Changes key and speed, turns the guide melody off, and remembers it for each song
- Counts down to the new year

How to use it is in the [guide](docs/guide/en.md). วิธีใช้อยู่ใน[คู่มือ](docs/guide/th.md)

## Songs

Qaraoke comes with no commercial songs and never links to any. You point it at a folder of songs
you already have the right to use. See [decision 4](docs/decisions.md#4-songs-and-copyright).

## Report a problem

Look at the [known problems](docs/known-problems.md) first. Then write to
[qaraoke@fourbite.dev](mailto:qaraoke@fourbite.dev), or
[open an issue](https://github.com/fourbite/qaraoke/issues/new/choose), which everyone can read. Say
what you did, what happened, and which computer you use. Please do not attach songs. If a song file
makes the app close, report it [privately](SECURITY.md). Not sure that it is a problem? Ask on
[Discord](https://discord.gg/EfhAApyK5p).

ดู [ปัญหาที่รู้แล้ว](docs/known-problems.md) ก่อน ถ้าไม่มีในนั้น แจ้งได้ที่ [qaraoke@fourbite.dev](mailto:qaraoke@fourbite.dev)
เขียนภาษาไทยได้ ไม่ต้องมีบัญชี GitHub และไม่ต้องแนบไฟล์เพลง แอปไม่ส่งข้อมูลอะไรออกจากเครื่องเอง
ไม่แน่ใจว่าเป็นปัญหาไหม ถามใน [Discord](https://discord.gg/EfhAApyK5p) ก่อนได้

## Ideas and questions

Ideas live in [Discussions](https://github.com/fourbite/qaraoke/discussions), where everyone can vote on them. For
a quick question or a chat, come to [Discord](https://discord.gg/EfhAApyK5p). Thai and English are both fine.

เสนอไอเดียและโหวตได้ที่ [Discussions](https://github.com/fourbite/qaraoke/discussions) ถามวิธีใช้หรือคุยกันได้ใน [Discord](https://discord.gg/EfhAApyK5p)

## Build it

You need [Rust](https://rustup.rs); it installs the version in `rust-toolchain.toml` by itself.

- **macOS:** Xcode, and its Metal compiler: `xcodebuild -downloadComponent MetalToolchain`
- **Windows:** Visual Studio Build Tools with the C++ workload and the Windows SDK

```sh
cargo run --release -p qaraoke -- --sound-font "$(packaging/sound-font.sh)"
cargo test --workspace
```

The instrument sounds are not in Git. `packaging/sound-font.sh` downloads the ones that come with the app, and
any other SoundFont (`.sf2`) works too. The app remembers one that works, so give it only once.

`packaging/macos/build.sh` makes the app with everything inside, for Apple silicon, and
`packaging/windows/build.sh` makes the setup for Windows, in Git Bash. The files are in
`target/packaging/release`. [Release](docs/release.md) says how to sign them.

## Documents

For people who sing:

| Document | What is in it |
|---|---|
| [Guide](docs/guide/en.md), [คู่มือ](docs/guide/th.md) | From the download to a party, on one page |
| [Known problems](docs/known-problems.md) | What we know already, in Thai and English, and what you can do about it |
| [Get help](SUPPORT.md) | Every way to ask or to report, in Thai and English |
| [qaraoke.fourbite.dev](https://qaraoke.fourbite.dev) | The page to download it from, made from [`site`](site/README.md) |
| [Accessibility](ACCESSIBILITY.md) | What we aim for, and what is missing |

For people who build it:

| Document | What it settles |
|---|---|
| [Requirements](docs/SRS.md) | What the app must do, and how we measure it |
| [Design](docs/design.md) | Screens, keys, type and motion |
| [Architecture](docs/architecture.md) | Crates, threads, clocks and storage |
| [File formats](docs/formats.md) | How `.kar` and NCN files are read |
| [Decisions](docs/decisions.md) | Choices made and why |
| [Roadmap](docs/roadmap.md) | What comes in which version |
| [Release](docs/release.md) | How to make a version that people can download |
| [Bugs](docs/bugs.md) | How urgent a bug is, and what must be fixed before a release |
| [Contributing](CONTRIBUTING.md) | How to help, build and send a change |

## License

[Apache-2.0](LICENSE). Bundled fonts, instrument sounds and demo songs keep their own licenses,
listed in [`THIRD_PARTY.md`](THIRD_PARTY.md).
