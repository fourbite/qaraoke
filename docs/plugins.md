# Plugins

ปลั๊กอินเพิ่มของใหม่ให้ Qaraoke ทั้งเวที เกม หน้าตา และไฟล์เพลงแบบอื่น ใครก็ทำได้ แอปทำอะไรได้ ปลั๊กอินก็ทำได้ โดยไม่ทำให้เพลงสะดุด
และต้องขอก่อนใช้เน็ต มือถือของแขก หรือไมค์ จะใช้ได้ตั้งแต่รุ่น 0.5 ส่วนตลาดนัดแมวส้มที่มีปลั๊กอินให้ลอง มาในรุ่น 1.0

A plugin adds something to Qaraoke: a stage, a game, a look, or another kind of song file. Anyone can make one. What the
app can do, a plugin can do too, as long as singing goes on, and only after a yes for the network, the phones of guests and
the microphone.

**This is the plan for 0.5.** Nothing of it is in the app yet. Where the app turns out different, the same pull request
changes this page.

## What it can be

| | Made with | For example |
|---|---|---|
| [A look](#a-look) | No code | The colours, the typeface, the background and the sounds of a birthday |
| [A script](#a-script) | JavaScript | A stage on a truck, the points of two teams, messages from guests |
| [A reader](#a-reader) | WebAssembly | Songs in another kind of file |
| [A program outside](#a-program-outside) | Any language | Lamps that follow the music, the words over a live video |

A look and a script can come together. That makes a set for a party: one key changes everything, and one key changes it back.

## A package

A look, a script or both are a package: a file that ends in `.qaraoke`. It is a zip with a `plugin.json` and up to 200 files,
16 MB as it is and 32 MB unpacked. While you make it, the folder works as well.

| Field of `plugin.json` | |
|---|---|
| `api` | `1` |
| `id` | Its name for computers, such as `parade-truck`: 3 to 40 small letters, digits and hyphens. Another package with the same one is another version of it |
| `name`, `about` | What it is called and what it does, up to 40 and 200 characters. One text, or one for each language: `{"th": "เวทีรถแห่", "en": "Parade truck"}` |
| `version`, `by`, `license` | Which one it is, who makes it, and what others may do with it |
| `page` | Where to read more. The app shows it as text |
| `look`, `script` | The files with them. One of the two is enough |
| `settings` | Up to 8 questions for the person who uses it, such as the names of two teams. The app asks them in its own way |
| `uses` | What it [may use](#what-it-may-use) |

### A look

| Field | |
|---|---|
| `colors` | A value for each colour of a [theme](design.md#look) |
| `typeface` | A `.ttf` or `.otf`. The letters that it does not have are ours |
| `background` | A JPEG, PNG or WebP, dimmed like a picture of one's own |
| `sounds` | For the start and the end of a song, and for the countdown: each a `.wav` of up to 10 seconds |
| `words` | Some of the sentences of the app, such as the one before the next song, up to 60 characters each |

It keeps the rules of our own themes: each is dark, and every text has its contrast. One that breaks them is not taken, and the
app says which two colours are too close.

### A script

The words that a script gets are tried first, in [#181](https://github.com/fourbite/qaraoke/issues/181), and come here with
the answer. This much is settled:

- **It hears what happens:** a song, a line, a beat, the points, the next singer, a message from a guest, a key that it asked
  for.
- **It answers with shapes,** and the app draws them: rectangles, circles, paths, texts, and pictures of its package. A shape
  says where it moves and for how long, so a smooth picture needs no script for each frame.
- **It can do what a person can do with the keys:** the queue, the key, the speed, a pause, the next song. All of it can be
  undone, and a key that a person presses wins.
- **The words of the song belong to the app.** A script says where they stand, how large and in which colours, and the app
  looks after the contrast.
- **One plugin has the stage, one the background and one the look:** the one that was turned on last. Up to four more draw on
  top.
- **A late script misses its own picture and nothing else.** It never runs where frames are drawn or sound is made. One that is
  late again and again is stopped, and the app says which one.
- **Never a flash.** What covers much of the screen gets brighter at most twice in a second.

### What it may use

Each package has its own files, and 64 KB to remember things. For the rest it asks in `uses`, and the app asks the person
before the first use, for this plugin alone:

| `uses` | What the app says |
|---|---|
| `network`, with the name of each place | It can load from `example.com` and send there: which songs are sung, who sings, and what guests write |
| `home` | It can talk to devices on the home network, such as lamps |
| `phones` | Guests get up to 6 buttons and a line to write in on their [phones](remote.md) |
| `microphone` | It hears how loud and how high somebody sings, and never the sound |

No plugin gets another file of the computer, another program, or the sound itself. When a new version wants more than the one
before, the app asks again.

## A program outside

A program on the same computer can hear the same and do the same as a script, as JSON over a WebSocket. It is off until
somebody turns it on in the settings, listens to this computer only, and needs a code that the app makes.

## A reader

A reader gets the bytes of a file and gives back files that Qaraoke reads already: one `.kar`, or the three parts of an NCN
song. What comes back goes through the same checks and [limits](formats.md#limits) as every other song, so a reader brings no
new way to break the player. It can be made in every language that becomes WebAssembly.

### What a reader cannot do

| | |
|---|---|
| Files | It sees the bytes it is given and the endings of their names. Not the names, not the folder, no other file |
| Network, clock, screen, sound | None of them |
| Memory | 64 MB |
| Work | About a second for one file. Steps are counted, not time, so a slow computer gives the same answer |
| Its answer | The [limits](formats.md#limits) of the files it gives back, or up to 200 characters that say why it cannot read this one |

It runs in the background, where songs are read, and never where the sound is made. A file on which it stops or takes too
much is skipped with a reason, like every broken file. Singing goes on.

### One file

A plugin is one `.wasm` file, up to 16 MB, with

- **a custom section** named `qaraoke`, up to 4 KB of JSON:

  | Field | |
  |---|---|
  | `api` | `1` |
  | `name`, `version`, `by` | What it is called, and who makes it |
  | `page` | Where to read more. The app shows it as text |
  | `opens` | The endings it reads, such as `["lrc"]` |
  | `with` | The endings of files with the same name that it needs too, such as `["mid"]` |

- **`memory`**, exported
- **`qaraoke_space(length: i32) -> i32`:** a free place for so many bytes
- **`qaraoke_read(place: i32, length: i32) -> i64`:** reads what the app has put there. The upper half of the number is the
  place of the answer, the lower half its length

It imports nothing: a file that does is refused. So is one that opens `kar`, `mid`, `lyr` or `cur`, which are ours.

In both directions the bytes are a list of parts. Each is one byte with the length of a name, the name, four bytes with the
length of the content (the lowest first), and the content.

| | Names of the parts |
|---|---|
| To the plugin | The ending of each file, such as `lrc` and `mid` |
| Back | `kar`, or `mid`, `lyr` and `cur`, or `error` with a text |

Each file gets a fresh start. Nothing stays from one song to the next.

## In the app

- **Settings, Plugins** adds one from a file, turns it on and off, and removes it. Before that it shows the name, the version,
  who makes it, what it does and may use, and that Qaraoke neither made nor checked it.
- **Cmd + Shift + X** turns all of them off at once, on every screen, and on again.
- **After an end that was not normal,** the app starts without plugins once, and says so.
- **An ending belongs to one plugin.** When a second one opens it too, the one that was turned on last does, and the settings
  say so.
- **The app keeps a copy** with its other data. It looks for plugins on the internet only when somebody opens the
  [market](#the-market).
- **Songs of a plugin that is off** stay in the library as out of reach, with everything the user chose for them.
- **Another version of a plugin** reads its songs again.
- **A report of a problem** says how many plugins are on, not which.

## The market

From 1.0 on, `ตลาดนัดแมวส้ม`, the orange cat's market, shows plugins as the stalls of a night market: a picture, who made it, what
it does and what it may use. One key tries a plugin for one song, and another one keeps it.

![A drawing of the market](images/market.png)

- **It opens with plugins of our own.** They are in this repository, and made with nothing but what is on this page. Whether
  others can have a stall is decided later.
- **Everything in it is free,** has an open license, and is code that a person can read. So there are no readers in it, and
  neither songs nor places to get them.
- **What was checked is what is installed.** The list has the SHA-256 of each package, and the app takes no other.
- **The app asks for the list when somebody opens the market,** and sends nothing with it.
- **A stall can be closed.** The app turns the plugin off the next time it sees the list, and says why.

## Who answers for a plugin

Qaraoke comes without any. What is in the market was made or checked by us. A plugin from a file was not, and the app says so.
We do not list, recommend or link to those. Whether a reader may read a kind of file is for those who make it and use it to
know. Issues here are about Qaraoke, the market and the kits.

A way out of the closed box, or around a question of the app, is a security problem of Qaraoke:
[report it privately](../SECURITY.md).

## For developers

- **The kit for packages:** `qaraoke --try <folder>` opens the app with the package, shows every change at once, and says what
  is wrong and in which line. `qaraoke --check <folder>` measures it against the limits. A folder to start from has an example,
  the types for an editor, and a page for an AI helper, so that somebody who writes no code can say what they want.
- **The kit for readers,** `qaraoke-plugin`, is a Rust crate with the two calls, the list of parts, and a writer that makes a `.kar` from
  music and timed words. It is under Apache-2.0. Your plugin can have any license.
- **An example** of a reader takes the words of a `.lrc` next to a `.mid`.
- **A try-out** prints what Qaraoke reads through a reader, and how many steps and how much memory it took.
- **API 1 stays.** A version of Qaraoke that can do more gets API 2, and goes on with plugins of API 1.
