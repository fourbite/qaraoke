# Make a stage for Qaraoke

This page is for an AI helper. Give it all of this page together with your wish, such as "อยากได้เวทีที่มีชิงช้าสวรรค์หมุนช้า ๆ".

Qaraoke is an app for a karaoke party at home. It shows the words of a song on a television. You write a **package**: a folder
in which a script draws a stage around the words. The app draws the words itself, on top of everything. Everything that you
need to know is on this page. Do not guess a word that is not here: nothing else exists.

## What to give back

Two files, each whole and in a code block of its own with its name above it, and nothing that has to be filled in:

1. `plugin.json`
2. `script.js`

Ask nothing back when you can choose something good yourself. Write every text that people see in the language of the wish.
Draw all with shapes. Use an `image` only when the person gave you a picture file.

Then say how to look at it, with the folder in the place of `my-stage`:

- `qaraoke --try my-stage` opens the app with it. Each change shows when the file is saved
- `qaraoke --check my-stage` plays a song to it without a window and says what does not fit. Ask for what it prints, and put it right, the
  notes too

## plugin.json

<!-- manifest -->
| Field | Needed | |
|---|---|---|
| `api` | yes | Always 1. |
| `id` | yes | Its name for computers: 3 to 40 small letters, digits and hyphens. |
| `name` | yes | What it is called. One text, or one for each language: {"th": "…", "en": "…"}. Up to 40 characters. |
| `about` | yes | What it does, in the same way. Up to 200 characters. |
| `version` | yes | Which one it is, such as "1". Up to 20 characters. |
| `by` | yes | Who makes it. Up to 40 characters. |
| `license` | yes | What others may do with it, such as "CC0-1.0". Up to 40 characters. |
| `page` |  | Where to read more. Up to 200 characters. |
| `look` |  | The name of the file with the look, such as "look.json". |
| `script` |  | The name of the file with the script, such as "script.js". One of the two has to be there. |
| `place` |  | Where the script draws: "stage", "background" or "top". Without it, "top". |
| `settings` |  | Up to 8 questions for the person who uses it. |
| `uses` |  | What it needs a yes for. So far there are {"microphone": true} and {"phones": true}. |
<!-- /manifest -->

```json
{
    "api": 1,
    "id": "river-night",
    "name": {"th": "คืนริมน้ำ", "en": "A night at the river"},
    "about": {"th": "พระจันทร์เหนือแม่น้ำ", "en": "The moon over a river"},
    "version": "1",
    "by": "Somebody",
    "license": "CC0-1.0",
    "script": "script.js",
    "place": "stage"
}
```

`name` and `about` are one text, such as `"name": "คืนริมน้ำ"`, or both languages. With `th` alone they are not taken. In `by` write the
name of the person, or `"Somebody"` when you do not know it.

Take `"place": "stage"` for a whole stage. Only that one can move the words. `background` is below a stage of somebody else, and
`top` is for something small over it, such as a sign.

A question in `settings` has an `id`, a `name`, a `kind` and a `start`, which is the answer until somebody gives another one. The
kinds are `text` (up to 40 characters), `number` (whole, with `from`, `to` and `step`), `choice` (with `choices`, each with an `id`
and a `name`) and `switch` (`true` or `false`). Most stages need none.

## script.js

One file of plain JavaScript with one function, `hear(event)`. The app calls it when something happens, and draws what it
gives back.

- **The screen** is 100 high and `event.width` wide: about 178 on a television, and from 160 to 233 on others. `0, 0` is the corner at the top
  left, x goes to the right and y goes down. Work out every place from `width`, so that nothing is missing at the right.
- **Time** is in milliseconds of the song.
- **There is no** `Date`, `setTimeout`, `setInterval`, `requestAnimationFrame`, `console`, `fetch`, `import`, `document`, `window`
  or `canvas`, and nothing like it. `hear` is not `async`. `Math.random` gives the same numbers each time.
- **Variables outside of `hear` stay** from one event to the next, and from one song to the next. Each song begins with an empty
  picture.

### What it hears

Each event has `at`, when it happens in milliseconds of the song, and `now`, the same on the clock of the app, which goes on during a
pause and between two songs.

