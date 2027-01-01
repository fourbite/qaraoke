<a href="https://qaraoke.fourbite.dev"><img src="docs/images/readme.gif" width="100%" alt="A family sings in front of the television. The line คาราโอเกะที่บ้าน, and then Karaoke at home, fills with colour as it is sung."></a>

# Qaraoke

**คาราโอเกะที่บ้าน เปิดแล้วร้องได้เลย** ฟรี โอเพนซอร์ส และตอนร้องไม่ต้องต่อเน็ต
[ลองร้องในเว็บก่อนได้](https://qaraoke.fourbite.dev) อ่าน[คู่มือ](docs/guide/th.md) หรือมาคุยกันใน [Discord](https://discord.gg/EfhAApyK5p)

**Karaoke at home. Open it and sing.** Free, open source, and singing needs no network.
[Sing a few lines in your browser](https://qaraoke.fourbite.dev/en), read the [guide](docs/guide/en.md), or talk to us on
[Discord](https://discord.gg/EfhAApyK5p).

> **[ดาวน์โหลดสำหรับ Mac และ Windows](https://qaraoke.fourbite.dev)** ใช้กับ Mac ชิป Apple ที่ใช้ macOS 12 ขึ้นไป และ Windows 11
>
> **[Download it for Mac and Windows](https://qaraoke.fourbite.dev/en).** It runs on a Mac with Apple silicon and macOS 12 or later, and on Windows 11.

## What it looks like

<p>
  <img src="docs/images/released/picker.png" width="270" alt="The songs on the left, the queue on the right, and the search at the top">
  <img src="docs/images/released/key.png" width="270" alt="The line that is sung fills with colour, and the next one waits below it">
  <img src="docs/images/readme-new-year.png" width="270" alt="Happy New Year 2570 in Thai, with fireworks">
</p>

หน้าหาเพลง หน้าร้อง และนับถอยหลังปีใหม่ / Finding a song, singing, and the countdown to the new year.

## What it does

- Plays `.kar` files and NCN songs (`.mid` + `.lyr` + `.cur`). The instruments are in the app
- Fills Thai lyrics as they are sung: each letter together with its vowels and tone marks
- Finds a song by title, artist, code or a line of its lyrics, also while somebody sings
- Shows the lyrics on the television while you look for songs on the laptop
- Knows who sings, lets everybody take turns, and looks back at the night
- Keeps your favourites, and what you sing most or never sang
- Changes the key and the speed in the middle of a song, and remembers both for that song
- Has four themes, a background of your own or one that moves with the music, and a song to guess while nobody sings
- Lets guests look for songs and add them with their own phones, in the same Wi-Fi and without an app
- Gives who sings with a microphone a score for fun. It is an experiment, and the sound is never saved or sent
- Counts down to the new year. Whoever was singing goes on after midnight
- Speaks Thai and English, and updates itself, never during a song

Next, in 0.4: put words on a MIDI file by tapping along, correct a wrong word, and keep the same favourites on two computers. The
[roadmap](docs/roadmap.md) has the rest, and the [known problems](docs/known-problems.md) say what does not work yet.

## Songs

No commercial songs come with it, and we never link to any. It plays files that you already have the right to use.
[Decision 4](docs/decisions.md#4-songs-and-copyright) says why.

## Get help

ถามวิธีใช้ แจ้งปัญหา หรือเสนอไอเดีย [ดูที่นี่ว่าไปตรงไหน](SUPPORT.md) ไม่มีบัญชี GitHub ก็เขียนถึง
[qaraoke@fourbite.dev](mailto:qaraoke@fourbite.dev) ได้ และไม่ต้องแนบไฟล์เพลง

[This page](SUPPORT.md) says where to ask, where to report a problem and where to leave an idea. Without a GitHub account,
write to [qaraoke@fourbite.dev](mailto:qaraoke@fourbite.dev). Please never attach songs.

## Build it

Qaraoke is written in Rust, with [GPUI](https://github.com/zed-industries/gpui). You need [Rust](https://rustup.rs); it
installs the version in `rust-toolchain.toml` by itself.

- **macOS:** Xcode, and its Metal compiler: `xcodebuild -downloadComponent MetalToolchain`
- **Windows:** Visual Studio Build Tools with the C++ workload and the Windows SDK
- **Linux:** on Ubuntu `sudo apt install build-essential pkg-config libasound2-dev libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev`

```sh
cargo run --release -p qaraoke -- --sound-font "$(packaging/sound-font.sh)"
cargo test --workspace
```

The instrument sounds are not in Git. `packaging/sound-font.sh` downloads the ones that come with the app, and
any other SoundFont (`.sf2`) works too. The app remembers one that works, so give it only once.

`packaging/macos/build.sh` makes the app with everything inside, for Apple silicon, and
`packaging/windows/build.sh` makes the setup for Windows, in Git Bash. `packaging/linux/build.sh` makes the AppImage, and
also needs `squashfs-tools` and `unzip`. The files are in
`target/packaging/release`. [Release](docs/release.md) says how to sign them.

## How it is made

The documents live here, so that they change together with the app.

| Document | What it settles |
|---|---|
| [Requirements](docs/SRS.md) | What the app must do, and how we measure it |
| [Design](docs/design.md) | Screens, keys, type and motion |
| [Architecture](docs/architecture.md) | Crates, threads, clocks and storage |
| [File formats](docs/formats.md) | How `.kar` and NCN files are read |
| [Plugins](docs/plugins.md) | From 0.5 on: how anyone can add a stage, a game, a look or another kind of song file |
| [Two computers](docs/sync.md) | The same favourites on two computers, through a folder, and why there is no server |
| [Decisions](docs/decisions.md) | Choices made and why |
| [Roadmap](docs/roadmap.md) | What comes in which version |
| [Release](docs/release.md) | How to make a version that people can download |
| [Bugs](docs/bugs.md) | How urgent a bug is, and what must be fixed before a release |
| [Contributing](CONTRIBUTING.md) | How to help, build and send a change |
| [Accessibility](ACCESSIBILITY.md) | What we aim for, and what is missing |
| [Web page](site/README.md) | How [qaraoke.fourbite.dev](https://qaraoke.fourbite.dev) is made |

## License

[Apache-2.0](LICENSE). Bundled fonts, instrument sounds and demo songs keep their own licenses,
listed in [`THIRD_PARTY.md`](THIRD_PARTY.md).
