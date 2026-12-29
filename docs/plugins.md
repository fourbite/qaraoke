# Plugins

ปลั๊กอินทำให้ Qaraoke อ่านไฟล์เพลงแบบอื่นได้ ใครก็ทำได้ ด้วยภาษาไหนก็ได้ที่แปลงเป็น WebAssembly ปลั๊กอินเห็นแค่ไฟล์เพลงที่ Qaraoke ส่งให้
เปิดไฟล์อื่นในเครื่องหรือต่อเน็ตไม่ได้ จะใช้ได้ตั้งแต่รุ่น 0.5

A plugin teaches Qaraoke to read another kind of song file. Anyone can make one, in every language that becomes
WebAssembly.

**This is the plan for 0.5.** The closed box is there, in the crate `qaraoke-plugins`, but nothing in the app uses it yet.
Where the app turns out different, the same pull request changes this page.

## What it can do

There is one kind for now, a **reader**. It gets the bytes of a file and gives back files that Qaraoke reads already: one
`.kar`, or the three parts of an NCN song. What comes back goes through the same checks and [limits](formats.md#limits) as
every other song, so a plugin brings no new way to break the player.

Other kinds, such as backgrounds, can come when somebody needs them.

## What it cannot do

| | |
|---|---|
| Files | It sees the bytes it is given and the endings of their names. Not the names, not the folder, no other file |
| Network, clock, screen, sound | None of them |
| Memory | 64 MB |
| Work | 200 million steps for one file, about a second on a slow computer. Steps are counted, not time, so a slow computer gives the same answer. [How this was found](#how-many-steps) |
| Its answer | The [limits](formats.md#limits) of the files it gives back, or up to 200 characters that say why it cannot read this one |

It runs in the background, where songs are read, and never where the sound is made. A file on which it stops or takes too
much is skipped with a reason, like every broken file. Singing goes on.

## One file

A plugin is one `.wasm` file, up to 16 MB, with

- **a custom section** named `qaraoke`, up to 4 KB of JSON:

  | Field | |
  |---|---|
  | `api` | `1` |
  | `name`, `version`, `by` | What it is called, and who makes it |
  | `page` | Where to read more. The app shows it as text |
  | `opens` | The endings it reads, such as `["lrc"]` |
  | `with` | The endings of files with the same name that it needs too, such as `["mid"]`, or `[]` |

  Every field has to be there. An ending has up to 16 small letters and digits, without a dot.

- **`memory`**, exported
- **`qaraoke_space(length: i32) -> i32`:** a free place for so many bytes
- **`qaraoke_read(place: i32, length: i32) -> i64`:** reads what the app has put there. The upper half of the number is the
  place of the answer, the lower half its length

It imports nothing: a file that does is refused. So is one that

- opens `kar`, `mid`, `lyr` or `cur`, which are ours
- has a start function. What has to be done first belongs in `qaraoke_space`
- has more than one memory, more than one table or one with over 100,000 places, over 10,000 functions, or over 1,000 globals
  or pieces of data. No reader needs that many, and such files can take long to load

Places and lengths are numbers without a sign. All of an answer together has up to 5 MB.

In both directions the bytes are a list of parts. Each is one byte with the length of a name, the name, four bytes with the
length of the content (the lowest first), and the content.

| | Names of the parts |
|---|---|
| To the plugin | The ending of each file, such as `lrc` and `mid` |
| Back | `kar`, or `mid`, `lyr` and `cur`, or `error` with a text |

Each file gets a fresh start. Nothing stays from one song to the next.

### How many steps

`cargo run --release -p qaraoke-plugins --example steps -- steps` measures it. On 2026-12-29:

| | Steps | Apple M-series | GitHub's Windows machine | GitHub's Mac with Intel, a slow one |
|---|---|---|---|---|
| **A reader of 4 MB**, the largest song: takes each byte, changes it, adds it to a checksum, writes it, and copies all of it once more | 155 million | 0.2 s | 0.4 s | 0.7 s |
| **All steps**, spent on numbers | 200 million | 0.3 to 0.6 s | 0.2 to 0.5 s | 0.8 to 1.4 s |
| **All steps**, spent on what is slowest there: reading all over the 64 MB, rounding fractions, or calls through a table | 200 million | 1.9 s | 2.4 s | 3.3 s |

The rows with all steps are worked out from the time for each step in a longer run.

So the largest song fits, and most songs are far smaller. Only a plugin that is made to be slow takes much longer than a
second, and it takes that in the background. The number can go up later, but not down: a plugin that reads a file today has to
read it in every later version.

Adding a plugin has no steps to count, because it is only translated then. `-- files` measures that with files made to be slow:
16 MB took up to half a second, and 2 seconds on the Mac with Intel.

## In the app

- **Settings, Plugins** adds one from a file, turns it on and off, and removes it. Before that it shows the name, the version,
  who makes it, the endings, and that Qaraoke neither made nor checked it.
- **An ending belongs to one plugin.** When a second one opens it too, the one that was turned on last does, and the settings
  say so.
- **The app keeps a copy** with its other data. It never looks for plugins or for new versions of them on the internet.
- **Songs of a plugin that is off** stay in the library as out of reach, with everything the user chose for them.
- **Another version of a plugin** reads its songs again.
- **A report of a problem** says how many plugins are on, not which.

## Who answers for a plugin

Qaraoke comes without any. We do not check, list, recommend or link to plugins. Whether one may read a kind of file is for
those who make it and use it to know. Issues here are about Qaraoke and the kit.

A way out of the closed box is a security problem of Qaraoke: [report it privately](../SECURITY.md).

## For developers

- **The kit,** `qaraoke-plugin`, is a Rust crate with the two calls, the list of parts, and a writer that makes a `.kar` from
  music and timed words. It is under Apache-2.0. Your plugin can have any license.
- **An example** reads the words of a `.lrc` next to a `.mid`.
- **A try-out** prints what Qaraoke reads through a plugin, and how many steps and how much memory it took.
- **API 1 stays.** A version of Qaraoke that can do more gets API 2, and goes on with plugins of API 1.