<!-- events -->
| `event.what` | | |
|---|---|---|
| `start` | | **A song begins, or its screen got another shape. Draw everything each time.** |
| | `width` | How wide the screen is. It is always 100 high, and 177.8 wide on a television. |
| | `title` | The title of the song. |
| | `artist` | Who the song is by, or an empty text. |
| | `length` | How long the song is, in milliseconds. |
| | `key` | So many semitones higher, or lower when it is below 0. |
| | `speed` | In percent. 100 is the usual one. |
| | `guide` | Whether the guide melody is on. |
| | `number` | How many songs there were before it since the app was started. |
| | `singer` | Who sings, or an empty text. |
| | `settings` | The answers to the questions in plugin.json, by their id. |
| | `remembered` | What an answer gave in remember last, also days ago, or null. |
| `line` | | **Another line of the lyrics is on.** |
| | `line` | Its number. The first is 0. |
| | `text` | Its words. |
| | `times` | Its pieces, each with when it is sung: [[12000, "la "], [12400, "la"]]. |
| `beat` | | **A beat of the music.** |
| | `beat` | Its place in the bar. The first is 0, and the next ones are 1, 2 and so on. |
| | `bar` | The number of the bar. The first is 0. |
| | `every` | How long it is until the next beat, in milliseconds. |
| `tune` | | **The song is played in another way now.** |
| | `key` | So many semitones higher, or lower when it is below 0. |
| | `speed` | In percent. 100 is the usual one. |
| | `guide` | Whether the guide melody is on. |
| `pause` | | **The song stands still.** |
| `play` | | **It goes on.** |
| `end` | | **A song has ended. Only for remembering it: the next song begins with an empty picture.** |
| | `points` | The score, from 0 to 100, or null when there is none. |
| | `number` | The song that it is for, with the number that its start had. |
| `queue` | | **Other songs wait, or in another order. It also comes when the script begins.** |
| | `songs` | The first 50, the next one first. Each has an id, a title, an artist, a singer, and own, which is true when this script has put it there. |
| | `count` | How many there are. |
| `found` | | **The answer to a search.** |
| | `search` | What it was for. |
| | `songs` | Up to 20. Each has a song, which is its number for add, a title and an artist. |
| `key` | | **Somebody pressed a key that the script asked for with keys.** |
| | `key` | Its name, such as F1. |
| `phone` | | **A guest pressed a button or wrote something. Only with phones in uses, and after a yes to it. Cut the name and the text before you keep them: together they can be too long for a text in a picture.** |
| | `button` | The name of the button, or an empty text. |
| | `text` | What the guest wrote, up to 80 characters, or an empty text. |
| | `name` | The name that the guest gave, up to 40 characters. |
| `wake` | | **The time has come that the script asked for with wake.** |
| `voice` | | **What the microphone hears, ten times in a second. Only with microphone in uses, and after a yes to it.** |
| | `loud` | How loud it is, from 0 to 1. |
| | `high` | The note that somebody sings, as in MIDI, or null. 60 is the C in the middle. |
| `refused` | | **Something that the script wanted to do was not done.** |
| | `do` | Its name, such as add. |
| | `why` | person: somebody has just done the same. many: it was too much for a minute. full: three songs of the script wait already. gone: it is not there. now: it is no time for that. |
<!-- /events -->

Most stages need only `start`, `line` and `beat`. Leave out every other `event.what`, also one that is not on this page.

### What it gives back

Nothing, when the picture stays as it is, or an object with these words. A word with "yes" has to be there.

<!-- answer -->
**Picture.** What hear gives back. What it leaves out stays as it was.

| Word | Needed | Is | |
|---|---|---|---|
| `parts` |  | `Part[]` | All parts, in the order in which they are drawn, the lowest first. One that is not in the list goes away. |
| `lyrics` |  | `Lyrics` | Where the lyrics are. Only with place stage, and only in the answer to start and to line. |
| `do` |  | `Act[]` | Up to 8 things to do at the party. |
| `wake` |  | `number` | To hear wake so many milliseconds later, from 100 to a day. Another one takes its place. |
| `keys` |  | `("F1" or "F2" or "F3" or "F4" or "F5" or "F6" or "F7" or "F8")[]` | To hear these keys, and no others from now on. |
| `phones` |  | `Phones` | What guests have on their phones from now on. An empty object takes it away. Only with phones in uses, and after a yes to it. |
| `remember` |  | `any` | To get this back as remembered in every start from now on. Up to 64 KB, and null forgets it. |

**Phones.** What guests have on their phones.

