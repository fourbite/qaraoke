# Plugins

ปลั๊กอินเพิ่มของใหม่ให้ Qaraoke ทั้งเวที เกม หน้าตา และไฟล์เพลงแบบอื่น ใครก็ทำได้ แอปทำอะไรได้ ปลั๊กอินก็ทำได้ โดยไม่ทำให้เพลงสะดุด
และต้องขอก่อนใช้เน็ต มือถือของแขก หรือไมค์ จะใช้ได้ตั้งแต่รุ่น 0.5 ส่วนตลาดนัดแมวส้มที่มีปลั๊กอินให้ลอง มาในรุ่น 1.0

A plugin adds something to Qaraoke: a stage, a game, a look, or another kind of song file. Anyone can make one. What the
app can do, a plugin can do too, as long as singing goes on, and only after a yes for the network, the phones of guests and
the microphone.

**This is the plan for 0.5.** The app can read songs through [a reader](#a-reader), show [a look](#a-look) and
run [a script](#a-script), and [the settings](#in-the-app) add them. [The kit for packages](#make-a-stage-or-a-look) and
[the one for readers](#make-a-reader) work too.
Where the app turns out different, the same pull request changes this page.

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
16 MB as it is and 32 MB unpacked. While you make it, [the folder works as well](#make-a-stage-or-a-look).

| Field of `plugin.json` | |
|---|---|
| `api` | `1` |
| `id` | Its name for computers, such as `parade-truck`: 3 to 40 small letters, digits and hyphens. Another package with the same one is another version of it |
| `name`, `about` | What it is called and what it does, up to 40 and 200 characters. One text, or one for each language: `{"th": "เวทีรถแห่", "en": "Parade truck"}` |
| `version`, `by`, `license` | Which one it is, who makes it, and what others may do with it, up to 20, 40 and 40 characters |
| `page` | Where to read more, up to 200 characters. The app shows it as text. It can be left out |
| `look`, `script` | The names of the files with them, such as `look.json`. One of the two is enough |
| `place` | [Where the script draws](#where-it-draws): `stage`, `background` or `top`. Without it, `top` |
| `settings` | Up to 8 questions for the person who uses it, such as the names of two teams. The app asks them in its own way |
| `uses` | What it [may use](#what-it-may-use) |

Every text is plain and on one line. Marks that nobody sees, or that turn the direction of a text, are refused, and so
are more than 5 marks above or below one letter. `plugin.json` and
the file of the look have up to 64 KB each.

**A question in `settings`** has an `id` (up to 40 small letters, digits and hyphens), a `name` (up to 40 characters, one text or one
for each language), a `kind`, and `start`, the answer until somebody gives another one:

| `kind` | `start` | Also |
|---|---|---|
| `text` | Up to 40 characters, or `""` | |
| `number` | A whole number | `from` and `to`, up to a million, and `step`, which is 1 without it |
| `choice` | The `id` of a choice | `choices`: 2 to 20, each with an `id` and a `name` |
| `switch` | `true` or `false` | |

```json
"settings": [
  {"id": "left", "name": {"th": "ทีมซ้าย", "en": "Left team"}, "kind": "text", "start": "Red"},
  {"id": "lamps", "name": "Lamps", "kind": "number", "from": 0, "to": 10, "start": 5}
]
```

A script gets the answers as [`settings`](#what-it-hears), by their `id` and with the type that `start` has: `{"left": "Red", "lamps": 5}`.

**The zip** has its files stored or deflated, without a password and without ZIP64. Links are refused, and so are the same name
twice, a name with `..`, `\`, `:` or a `/` at its start, files that share their bytes, and sizes that are not so. A zip that was
written into a pipe, as with `zip -r - .`, does not say its sizes in front of each file and is refused too: let `zip` write into a
file. `plugin.json` is at its top, not in a folder. The app unpacks it into memory and never onto the disk.

### A look

The file that `look` names is JSON, with any of these. What is not there is as somebody chose it in the settings. All of that is
kept, and shows again when the look is turned off.

| Field | |
|---|---|
| `colors` | A value for each colour of a [theme](design.md#look), such as `"accent": "#FFB52E"`, and a list of four for `fireworks` |
| `typeface` | A `.ttf` or `.otf`, of which the regular weight is used. The letters that it does not have are ours |
| `background` | A JPEG, PNG or WebP, dimmed like a picture of one's own |
| `sounds` | `start` and `end` of a song, and `countdown` for the last ten seconds of the year: each a `.wav` of up to 10 seconds |
| `words` | Some of the [sentences](#the-sentences) of the app, up to 60 characters each. One text, or one for each language |

It keeps the rules of our own themes: each is dark, and every text has its contrast. One that breaks them is not taken, and the
app says which two colours are too close.

- **Dark** means that every text is brighter than what is behind it, by 4.5 to 1. `text` is also brighter than `accent`, by 1.5 to 1,
  so that everybody sees how far a line is sung.
- **When `muted` is darker than in our themes,** pictures get darker too, also the own one of the person.
- **Thai needs all of its letters,** and a place for each mark in the table `GPOS`. Otherwise all of it is written in ours. So is a
  letter that is over twice as wide as the text is large, that reaches far into the lines next to it, or that nobody can see.
- **A glyph that is too large** for that is empty, also when letters only turn into it. The app does not check where `GPOS` moves
  letters that fit, so a typeface can still put them on each other or on the lines next to them.
- **A typeface has 16 to 16,384 units** for the size of a text. The outlines of an `.otf` are in the same units.
- **A typeface has at least** the Latin letters without marks, the digits and a space. A file with a broken outline is refused.
- **The tables `GSUB` and `GPOS` have up to 500,000 names each:** what is on for each language, and the lookups with their parts and
  rules, also when many names are for the same place. When a rule names a lookup, all of that counts again, and ten may name each
  other in a row. Large fonts for programming have about 120,000.
- **A sound** has one or two channels, with 8 to 32 bits or numbers with a point, and 8,000 to 192,000 frames in a second. The app
  makes it quiet enough to stay under a song. A song that is skipped has no sound at its end.

#### The sentences

| Name | Where it stands | As it is |
|---|---|---|
| `next_song` | Above the title in the break | `เพลงต่อไป`, `Next song` |
| `idle` | Under the clock | `พิมพ์ชื่อเพลงเพื่อเริ่มร้อง`, `Type the name of a song to start singing` |
| `summary` | On top of the summary of the night, also in its picture | `ค่ำคืนแห่งเสียงเพลง`, `A night of songs` |
| `new_year` | The greeting at midnight, above the year | `สวัสดีปีใหม่`, `Happy New Year` |

A long one gets smaller or takes a second line. [`plugins/temple-fair`](../plugins/temple-fair) is a look of our own, made with nothing
but this:

![A look on each screen: the picker, the stage, the score, the break, the clock, the summary, the countdown and the greeting](images/look.png)

### A script

One file of JavaScript, up to 512 KB, with one function: `hear(event)`. The app calls it when something happens. It gives back
[a picture](#a-picture), and the app draws it. When it gives back nothing, the last picture stays.

```js
function hear(event) {
    if (event.what !== "start") return;
    return { parts: [{ name: "moon", shapes: [{ circle: [event.width - 20, 15, 6], color: "#e8dcb0" }] }] };
}
```

The screen is 100 high, and as wide as its shape says: 177.8 on a television. The corner at the top left is `0, 0`. Every time is
in milliseconds of the song, at its own speed. So a song that is sung slower also moves slower, and a pause stops everything.

It runs [in a closed box](decisions.md#23-scripts-run-in-the-closed-box-too), with a thread of its own, and never where frames are
drawn or sound is made. It begins when somebody turns it on, and goes on from one song to the next with all that it knows, but each song begins with an empty picture. There are no files, no network,
no modules, no timers, no promises that come true, no `console`, no `Date`, no `performance` and no `Atomics`. `Math.random` gives the same
numbers on every computer.

Besides drawing, it can [do](#what-it-does) what a person does with the keys.

#### Where it draws

| `place` | |
|---|---|
| `background` | Below everything, in the place of the picture that somebody chose |
| `stage` | Over the background, all around the lyrics. Only this one can [move the lyrics](#the-lyrics) |
| `top` | Over both |

The one that was turned on last has the stage, and so for the background. Up to four lie on top, in the order in which they were
turned on. A fifth is kept and stays off.

**The words of the song are always the highest,** also over a script on top, so that nothing can hide them. So is the sign
that the app listens. The app draws them,
from the sound that was played. No script can make them late.

#### What it hears

| `event.what` | With | When |
|---|---|---|
| `start` | `width`, `title`, `artist`, `singer`, `length`, `key`, `speed`, `guide`, `number`, `settings`, `remembered` | A song begins. `artist` and `singer`, who sings, are `""` when nobody knows. `length` is in milliseconds, and the next three are as in `tune`. `number` is how many songs there were before it since the app was started. `remembered` is what the script [keeps](#what-it-asks-for), or `null`. It comes with the same `number` again when the window gets another shape, when somebody deletes the name of the singer, and after an answer that [was not taken](#when-something-goes-wrong). Draw everything each time |
| `line` | `line`, `text`, `times` | Another line is on. The first is 0. `times` has the pieces of the line, each with when it is sung: `[[12000, "la "], [12400, "la"]]` |
| `beat` | `beat`, `bar`, `every` | With each beat, as the time signature of the song counts them. The first beat of a bar is 0, and `every` is the time until the next one. `bar` counts from 0 too, and a bar that is cut off by another time signature counts as one |
| `tune` | `key`, `speed`, `guide` | The song is played in another way now: so many semitones up or down, in percent, and whether the guide melody is on |
| `pause`, `play` | | The song stands still, or goes on |
| `end` | `points`, `number` | The song with this `number` has ended with this [score](design.md#score), from 0 to 100, or `null` without one. It may be one whose `start` the script never heard. This is for remembering it: what is drawn now is not seen in the next song, which begins with an empty picture |
| `queue` | `songs`, `count` | Other songs wait, or in another order. `songs` has the first 50, the next one first, each with `id`, `title`, `artist`, `singer` and `own`, which is `true` when this script has put it there. `count` is how many there are. This is also the first thing that a script hears when no song is on |
| `found` | `search`, `songs` | The answer to a [`search`](#what-it-does): up to 20 songs, each with `song`, its number for this script, `title` and `artist` |
| `key` | `key` | Somebody pressed [a key](#what-it-asks-for) that the script wants, such as `"F1"` |
| `wake` | | The time has come that the script [asked for](#what-it-asks-for) |
| `phone` | `button`, `text`, `name` | Only [with the phones of guests](#what-it-may-use): somebody pressed the button with this name, and `text` is `""`, or wrote this text, and `button` is `""`. `name` is what the guest typed as a name, and nobody checks who it is. [On the phones of guests](#on-the-phones-of-guests) has the limits |
| `voice` | `loud`, `high` | Only [with the microphone](#what-it-may-use), ten times in a second while it listens: how loud it is, from 0 to 1, and the note that somebody sings, as in MIDI, or `null`. 60 is the C in the middle, and 60.5 a quarter tone above |
| `refused` | `do`, `why` | Something that the script wanted to [do](#what-it-does) was not done |

Each also has `at`, its place in the song, and `now`, the milliseconds on the clock of the app, which goes on during a pause and between two songs. The `at` of a line is when its first word is sung, which can be later: up to three seconds, and
for the first line a whole intro. That of everything but a beat and a line is where the stage last showed the song. `settings` has the answers to its [questions](#a-package). After another answer, the script begins anew once nobody has changed one for 0.7 seconds: it forgets everything but what it [keeps](#what-it-asks-for), and hears `start` and the `line` that is on. Its last picture stays until it gives a new one. When a script is behind, it hears only the last of several beats, lines, queues and the like. Only 32 things wait for it. After that it still hears of songs, the queue and its `wake`, and nothing else.
`hear` can be a `function`, a `const` or a `let`. It answers at once, so not with `async`, and `null` or nothing changes nothing.
While the stage is on no screen, it hears everything but lines and beats.

More can come in API 1. So a script leaves out an `event.what` that it does not know, and the app leaves out a field of an answer that
it does not know.

```js
let lamp = 0;
function hear(event) {
    if (event.what === "beat") lamp = event.beat;
    else if (event.what !== "start") return;
    const shapes = [0, 1, 2, 3].map((number) => (
        { circle: [20 + number * 5, 20, 1.5], color: number === lamp ? "#ffd27a" : "#7a5a35" }
    ));
    return { parts: [{ name: "lamps", shapes }] };
}
```

#### What it does

An answer can have a list of up to 8 things in `do`. Each goes the same way as its key, so people see what happened.

| One thing in `do` | |
|---|---|
| `{search: "รัก"}` | Looks for songs, as in the picker. `found` has them, a moment later |
| `{add: 12}` | Puts a song at the end of the queue, by its `song` in `found`. It has no singer. When nobody sings or waits, it starts, as one from a phone does |
| `{move: 7, to: 0}` | Moves a song that waits to another place, by its `id` in `queue`. 0 is the next one, and a number that goes too far is the last place. Only its own |
| `{remove: 7}` | Takes a song out of the queue. Only its own |
| `{pause: true}`, `{pause: false}` | Holds the song, or goes on |
| `{next: true}` | Leaves the song for the next one. Without one, the song ends. In the break between two songs there is none to leave |
| `{key: 2}`, `{speed: 90}` | In semitones, and in percent. A number that goes too far is cut to what the keys can do |
| `{place: 30000}` | Goes to this place in the song, in milliseconds |
| `{guide: false}` | Turns the guide melody off or on |
| `{say: "ทีมส้มนำ"}` | Says one line of up to 60 letters at the top of the stage, behind the name of the package, for six seconds |
| `{sound: "horn.wav"}` | Plays a `.wav` of the package, by the rules for [the sounds of a look](#a-look). All of them together have up to 4 million frames, which is a minute and a half at 44,100 in a second. One at a time is heard, and it ends when the script is turned off |

- **A person wins.** For 5 seconds after somebody pressed a key or clicked, no script changes the same: the queue, the key, the speed, the place, the guide melody, or
  which song is on and whether it goes on.
- **Three songs** of a script wait in the queue at most. The app counts them from its start on.
- **Twenty things in a minute,** also those that are refused. After that nothing is done.
- **Nothing stays.** The key, the speed and the guide melody go with the song, and the next time it is as people left it. When somebody changes one of them
  after the script did, they go on from what they hear, and only that one is kept. No script touches the favourites, the names, the folders or the settings of the app.
  A song that it adds and somebody sings is in the history like any other, without a name.
- **When nobody touched the computer and no song was on for 15 minutes,** a script starts neither a song nor a sound, as with a song from a phone. A song that has just ended
  counts as somebody there, so a party that is run from phones keeps its applause.
- **What is for a song is never done to the next one.** When it is another one by the time of the answer, only the things for the queue, a search, a line and a sound count.
- **A `start` or a `line` that comes again** draws, and does nothing a second time. Only when the script begins anew, it does: after another answer to its questions, and when somebody deletes the name of a singer.

What was not done comes back as `refused`, with its name in `do` and one of these in `why`:

| `why` | |
|---|---|
| `"person"` | Somebody has just done the same |
| `"many"` | It was too much for a minute. This comes once, and not again until something could be done |
| `"full"` | Three songs of the script wait already |
| `"gone"` | There is no song on, the song or the entry is not there or not its own, or the song has no guide melody |
| `"now"` | The countdown fills the screen, somebody puts words on a song, or nobody is there |

```js
function hear(event) {
    const lines = { start: event.title, refused: "ไว้ทีหลังนะ" };
    const text = lines[event.what];
    const answer = { keys: ["F1"] };
    if (event.what === "key") answer.do = [{ key: 2 }, { say: "สูงขึ้นอีกนิด" }];
    if (text) answer.parts = [{ name: "title", shapes: [{ text, at: [80, 20] }] }];
    return answer;
}
```

#### What it asks for

| In an answer | |
|---|---|
| `wake: 5000` | To hear `wake` so many milliseconds later, on the clock of the app and not in the song. 100 at least, and a day at most. There is one such time: another `wake` takes its place |
| `keys: ["F1", "F2"]` | To hear these keys, and no others from now on. `F1` to `F8` are free for plugins, and the app itself uses none of them. They are the same with a Thai and an English layout. When two scripts want the same key, both hear it. On a Mac they need Fn, unless the settings of the system say otherwise |
| `remember: {red: 3}` | To keep this, as `remembered` in every `start` from now on, also when the next song follows at once. Any value of up to 64 KB as JSON, and `null` forgets it. It is on the disk two seconds later, stays for the next version by the same maker, and goes with the plugin. When somebody deletes the name of a singer, every script begins anew, and one with this name in what it remembers forgets all of that, also when it is off, damaged or was replaced by one of another maker |
| `phones: {buttons: ["ส้ม", "ฟ้า"], write: true}` | What guests have [on their phones](#on-the-phones-of-guests) from now on, in the place of what was there. `{}` takes it away |

What an answer leaves out stays as it was. One that begins anew, also with the next song after it was stopped, has no keys, no `wake` and nothing on the phones until it asks again.

```js
let points = { red: 0, blue: 0 };
function hear(event) {
    if (event.what === "start") points = event.remembered ?? points;
    if (event.what === "key") points[event.key === "F1" ? "red" : "blue"] += 1;
    else if (event.what !== "start") return;
    const text = `${points.red} : ${points.blue}`;
    return { keys: ["F1", "F2"], remember: points, parts: [{ name: "points", shapes: [{ text, at: [80, 20] }] }] };
}
```

#### On the phones of guests

With a yes to `phones`, a script can put buttons and a line to write in on [the page that guests have open](remote.md), under the queue and
below the name of the package. Guests see them while phones can join and the script is on and not stopped, and a few seconds after that at most.

- **Up to 6 buttons,** each with a name of its own of up to 12 characters, by the rules for the texts of [a package](#a-package). `write: true` adds the line, for up to 80 characters.
- **The page draws them** like its own. A name is only a text there. No HTML, style or script of a package reaches a phone.
- **What comes is one line,** without the signs that nobody sees or that turn the direction of a text. The name of the guest has up to 40 characters.
- **One message in 5 seconds** from each phone, and 60 in a minute from all. The page says when the next one can go. 16 of them wait for a script at most.
- **Cut what you keep,** as below. A name and a text together can be longer than the 100 letters of a text in a picture. When the script draws such a text in its later
  answers too, to a beat or a line, those are wrong, and they do count for [the end](#when-something-goes-wrong).
- **No message stops a script by itself.** When its answer to `phone` is late or wrong, it is not taken, and that does not count for the end. Neither does what it then hears again.
- **Nobody reads what guests write before you show it.** The person at the computer can end it with Cmd + Shift + X.

```js
let wall = [];
function hear(event) {
    if (event.what === "phone") {
        const line = event.button || event.text;
        wall = [...wall, `${event.name}: ${line}`.slice(0, 60)].slice(-3);
    }
    const shapes = wall.map((text, row) => ({ text, at: [60, 70 + row * 8], size: 4 }));
    const title = { text: "เขียนถึงเวทีได้เลย", at: [60, 62], size: 4, color: "#ffb224" };
    return {
        parts: [{ name: "wall", shapes: [title, ...shapes] }],
        phones: { buttons: ["ปรบมือ", "อีกเพลง"], write: true },
    };
}
```

#### A picture

| | |
|---|---|
| `parts` | A list in the order in which they are drawn, the lowest first. Each has a `name` and `shapes` |
| `lyrics` | [Where the lyrics are](#the-lyrics) |

What an answer leaves out stays as it was. A part without `shapes` keeps those it has and costs nothing, and one that is not in
the list goes away. So a script draws its hills once, and only its lamps with every beat:

```js
function hear(event) {
    const hills = { name: "hills" };
    if (event.what === "start") hills.shapes = [{ path: [[0, 80], [40, 50], [90, 80]], color: "#16204a" }];
    const lamp = { name: "lamp", shapes: [{ circle: [80, 20, 3], alpha: event.beat === 0 ? 1 : 0.4 }] };
    return { parts: [hills, lamp] };
}
```

#### Shapes

| Shape | |
|---|---|
| `rect: [x, y, width, height]` | `round` is the radius of its corners, up to half of the shorter side. With `round: 100` it is a pill |
| `circle: [x, y, radius]` | |
| `path: [[x, y], [x, y], [x, y]]` | 3 to 100 points, filled. Two of its sides may touch, but not cross |
| `text: "…"` | One line of up to 100 letters. `at: [x, y]` is its middle and `size` its height, from 1 to 20, and 6 without it. It comes in the next smaller of a few sizes. One with picture letters, such as a cat's face, is not drawn, and neither is a third one on the same place. The place of a text is as wide as its `size` for each letter, and one and a half times as high |
| `image: "wheel.png"` | A JPEG, PNG or WebP of the package. `at: [x, y, width, height]` |
| `group: [ … ]` | Shapes that move together, up to four groups deep |

All of them can have a `color` such as `"#ffb224"`, which is white without it, an `alpha` from 0 to 1, and a
[`move`](#how-a-shape-moves). The colour of an image is its own, and that of a group does nothing.

```js
function hear() {
    return { parts: [{ name: "all", shapes: [
        { rect: [10, 10, 30, 12], round: 2, color: "#8a2f4d" },
        { circle: [60, 16, 6], color: "#b8893b" },
        { path: [[80, 10], [92, 10], [86, 22]], alpha: 0.5 },
        { text: "งานวัด", at: [25, 16], size: 5 },
        { group: [{ circle: [100, 16, 2] }, { circle: [106, 16, 2] }], move: { by: [0, 5], over: 800, again: "back" } },
    ] }] };
}
```

#### How a shape moves

A shape says where it goes and for how long, and the app moves it. A smooth picture needs no answer for each frame.

| `move` | |
|---|---|
| `by: [x, y]` | So far to the right and down |
| `turn` | So many degrees with the clock, around its middle. A text and an image go round with their group, but stay upright |
| `grow` | So many times as large, from its middle, up to 20. With all groups around it, a shape gets no more than 20 times as large either |
| `alpha` | Its `alpha` goes to this part of what it is |
| `from` | When it begins, such as `event.at`. Without it, with the song. It can be below 0 |
| `over` | How long it takes, 1000 without it and 50 at least |
| `again` | `true` goes on again and again from the start, and `"back"` goes there and back. `over` is one way of that |

The time counts from a place in the song and not from the answer. So a late answer makes nothing jump, and a shape that is drawn
again with the same `move` goes on where it was.

```js
function hear(event) {
    if (event.what !== "beat") return;
    const ring = { circle: [80, 40, 5], alpha: 0.7, move: { grow: 2, alpha: 0, from: event.at, over: event.every } };
    const wheel = { group: [{ rect: [76, 79, 8, 2] }, { rect: [79, 76, 2, 8] }], move: { turn: 360, over: 2000, again: true } };
    return { parts: [{ name: "ring", shapes: [ring] }, { name: "wheel", shapes: [wheel] }] };
}
```

When the system asks for less motion, a shape is where it goes, without the way there. One that goes there and back stays where it is.

#### The lyrics

| `lyrics` | |
|---|---|
| `y` | The middle of the current line, from 30 to 85, and 50 without it. The app keeps both lines on the screen, and below the place for the title, the singer and what it says at the top. So a large line does not go up to 30 |
| `size` | From 0.5 to 1 of the usual size. Never too small to read from the sofa |
| `sung`, `rest` | The colours of the part that is sung, and of the other one |

They count in the answer to `start` and to `line`, so that the words never jump with the beat. What is left out inside of `lyrics` goes
back to its usual value. Without `lyrics`, all of it stays as it was.

A colour that cannot be read on a dark place is not taken, and neither are two that look alike. Where a script is too bright behind the
lyrics, the app puts something dark there, and also behind the title and what else it says at the top. Behind the
lyrics that stays until the next song.

```js
function hear(event) {
    if (event.what !== "start") return;
    return {
        lyrics: { y: 42, size: 0.62, sung: "#ffb224", rest: "#f5f3ff" },
        parts: [{ name: "board", shapes: [{ rect: [20, 20, event.width - 40, 45], color: "#0b0b12" }] }],
    };
}
```

#### Limits of a script

| | |
|---|---|
| One answer | 50 ms, in which its own thread has worked. A computer that is busy with other things takes nothing away from that |
| The answer to `start` | 500 ms, because it draws everything. The first one has loading the script in it |
| The smallest shape | One pixel of the screen, in both directions. What is thinner is not drawn. On a television with 1080 lines a pixel is a little less than 0.1 |
| Shapes | 500 in a picture, in up to 16 parts. A `group` counts as one too, next to what is in it. On a slow computer about 200 of them can be new with every beat |
| Paths and texts | 5,000 points and 2,000 letters in a picture. Each mark above or below a Thai letter counts as a letter |
| What all scripts cover | The screen 10 times over, each shape with the box around it, and the smallest as three thousandths of the screen. What is outside of the screen costs nothing. They share that evenly, and what one leaves is for the others. A path counts once more for every 8 corners. What comes after that is not drawn. On a computer that cannot keep up it is less |
| Pictures | 32 in the package, each with up to 8 million pixels. A longer side than 2560 is made smaller, and after that all of them have 8 million together. None is drawn larger than 800. The `background` of a look in the same package is none of them: a script that draws it too needs a copy under another name |
| An answer | 32 lists or objects in each other, and 256 KB in the form in which the app takes it. That is not JSON: a number has 9 bytes there |
| Memory | 32 MB for what the script keeps. With the engine itself, its box can take up to 48 MB |

**A number that goes too far is cut to the limit:** `y` and `size`, `alpha`, `round`, `grow`, `over` up to 10,000,000, `turn` up to
10,000 in both directions, `from` up to 100,000,000, and places and sizes up to 10,000. A width, a height or a radius below 0 is 0.

**The whole answer is not taken** when it has more shapes, parts, points, letters or bytes than above, or

- a number that is none, such as `NaN`, `Infinity` or `null`, or a place without all of its numbers
- a thing in `do` that is none of those [above](#what-it-does), or two of them at once, or a sound that the package does not have
- a key that is none of `F1` to `F8`, or more than 64 KB to remember
- more than 6 buttons, the same one twice, or a name that is empty, longer than 12 characters or not plain
- a colour that is not like `#1a2b3c`, or `again` that is not `true`, `false` or `"back"`
- a shape that is none of the six or two of them at once, or a text or an image without `at`
- a path with fewer than 3 or more than 100 points, or whose sides cross
- a text or a name of a part with more than 100 letters or more than one line
- two parts with the same name, or a part without `shapes` that was not there before
- an image that the package does not have, or groups more than four deep

**Never a flash.** The app draws a very small picture of the whole screen for itself, 128 x 72 points, after everything lies on top of each
other. In no part of a third of the width and half of the height may more than a quarter get brighter a third time in a second, or
turn to a strong red. When it would, the last picture stays for a moment, with everything on it. The points are other ones at each start of
the app.

- **Lamps that take turns count as one that flashes,** whatever their colour. When many of them get brighter within a tenth of a second,
  that is one flash, and the next one is half a second later at the earliest, also when it is other lamps.
- **A pulse of the whole stage on each beat** stutters from about 110 beats in a minute on. So do large bars that jump with the beat, and lamps of which
  another third is bright with each beat. Let them go with every second beat, or let something small pulse: less than a
  quarter of such a part.
- **A text** can be everywhere in its place or nowhere, as far as the app knows. One that changes into another one there, or goes more than half
  a letter farther, counts as one that comes and goes.
  So a line of up to 6 can go sideways as fast as it likes. Many lines that rise, as at the end of a film, are never held when they go no farther than half
  their `size` in a second, and stand one and a half sizes apart or more. Two for a text of 4 is slow, but larger letters may go faster.

#### When something goes wrong

An answer that is late, that throws, or that is not a picture is not taken. The last picture stays, and the script hears `start` and the
`line` that is on, so that it can draw everything again. After three of those in a row, or 10 times in a minute, it is stopped until the next song. One line on
the stage says which one it was, and that it was too slow or has a mistake. Its row in the settings has the text of the error too.
A wrong or late answer to `phone` counts for none of that. The `start` and the `line` come again once after it, and what is wrong with those answers does not count either.

A script that does not end 2 seconds after it was asked begins anew, once in a song. The second time it is stopped too, also when that was with `phone`.
One that begins anew, for this reason or with the next song after it was stopped, has forgotten everything but what it [keeps](#what-it-asks-for).

### What it may use

Each package has its own files, and 64 KB to remember things. For the rest it asks in `uses`, and the app asks the person
before the first use, for this plugin alone:

| `uses` | What the app says |
|---|---|
| `network`, with the name of each place | It can load from `example.com` and send there: which songs are sung, who sings, and what guests write |
| `home` | It can talk to devices on the home network, such as lamps |
| `phones` | Guests get up to 6 buttons and a line to write in on their [phones](remote.md), and it reads what they send, with their names |
| `microphone` | It hears how loud and how high somebody sings, and never the sound |

**The microphone and the phones of guests are there so far.** The question and the page of the plugin mark each of the others as not in this version yet, and the plugin runs
without them. A yes of today does not count for them: the version that has one turns the plugin off until somebody was asked again. The microphone listens when somebody has chosen one in the settings and a song plays, never because a plugin wants that.

```json
"uses": {"network": ["api.example.com"], "home": true, "phones": true, "microphone": true}
```

`network` names 1 to 5 places, each up to 80 characters: small Latin letters, digits, hyphens and dots, without `https://`, a port or
an address in numbers. A name that is not in the table is refused, because the app could not say what it means. The yes is for this
very file. The next version asks again, with what is new in it marked, and a yes that somebody took back stays taken back,
also when a version in between did not ask. A package with the same `id` from another `by` starts without any of that.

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
| Input | 4 MB for one file, and 5 MB for all files of a song |
| Work | 200 million steps for one file. Ordinary work takes about a second at most, but a plugin that is made to be slow can take [far longer](#how-many-steps). Steps are counted, not time, so a slow computer gives the same answer |
| Its answer | The [limits](formats.md#limits) of the files it gives back, or up to 200 characters that say why it cannot read this one |

It runs in the background, where songs are read, and never where the sound is made. A file on which it stops or takes too
much is skipped with a reason, like every broken file. When the plugin gives a reason, the list shows that as plain text on one line. When it gives back a
broken song, the list says that this came from the plugin. Singing goes on. The app can stop it at any time, such as when the
plugin is turned off or the app ends.

![The skipped files in Thai and in English, with a reason for each](images/skipped-by-plugin.png)

### One file

A plugin is one `.wasm` file, up to 16 MB. Up to 1 MB of that can be code, which is all but the data and the sections with a
name. It has

- **a custom section** named `qaraoke`, up to 4 KB of JSON:

  | Field | |
  |---|---|
  | `api` | `1` |
  | `name`, `version`, `by` | What it is called, and who makes it, up to 40, 20 and 40 characters |
  | `page` | Where to read more, up to 200 characters, or `""`. The app shows it as text |
  | `opens` | The endings it reads, such as `["lrc"]`, 1 to 8 of them |
  | `with` | Up to 8 endings of files with the same name that it needs too, such as `["mid"]`, or `[]`. It gets those that lie next to the file, so it has to say itself when one is missing |

  Every field has to be there. Every text is plain and on one line, as in [a package](#a-package). Another file with the same `name` and
  `by` is another version of it. An ending has up to 16 small letters and digits, without a dot.

- **`memory`**, exported
- **`qaraoke_space(length: i32) -> i32`:** a free place for so many bytes
- **`qaraoke_read(place: i32, length: i32) -> i64`:** reads what the app has put there. The upper half of the number is the
  place of the answer, the lower half its length

It imports nothing: a file that does is refused. So is one that

- opens `kar`, `mid`, `lyr` or `cur`, which are ours
- has a start function. What has to be done first belongs in `qaraoke_space`
- has more than one memory, more than one table or one with over 100,000 places, over 10,000 functions, or over 1,000 globals
  or pieces of data. No reader needs that many, and such files can take long to load
- has a function with over 32 parameters or about 30,000 locals, or functions of under 40 bytes on average, once all of them
  together have 1,000 bytes. Compilers put such small functions into others when they optimize
- needs a feature that is not there: SIMD, exceptions, 64-bit memory, functions and blocks with more than one result, or sums
  in the place of a piece of data

[What the compilers make](#what-the-compilers-make) by default fits.

Places and lengths are numbers without a sign. All of an answer together has up to 5 MB.

In both directions the bytes are a list of parts. Each is one byte with the length of a name, the name, four bytes with the
length of the content (the lowest first), and the content.

| | Names of the parts |
|---|---|
| To the plugin | The ending of each file, such as `lrc` and `mid` |
| Back | `kar`, or `mid`, `lyr` and `cur`, or `error` with a text |

Each file gets a fresh start. Nothing stays from one song to the next.

### How many steps

`cargo run --release -p qaraoke-plugins --example steps` measures it. On 2026-12-29:

| | Steps | Apple M-series | GitHub's Windows machine | GitHub's Mac with Intel, a slow one |
|---|---|---|---|---|
| **A reader of 4 MB**, the largest song: takes each byte, changes it, adds it to a checksum, writes it, and copies all of it once more | 155 million | 0.2 s | 0.4 s | 0.7 to 1.1 s |
| **All steps**, spent on numbers | 200 million | 0.3 to 0.6 s | 0.2 to 0.5 s | 0.8 to 1.7 s |
| **All steps**, spent on what is slow there: reading all over the 64 MB with some work in between, rounding fractions, or calls | 200 million | 1.9 s | 2.4 s | 3.3 to 4.8 s |
| **All steps**, spent on waiting for the memory: a chain through the 64 MB, each place far from the one before | 200 million | 18 s | 21 s | 18 s |

So the largest song fits, and most songs are far smaller. Only a plugin that is made to be slow takes much longer than a
second, and it takes that in the background. The last row is the worst we know. Fewer steps would not leave enough for a song
of 4 MB, so a read can be stopped instead: a plugin gets its steps in portions of a million, and before each one the app can
say that nobody wants the answer any more. A portion took up to a tenth of a second here. The number can go up later, but not down: a plugin that reads a file today has to
read it in every later version.

### How much memory it takes to add one

Adding a plugin has no steps to count, because it is only translated then. A few bytes of code can become a hundred times as
much, so the code has a limit of its own. `cargo test --release -p qaraoke-plugins --test adding -- --nocapture` adds the worst
files we found, each with 1 MB of code and 14 MB of data. On 2026-12-29:

| | Most memory | Of that, stays with the plugin | Time |
|---|---|---|---|
| **Loops inside loops**, the most memory | 175 MB | 111 MB | under 0.1 s |
| **Functions with 30,000 locals**, the most time | 80 MB | 15 MB | 0.7 s on Apple M-series, 2 s on GitHub's Windows machine, the same on its Mac with Intel |

64 MB of the most is the memory of the plugin itself, which it has only for a moment here. The test fails when one of them takes
over 192 MB. The limit on code can go up later, but not down, like the number of steps.

### What the compilers make

Tried on 2026-12-29 with a small reader in each language:

| | |
|---|---|
| **Rust** 1.100, `wasm32-unknown-unknown` | Fits, with and without `--release`: 163 and 91 KB with texts, lists and a `HashMap` |
| **C**, clang 18, `--target=wasm32 -nostdlib` | Fits, from `-O0` to `-O2` and with `-Os` |
| **AssemblyScript** 0.28 | Needs `--runtime minimal --exportStart start --use abort=`. By default it imports `abort` and has a start function, and both are refused |

## Make a stage or a look

**Start from [`plugins/start-here`](../plugins/start-here).** It is a stage that does a little of everything, with the types for an
editor, a page that leads from there to a stage of your own, and [one page for an AI helper](../plugins/start-here/for-an-ai-helper.md),
for somebody who writes no code.

These three came from that page and one sentence in Thai each: a big wheel at a temple fair, the sea at sunset with long-tail boats, and a
grill with a cat that waits for the pork.

![Three stages that an AI helper made from the page: a fair, the sea and a grill](images/ai-helper.png)

Qaraoke itself has all that you need, from the terminal:

| | |
|---|---|
| `qaraoke --try <folder>` | Opens the app with the package on. It has a library of its own, with the song that comes with Qaraoke, so your songs and settings stay as they are. `--sound-font <file>` works with it |
| `qaraoke --check <folder>` | Plays that song to the package without a window, says how far it is from each [limit](#limits-of-a-script), and ends with an error when something does not fit |
| `qaraoke --pack <folder>` | Writes the `.qaraoke` file beside the folder, with the `id` as its name. The same folder gives the same bytes on every system |

**While you try it,** each change shows within a second of saving. A changed script is tried first, with the evening so
far, the line that is on and two beats, and with a mistake in that it never takes the place of the one that runs. One that fails later in the
song is stopped as in every party. Either way, a band at the bottom of the window and the terminal say what is wrong, in which file and line, and how to put it right.
One that changes is a new script, so it hears each `start` and `end` of the evening again, and then the song that is on. So the points of two
teams are still there, and so is what it [keeps](#what-it-asks-for), its keys, its buttons on phones and its `wake`. What it did then is not done again. What it counted from beats, lines and keys
begins anew, unless it keeps that. When only pictures or the look change, the script goes on.

Nobody asks you about your own package, so it gets no microphone and no phones of guests until you allow that on its page in the settings. That yes stays while you change it.

**What an answer does wrong has no line of its own.** So the app names the shape, such as `shapes[3]` of a part, and the lines that have
its words and numbers, when there are three at most.

**The check** plays the whole song on a screen of 1920 x 1080, and its first beats on a higher one and on a wider one. The song ends with 100 points. It presses each of the `keys` and each button
of `phones` once, a second apart, sends one text when guests can write, with the longest name and the most characters, and tells each `wake`. Nobody sings or waits, and nothing of `do` happens, so look at the rest with `--try`. It looks for flashes at 30 pictures in a
second. The time of an answer is the one of your computer. Names that nobody knows are said with the nearest one, and do not fail: a
later version may have them.

**Files that stay out of the package:** those that start with a dot or end in `.md` or `.d.ts`, `Thumbs.db` and `desktop.ini`. They are for you
or for the system, in the folder only.

**On Windows,** PowerShell does not wait for a program with a window. Write `| Out-Host` behind the command. For the way it ended, in a script,
take `(Start-Process qaraoke.exe '--check my-stage' -Wait -PassThru).ExitCode`.

## Make a reader

`qaraoke-plugin` is a kit for Rust. It has the two calls, the list of parts, the section with the name, and a writer that makes a
`.kar` from music and words with times. It is under Apache-2.0, and your plugin can have any license. For another language, see
[Without Rust](#without-rust).

**Which kit goes with which Qaraoke:** until 0.5 is out, this page and the kit follow `main`. A plugin made with the kit of today is for
API 1, which 0.5 and every later version reads. From 0.5 on, the page names the kit of a version by its tag.

This makes a reader for `.lrc`, a text with a time in front of each line. The music comes from a `.mid` with the same name. You need
Git and [Rust](https://rustup.rs) 1.100 or later. Our tests run exactly these commands.

**1. Start in an empty folder.** The copy of Qaraoke has the program that tries your reader, and a song for it.

```sh
git clone https://github.com/fourbite/qaraoke
rustup target add wasm32-unknown-unknown
cargo new --lib lrc-reader
cd lrc-reader
cargo add qaraoke-plugin --git https://github.com/fourbite/qaraoke
```

**2. Say that it becomes a file of its own,** at the end of `Cargo.toml`:

<!-- append: Cargo.toml -->
```toml

[lib]
crate-type = ["cdylib"]
```

**3. Write the reader,** in `src/lib.rs` in the place of what is there:

<!-- write: src/lib.rs -->
```rust
use std::time::Duration;

use qaraoke_plugin::{Files, Language, LyricLine, NewKar, Reason, Song, read_text};

qaraoke_plugin::reader! {
    name: "My LRC reader",
    version: env!("CARGO_PKG_VERSION"),
    by: "Somebody",
    page: "https://example.com",
    opens: ["lrc"],
    with: ["mid"],
    read: read,
}

fn read(files: &Files) -> Result<Song, Reason> {
    let text = read_text(files.need("lrc")?);
    let lines: Vec<_> = text.lines().filter_map(read_line).collect();
    if lines.is_empty() {
        return Err("there are no words with times in the .lrc file".into());
    }
    let new = NewKar {
        // Without a title, Qaraoke shows the name of the file.
        title: "",
        artist: None,
        language: Language::of(&text),
        lyrics: &lines,
    };
    Ok(Song::Kar(new.bytes(files.need("mid")?)?))
}

/// Reads a line such as `[01:02.50]la la la`.
fn read_line(line: &str) -> Option<LyricLine> {
    let (time, text) = line.strip_prefix('[')?.split_once(']')?;
    let (minutes, seconds) = time.split_once(':')?;
    let seconds = minutes.parse::<f64>().ok()? * 60.0 + seconds.parse::<f64>().ok()?;
    let start = Duration::try_from_secs_f64(seconds).ok()?;
    // One time for the whole line. With more pieces, each has a time of its own.
    LyricLine::new([(start, text)])
}
```

**4. Make a song,** in `cat.lrc`:

<!-- write: cat.lrc -->
```text
[00:02.00]แมวส้มตัวหนึ่งเดินมา
[00:06.00]นั่งลงฟังเพลงของเรา
[00:10.00]One little orange cat
```

**5. Try it.** The first time takes a few minutes.

```sh
cp ../qaraoke/crates/qaraoke-plugin/lrc/song.mid cat.mid
cargo build --release --target wasm32-unknown-unknown
cargo run --release --manifest-path ../qaraoke/Cargo.toml -p qaraoke-plugin --example try -- target/wasm32-unknown-unknown/release/lrc_reader.wasm cat.lrc
```

It prints what Qaraoke reads, with the time of each line in seconds. The last three numbers are a bit different each time:

<!-- output -->
```text
Title:    cat
Artist:   -
    2.00  แมวส้มตัวหนึ่งเดินมา
    6.00  นั่งลงฟังเพลงของเรา
   10.00  One little orange cat
Steps:    322434 of 200000000
Memory:   1.2 of 64 MB
Time:     0.6 ms
```

For a song that it cannot read, it prints the reason that the app shows. `lrc_reader.wasm` is the plugin.

**Good to know**

- **Say why.** What you give back as an error is what the person sees who wants to sing. A `panic!` only says that the plugin
  stopped. The title, the text and the numbers come from a file that can be broken in every way.
- **Test it without the app:** in a test, call your function with `Files::new(&[("lrc", b"[00:01]la"), ("mid", music)])`.
- **Your code needs no `unsafe`.** With `#![deny(unsafe_code)]` the compiler makes sure. `forbid` does not work, because the kit has
  to mark the names of the two calls.
- **Build it with `--release`,** or it takes far more steps.
- **The writer has room for the largest songs:** about 20 million steps for 30,000 notes, which is a large song, and 150 million for
  250,000, the most that Qaraoke plays. A file with that many notes and most of a million other events besides does not fit.
- **[The example](../crates/qaraoke-plugin/lrc/src/lib.rs)** reads more of `.lrc`: a time for each word, a line that is sung several times,
  the title and the artist.

### Without Rust

A plugin needs the [section](#one-file), its memory and the two calls. For `cat.lrc` with the text `[00:01]la`, and a `cat.mid` of which
only the first four bytes are shown here, the app does this:

1. It calls `qaraoke_space(29)`. The plugin says where 29 bytes are free, such as 65536.
2. It writes the list of parts there. In hexadecimal numbers:

   | Length of the name | Name | Length of the content | Content |
   |---|---|---|---|
   | `03` | `6c 72 63` (`lrc`) | `09 00 00 00` | `5b 30 30 3a 30 31 5d 6c 61` (`[00:01]la`) |
   | `03` | `6d 69 64` (`mid`) | `04 00 00 00` | `4d 54 68 64` (`MThd`) |

3. It calls `qaraoke_read(65536, 29)`. The plugin reads the parts, and writes its answer anywhere in its memory. One that cannot read
   the file could write these 18 bytes to the place 65792:

   | Length of the name | Name | Length of the content | Content |
   |---|---|---|---|
   | `05` | `65 72 72 6f 72` (`error`) | `08 00 00 00` | `6e 6f 20 77 6f 72 64 73` (`no words`) |

4. The plugin gives back `0x0001010000000012`: the place, 65792 or `0x00010100`, in the upper half, and the length, 18 or `0x12`, in the
   lower half.

A song goes back in the same way, with `kar` as the name and the bytes of the file as the content. [KAR](formats.md#kar-kar) says what
Qaraoke reads in one.

## In the app

- **Settings, Plugins** adds one from a file, turns it on and off, and removes it. Before that it shows the name, the version,
  who makes it, what it does and may use, and that Qaraoke neither made nor checked it.
- **A script says where it draws:** the stage, the background, or on top. The question also says that it hears the title, the words, who sings,
  the score and the queue, what it can do, and which plugin loses the stage or the background to it. The row of that one says so later.
- **One that was stopped** says so in its row, with the reason, until the next song.
- **Cmd + Shift + X** turns all of them off at once, on every screen, and on again.
- **A reader that reaches a limit on 5 files in a row** is not asked by the scan any more, until somebody turns it off and on. So it
  does not hold up the library. A song that somebody sings is still tried.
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

- **The kit for packages** is there: [Make a stage or a look](#make-a-stage-or-a-look).
- **The kit for readers** is there: [Make a reader](#make-a-reader).
- **API 1 stays.** A version of Qaraoke that can do more gets API 2, and goes on with plugins of API 1.
