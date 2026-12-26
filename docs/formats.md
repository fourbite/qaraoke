# File formats

Song files are untrusted. Check every length and offset before use, cap sizes, and return an error
that names the file and the reason.

## Standard MIDI

Formats 0 and 1 with ticks per quarter note. Tempo changes anywhere in the song must be followed.
Files timed in frames per second (SMPTE) are refused with a clear message.

## KAR (`.kar`)

A MIDI file with lyrics in its text events.

| Text | Meaning |
|---|---|
| `@T...` | Title first, then artist |
| `@K`, `@L`, `@I`, `@V`, `@W` | Details: not lyrics |
| starts with `\` | A new page |
| starts with `/` | A new line |
| anything else | A syllable, sung from this tick |

- Lyrics are usually text events on a track called `Words`. Without one, use the lyric events, then
  the track with the most timed text.
- Some files use lyric events with a carriage return or line feed as the line break.
- Thai files are usually Windows-874. Join the bytes of the whole song before guessing the encoding.
- A file whose title is missing uses the file name.

## NCN (`.mid` + `.lyr` + `.cur`)

One song is three files with the same name, in the same folder or in parallel folders:

```text
Song/1/1001.mid
Lyrics/1/1001.lyr
Cursor/1/1001.cur
```

Folder and file names may differ in case. The file name without its extension is the song code.

**`.lyr`** is text, usually Windows-874: line 1 title, line 2 artist, line 3 musical key, line 4
blank, then the lyrics.

**`.cur`** is a list of 16-bit little-endian numbers that ends with a single `0xFF` byte.

- Each lyric line uses one number for the line itself and then one for each code point in it. A
  Thai vowel or tone mark above or below a letter has its own number.
- `tick = value * ticks_per_quarter / 24`. Multiply before dividing: with an integer division first,
  resolutions that 24 does not divide drift.
- Too few numbers: reuse the last one. A number lower than the one before it: use the one before.
- Fill a consonant and its marks together, at the time of the last of them.

These rules come from reading two public converters,
[ncn-to-kar](https://github.com/zw/ncn-to-kar) and
[DontreeCrab](https://github.com/PCXzaKittiphoom/DontreeCrab), which agree on the layout. They are
not from an official specification, so check them against real files and correct this page.

## Not supported

Encrypted or proprietary containers, such as EMK.