| Word | Needed | Is | |
|---|---|---|---|
| `buttons` |  | `string[]` | Up to 6 different names of up to 12 characters. The event phone says which one somebody pressed. |
| `write` |  | `boolean` | Whether guests can write a text. The event phone has it. |

**Lyrics.** Where the app draws the words of the song, and in which colors.

| Word | Needed | Is | |
|---|---|---|---|
| `y` |  | `number` | The middle of the line that is sung. From 30 to 85, and 50 without it. |
| `size` |  | `number` | For one unit of the usual size. From 0.5 to 1, and 1 without it. |
| `sung` |  | `Color` | The part that is sung already. |
| `rest` |  | `Color` | The part that comes. |

**Part.** Shapes that are drawn again together.

| Word | Needed | Is | |
|---|---|---|---|
| `name` | yes | `string` | Another one for each part. |
| `shapes` |  | `Shape[]` | The lowest first. Without it, the part keeps the shapes that it has, which costs nothing. |

**Shape `rect`.** A rectangle.

| Word | Needed | Is | |
|---|---|---|---|
| `rect` | yes | `[x: number, y: number, width: number, height: number]` | The corner at the top left, and its size. |
| `round` |  | `number` | The radius of its corners, up to half of the shorter side. From 0 to 10000, and 0 without it. |

**Shape `circle`.** A circle.

| Word | Needed | Is | |
|---|---|---|---|
| `circle` | yes | `[x: number, y: number, radius: number]` | Its middle and its radius. |

**Shape `path`.** A filled shape with corners.

| Word | Needed | Is | |
|---|---|---|---|
| `path` | yes | `[x: number, y: number][]` | 3 to 100 points. Its sides may touch, but not cross. |

**Shape `text`.** One line of text. It never turns.

| Word | Needed | Is | |
|---|---|---|---|
| `text` | yes | `string` | Up to 100 letters, without picture letters such as the face of a cat. |
| `at` | yes | `[x: number, y: number]` | Its middle. |
| `size` |  | `number` | Its height. From 1 to 20, and 6 without it. |

**Shape `image`.** A picture of the package. It never turns.

| Word | Needed | Is | |
|---|---|---|---|
| `image` | yes | `string` | The name of the file: a JPEG, PNG or WebP. |
| `at` | yes | `[x: number, y: number, width: number, height: number]` | The corner at the top left, and its size. |

**Shape `group`.** Shapes that move together.

| Word | Needed | Is | |
|---|---|---|---|
| `group` | yes | `Shape[]` | The lowest first. Groups are up to four deep. |

**Every shape.** What every shape can have as well.

| Word | Needed | Is | |
|---|---|---|---|
| `color` |  | `Color` | White without it. An image and a group have none. |
| `alpha` |  | `number` | How much of it covers what is below it. From 0 to 1, and 1 without it. |
| `move` |  | `Move` | How it moves by itself. |

**Move.** Where a shape goes, and for how long. The app moves it, without another answer.

| Word | Needed | Is | |
|---|---|---|---|
| `by` |  | `[x: number, y: number]` | So far to the right and down. |
| `turn` |  | `number` | So many degrees with the clock, around its middle. From -10000 to 10000, and 0 without it. |
| `grow` |  | `number` | So many times as large, from its middle. From 0 to 20, and 1 without it. |
| `alpha` |  | `number` | Its alpha goes to this part of what it is. From 0 to 1, and 1 without it. |
| `from` |  | `number` | When it begins, in milliseconds of the song, such as event.at. From -100000000 to 100000000, and 0 without it. |
| `over` |  | `number` | How long one way takes, in milliseconds. From 50 to 10000000, and 1000 without it. |
| `again` |  | `boolean or "back"` | true goes on again and again from the start, and "back" goes there and back. |

<!-- /answer -->

### What it can do besides drawing

Only when the wish needs it, such as a score of two teams, a key that changes something, or a sign that says the next song. A stage needs
none of it. `do` is a list of these, each an object with one of the names, such as `{ do: [{ say: "ทีมส้มนำ" }] }`:

