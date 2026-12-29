# Third-party files

Files in this repository or in the app that we did not make. Rust packages are not listed here:
`Cargo.lock` names them, `deny.toml` checks their licenses, and the app has the text of each in
its folder `Licenses`. The packages of the page on the phone are in `phone/pnpm-lock.yaml`, and
[their texts](packaging/licenses/phone-page.md) are in the same folder. The packages of the web page are in `site/pnpm-lock.yaml`, and it publishes their texts in
`/licenses/packages.md`.

| File | What | From | License |
|---|---|---|---|
| `crates/qaraoke/assets/fonts/NotoSansThai-Regular.ttf` | Noto Sans Thai 2.002, Regular, the full version with Latin letters. Not changed in the app. The web page and the page on the phone have it as WOFF2 | [NotoSansThai-v2.002](https://github.com/notofonts/thai/releases/tag/NotoSansThai-v2.002), `NotoSansThai/full/ttf` | [SIL Open Font License 1.1](crates/qaraoke/assets/fonts/NotoSansThai-OFL.txt). Copyright 2022 The Noto Project Authors |
| `site/src/components/ui`, `site/src/typeset.css` | Components and type of the web page, by shadcn/ui 4.24.1. Not changed | [shadcn-ui/ui](https://github.com/shadcn-ui/ui) | [MIT](site/public/licenses/shadcn-ui.txt). Copyright 2023 shadcn |
| `phone/src/components/ui` | Components of the page on the phone, by shadcn/ui 4.24.1. Not changed | [shadcn-ui/ui](https://github.com/shadcn-ui/ui) | [MIT](packaging/licenses/phone-page.md). Copyright 2023 shadcn |
| `GeneralUser-GS.sf2`, only in the app and not in Git | GeneralUser GS 2.0.3, the instrument sounds. Not changed | [Commit 684543d5](https://github.com/mrbumpy409/GeneralUser-GS/tree/684543d5e5efaef08d02be50dcda8d552478fa60) | [GeneralUser GS License 2.0](packaging/licenses/GeneralUser-GS.txt), which allows use in software. By S. Christian Collins. [Decision 3](docs/decisions.md#3-generaluser-gs-as-the-bundled-soundfont) says what is not certain about it |
| The updater, the setup for Windows and the small program that starts the app there, only in the packages and not in Git | Velopack 1.2.161. Only the icon and the names are changed | [Release 1.2.161](https://github.com/velopack/velopack/releases/tag/1.2.161) | [MIT, and the licenses of the Rust packages in it](packaging/licenses/Velopack.txt). Copyright 2021 Caelan Sayler, 2024 Velopack Ltd. |
| The words and the tune in `crates/qaraoke/src/demo/song.rs`, from which the app makes the demo song | "Auld Lang Syne": three verses and the chorus, in the original Scots | Words by Robert Burns (1759 to 1796), sent to the Scots Musical Museum in 1788 and printed there in 1796. A traditional tune, printed with them in 1799 in George Thomson's collection of Scottish songs | Public domain: both are more than 200 years old. The arrangement is ours, under [Apache-2.0](LICENSE). No later arrangement or translation was used |
| One line in the picture `docs/images/guess.png` | "Twinkle Twinkle Little Star" | The poem "The Star" by Jane Taylor (1783 to 1824), printed in 1806 in "Rhymes for the Nursery" | Public domain: it is more than 200 years old |
