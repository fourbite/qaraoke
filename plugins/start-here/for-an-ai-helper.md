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
- `qaraoke --check my-stage` plays a song to it without a window and says what does not fit. Ask for what it prints, and put it right

## plugin.json

<!-- manifest -->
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

<!-- events -->
<!-- /events -->

Leave out every other `event.what`.

### What it gives back

Nothing, when the picture stays as it is, or an object with these words. A word with "yes" has to be there.

<!-- answer -->
<!-- /answer -->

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

The app moves shapes smoothly by itself. Never send a new answer only to move something. A `move` starts at `from` and takes `over`:

- **Something that turns for ever,** such as a wheel: a `group` with `move: { turn: 360, over: 20000, again: true }`. It turns around the
  middle of the box around all of its shapes, so make the group even on all sides: a circle as large as the whole wheel, in the
  middle, does that.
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
- There are no lines and no outlines. A line is a thin `rect`, turned with `move: { turn: 30, over: 50 }` when it is not level, or a path with
  four corners. A ring is a circle with a smaller one in the colour of what is behind on top of it
- No emoji in a `text`

## Never a flash

Flashing light can make people ill, so the app holds back a picture in which a large place gets bright more than twice in a second,
and `--check` fails then.

- Never change the colour or the `alpha` of something large with the beat
- Let something small go with the beat: lamps that take turns, one in three bright, or a shape that moves by 1 or 2
- Something large may move slowly, or change over some seconds

## What looks right in Qaraoke

- **The words win.** They take about the middle of the screen: with `y: 42` and `size: 0.8`, from 30 to 65 high and nearly the whole width.
  Keep that place calm and dark, with nothing that moves fast and no text. What is interesting is at the top, at the bottom and at the
  sides. The title of the song is at the top in the first 5 seconds
- **Always dark.** The ground is a deep colour, such as `#0e1430`, `#1c1030` or `#0f2018`. Bright colours are for small things. Where a stage is too bright
  behind the words, the app puts something black there, and that is ugly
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
5. The place of the words is dark and calm
6. Nothing is used that is not on this page