<!-- acts -->
| In `do` | Is | |
|---|---|---|
| `search` | `string` | Looks for songs with this text. The event found has them. |
| `add` | `number` | Puts a song at the end of the queue, by its song in found. Up to three of a script wait. |
| `move` | `number` | Moves a song of its own that waits, by its id in queue. |
| `to` | `number` | Only with move, which needs it: the new place. 0 is the next one. |
| `remove` | `number` | Takes a song of its own out of the queue, by its id. |
| `pause` | `boolean` | Holds the song, or goes on with false. |
| `next` | `boolean` | Leaves the song for the next one. Only true. |
| `key` | `number` | In which key the song is, in semitones from its own. |
| `speed` | `number` | How fast it is, in percent. |
| `place` | `number` | Goes to this place in the song, in milliseconds. |
| `guide` | `boolean` | Turns the guide melody on or off. |
| `say` | `string` | Says one line of up to 60 letters at the top of the stage, for six seconds. |
| `sound` | `string` | Plays a .wav file of the package. |
<!-- /acts -->

- **A person wins.** For 5 seconds after somebody did the same, and after 20 things in a minute, nothing is done. Then `refused` says why
- **Keys:** `keys: ["F1", "F2"]` asks for two of `F1` to `F8`, and then `key` comes with each press. Ask again in every answer to `start`
- **The phones of guests:** `phones: { buttons: ["ปรบมือ"], write: true }`, with `"uses": { "phones": true }` in `plugin.json`, and then `phone` comes with what
  they send. Cut it when you keep it: ``wall = [...wall, `${event.name}: ${event.button || event.text}`.slice(0, 60)].slice(-3)``
- **A clock:** there is no timer. `wake: 5000` asks for one `wake` five seconds later, and its answer can ask for the next one
- **For another day:** what is in `remember` comes back as `event.remembered`, `null` the first time. Variables are gone when the app ends
- An answer with only these words changes nothing of the picture

### How a picture changes

An answer names **all** parts that should be there, in their order, the lowest first. A part without `shapes` keeps what it has. A
part that is not named goes away. So draw everything with `start`, and with `beat` only the one small part that changes:

```js
let width = 178;

function hear(event) {
    if (event.what === "start") {
        width = event.width;
        return {
            lyrics: { y: 42, size: 0.8, sung: "#ffb224", rest: "#f5f3ff" },
            parts: [{ name: "sky", shapes: sky() }, { name: "lamps", shapes: lamps(0) }],
        };
    }
    if (event.what === "beat") {
        return { parts: [{ name: "sky" }, { name: "lamps", shapes: lamps(event.beat) }] };
    }
}

function sky() {
    return [
        { rect: [0, 0, width, 100], color: "#0e1430" },
        { circle: [width - 24, 18, 7], color: "#e8dcb0" },
    ];
}

function lamps(beat) {
    return Array.from({ length: 12 }, (_, number) => ({
        circle: [width * (number + 0.5) / 12, 6, 1],
        color: (number + beat) % 3 === 0 ? "#ffd27a" : "#7a5a35",
    }));
}
```

### How things move

The app moves shapes smoothly by itself. Never send a new answer only to move something. A `move` starts at `from` and takes `over`.
Without `again` the shape stays where it went. With `again`, a `from` in the past, such as `-3000`, means that it is on its way already, so things
that do the same are not all at the same point.

- **Something that turns for ever,** such as a wheel: a `group` with `move: { turn: 360, over: 20000, again: true }`. It turns around the
  middle of the box around all of its shapes, as they are without their own moves. So make the group even on all sides: a circle as
  large as the whole wheel, in the middle, does that.
- **Something that turns around its end,** such as a tail or the hand of a clock: the same, in a `group` with a circle around that
  end, as large as the thing is long. With `alpha: 0` nobody sees the circle, and it still counts for the middle.
- **Something that swings or floats:** `move: { by: [0, 2], over: 2000, again: "back" }`
- **Something that passes by without an end:** shapes that are a fixed space apart, with one more than fit on the screen, in a `group` with
  `move: { by: [-space, 0], over: 8000, again: true }`
- **Something that starts now,** with a beat or a line: `from: event.at`. For a beat, `over: event.every`
- **A text and an image never turn.** In a group that turns they go round and stay upright, which is right for the cabins of a big wheel.
  For other shapes that should stay upright, put each into a group that turns back:
  `{ group: [cabin], move: { turn: -360, over: 20000, again: true } }` inside of the wheel.

## Limits

The app takes nothing of an answer that goes over one of these, and shows the last picture.

- 500 shapes in a picture, in up to 16 parts, with another name for each part. A `group` counts as one too. Under 200 is plenty
- 5,000 points and 2,000 letters in a picture, 100 points in one path, and 100 letters in one text
- Groups up to 4 deep
- 50 ms for an answer, 500 ms for the one to `start`, 256 KB for an answer, and 32 MB of memory
- All shapes together cover the screen up to 10 times. What comes after that is not drawn. So do not put many large shapes on each other
- **The sides of a path must not cross.** Name its corners in order, once around
- A colour is always `#` and six digits, such as `#1a2b3c`. No `rgba`, no names, no three digits. For see-through there is `alpha`
- There are no lines and no outlines. A line is a thin `rect`, turned with `move: { turn: 30, from: -50, over: 50 }` when it is not level, or a path with
  four corners. A ring is a circle with a smaller one in the colour of what is behind on top of it
- No emoji in a `text`

## Never a flash

Flashing light can make people ill, so the app holds back a picture in which a large place gets bright more than twice in a second,
and `--check` fails then.

- Never change the colour or the `alpha` of something large with the beat
- Let something small go with the beat: lamps that take turns, one in three bright, or a shape that moves by 1 or 2
- Something large may move slowly, or change over some seconds

## What looks right in Qaraoke

- **The words win.** With `y: 42` and `size: 0.8` they take from 30 to 73 high and nearly the whole width. With others, that is from
  `y - 15 * size` to `y + 39 * size`. **In this place, use nothing brighter than `#2c3050`,** also not the edge of something large or the top of
  something that stands below. What counts is the colour that is left after all shapes lie on each other, and green counts more than
  red, and red more than blue, as for the eye. Otherwise the app lays a black box over your stage, behind the words. Keep the place calm, with no
  text and nothing that moves fast. What is bright and interesting is above it, below it, or within the outer tenth at the left and
  the right. The title of the song is at the top in the middle in the first 5 seconds, down to 21 high, and something bright
  behind it is darkened as well. A sign for that place can come down after that, with `from: 5500`
- **Always dark.** The ground is a deep colour, such as `#0e1430`, `#1c1030` or `#0f2018`. Bright colours are for small things
- **Flat shapes with sharp edges.** No glow, no gradients, no glass, no shadows that fade. Two or three shades of one colour
  make depth: what is far is nearer to the colour of the sky
- **Things from a Thai home, a street or a fair:** a truck with speakers, strings of lamps, a temple at night, floats on a river, a plastic stool, a cat.
  No hearts, stars and notes that only fill the place, and no microphone
- **Few colours:** one for the ground with its shades, one warm one for the light, such as `#ffd27a`, and one or two more
- **What moves has a reason:** the music, the wind, the water, a motor. Two or three things that move are enough. Slow is better: a big wheel takes
  20 seconds or more for one turn
- **Each thing stands on something:** a wheel has legs, lamps hang on a string, and the ground goes to the lower edge
- **The same on every width:** things at the left from 0, things at the right from `width`, and things in the middle from `width / 2`

## When the wish is about the look of the app

A package can also change the colours, the typeface, the picture behind the words, the sounds and some sentences of the whole app. That
is a third file, `look.json`, named by `"look": "look.json"`. Make one only when somebody asks for it. All of these can be left out:

<!-- look -->
| Field | Needed | |
|---|---|---|
| `colors` |  | A color for each of background, surface, text, muted, accent and danger, and a list of four for fireworks. |
| `typeface` |  | The name of a .ttf or .otf file with Latin letters. Thai needs the table GPOS in it. |
| `background` |  | The name of a JPEG, PNG or WebP file. |
| `sounds` |  | The names of .wav files of up to 10 seconds for start, end and countdown. |
| `words` |  | Another sentence of up to 60 characters for next_song, idle, summary and new_year. |
<!-- /look -->

```json
{
    "colors": {
        "background": "#0e1430", "surface": "#1a2244", "text": "#f5f3ff", "muted": "#a9b0d0", "accent": "#ffd27a",
        "danger": "#ff8e80", "fireworks": ["#ffd27a", "#ff8e80", "#5cc8ff", "#b58cff"]
    }
}
```

`background` and `surface` are dark. `text`, `muted`, `accent` and `danger` are bright enough to be read on both (4.5 to 1), and
`text` is clearly brighter than `accent`.

## Before you answer, go through this

1. Every answer names all parts, also those that stay
2. All numbers are numbers: nothing is `NaN` when `beat` comes before a `line`
3. No path crosses itself, and no colour has a name
4. Nothing large changes with the beat
5. Work out the place of the words, and go through your shapes: none that reaches into it is brighter than `#2c3050`, at any time of its `move`
6. Nothing is used that is not on this page
