# File formats

Song files are untrusted. Check every length and offset before use, cap sizes, and return an error
that names the file and the reason.

## Standard MIDI

Formats 0 and 1 with ticks per quarter note. Tempo changes anywhere in the song must be followed.
Files timed in frames per second (SMPTE) are refused with a clear message.

A file that stops in the middle of a track is cut off, and refused. Two small mistakes are fine, because
other players sing such files too:

- Fewer tracks than the header says, when the file ends right after a whole one.
- A last track that is shorter than it says, when the file ends with its end mark (`FF 2F 00`).

What follows the last track does not matter.

A track ends at an event that cannot be read. Only the time of day at which a track starts (`FF 54`) is passed over then,
because it changes nothing that is heard.

## KAR (`.kar`)

A MIDI file with lyrics in its text events.

| Text | Meaning |
|---|---|
| `@T...` | Title first, then artist |
| any other `@`, such as `@K`, `@L`, `@I`, `@V`, `@W` | Details: not lyrics |
| starts with `\` | A new page |
| starts with `/` | A new line |
| anything else | A syllable, sung from this tick |

- Lyrics are usually text events on a track called `Words`. Without one, use the text events or the
  lyric events, whichever has more timed text in one track. Lyric events win a tie. Timed means after
  the first tick, where the comments are.
- A syllable has one time for all its characters, and the file does not say how long it is held.
  [Architecture](architecture.md#lyrics-on-screen) has how the colour moves through it.
- The words come from one track only. When several could have them, the one with the most timed text
  counts, because a song for two singers can hold the same words twice.
- Some files use lyric events with a carriage return or line feed as the line break. It can also be in
  the middle of a text.
- Thai files are usually Windows-874. Join the bytes of the whole song before guessing the encoding.
  The titles only count when the words are plain ASCII, because some are cut in the middle of a letter.
- The track with the words must have its end mark. Without it, a text with a wrong length has taken the
  rest of the track along, and the song is refused.
- A file whose title is missing uses the file name.

### Writing one

`NewKar` puts words on the music of a `.mid` or `.kar` file and saves a new file. It never writes over one
that is there, and what it makes is read back first, so every file it saves opens in Qaraoke. A [plugin](plugins.md#make-a-reader)
gets the bytes from it instead, and the app reads those back.

- The words go into a new last track called `Words`: `@KMIDI KARAOKE FILE`, `@V0100`, the language when it is
  known (`@LTHAI` or `@LENGL`), `@T` with the title, `@T` with the artist, and then the syllables. All of it
  is UTF-8. There is no usual code for Thai, so `THAI` is our choice.
- Characters that follow each other in a line and have the same time are one syllable. So an NCN song has a
  text for each character. The first line starts with `\` and every other one with `/`.
- A syllable in the middle of a line can start with `/`, `\` or `@`. A tab goes in front of it, so that it is
  not taken for a mark. We leave out control characters when we read. Some players, such as dmidiplayer, break
  the line at every `/` and `\`, wherever it is.
- A space can have a later time than the word before it. That is when a held word ends, because the colour reaches the space
  unseen. Reading the song to correct it takes the end from there.
- A time becomes the nearest tick. One that was read from a file gives exactly the same time again.
- The other tracks keep their events and their ticks. One that has its end mark and no old words is copied as it is. What a player could take for the old words is left out:
  every lyric event, every text after the first tick, those that start with `@`, and all texts of a track
  called `Words`. That track goes too when nothing else is in it. A comment on the first tick stays.
- The file always has format 1, because the words are a second track. Parts of the file that are not tracks are
  left out.
- Words that are all on the first tick are refused, because other players take them for comments. So is a
  silence that is too long for one event: 2^28 ticks, which is days at a usual tempo.

dmidiplayer, a free player, shows the words of such a file in time:

![Thai and English words at two moments in dmidiplayer](images/kar-other-player.png)

## NCN (`.mid` + `.lyr` + `.cur`)

One song is three files with the same name, in the same folder or in parallel folders:

```text
Song/1/1001.mid
Lyrics/1/1001.lyr
Cursor/1/1001.cur
```

Folder and file names may differ in case, unless a name is not valid Unicode. The file name without its
extension is the song code. A part beside the `.mid` goes first, then the folder that is parallel to the
nearest `Song`.

**`.lyr`** is text, usually Windows-874: line 1 title, line 2 artist, line 3 musical key, line 4
blank, then the lyrics. A song without a title uses its code.

**`.cur`** is a list of 16-bit little-endian numbers that ends with a single `0xFF` byte. DontreeCrab
writes the end mark as `0xFFFF`, so that is read too.

- Each lyric line uses one number for the line itself and then one for each code point in it. A
  Thai vowel or tone mark above or below a letter has its own number. An empty line has one too.
- The number of the line itself is read past. It is not the time of a letter.
- `tick = value * ticks_per_quarter / 24`. Multiply before dividing: with an integer division first,
  resolutions that 24 does not divide drift.
- Too few numbers: reuse the last one. When more than a quarter of the needed numbers are missing, the times
  are cut off, and the song is refused.
- Too many numbers: leave the rest. When more than a quarter of the numbers are left over, the song is read
  only if its last letter lies in the last fifth of the music, or up to a tenth of the music behind the last
  note. Otherwise the end of the lyrics is missing, and the song is refused.
- More than half of the letters later than a tenth of the music behind the last note: the words would never come, and
  the song is refused. A letter is what a singer sees as one, with its vowel and tone marks, and a space inside a line
  counts too. This is looked at before the rule for too many numbers. A song with fewer letters behind the music is
  read, and they keep their times. Many of the refused songs have numbers near the largest one, 65535, from early in the
  song on, and every letter after such a number gets at least its time.
- The end mark ends the numbers when it is there. Nothing depends on it, because many whole songs have none.
- A number lower than the one before it: use the one before.
- Fill a consonant and its marks together, at the time of the last of them.

These rules come from reading two public converters,
[ncn-to-kar](https://github.com/zw/ncn-to-kar) and
[DontreeCrab](https://github.com/PCXzaKittiphoom/DontreeCrab), which agree on the layout. They are
not from an official specification, so check them against real files and correct this page. The rules for
too few and too many numbers come from a large private collection of real songs. Before them, a missing end mark or
the counts alone refused 9.8% of its songs, and two thirds of those were whole: 78% of the songs refused for their
times had no end mark, and neither had 28% of the songs that were read well. Many whole songs have 1.3 to 3 times as
many numbers as letters, most often with the rest behind the end of the music.

`cargo run -p qaraoke-song --example read -- song.mid` prints what is read from a song, for that check.

A song that is refused is in the list of skipped files with its reason, here one with its words after the music:

![A skipped NCN song in Thai and in English, whose words come after the music](images/skipped-late-words.png)

## Words that somebody types

`SplitLyrics` cuts a text into the pieces that get a time each. A space, or a sign such as `!`, goes with the
word before it. Two things differ by language:

- **Thai** falls into syllables, cut from the text as it is written: `ข|นม`, `แส|ดง`, `ส|วรรค์`. A consonant that
  ends one syllable and starts the next stays with the first: `สุข|ภาพ`, `ผล|ไม้`. `ๆ` is a piece of its own.
- **Everything else** falls into words.

`-` and `/` between two letters split there and are not shown, as in `ka-ra-o-ke`. They stay as text next to a
space, at the edge of a line, and between two digits, as in `24/7`. Of two in a row, one is shown: `uh--huh` gives
`uh-|huh`.

No piece after the first one starts with `/`, `\` or `@`, because a `.kar` file uses them. They go with the piece
before. A `.kar` file does not say where a piece ends, so two pieces with the same time are one when it is read
again.

When a song is opened to correct it, each of its syllables is a piece. Spaces and those signs at the start of one go with the
piece before, and two syllables in the same millisecond are one piece.

`TappedLyrics` keeps the same text with `U+001E` and the times behind it: a line for each line, with a comma between two
pieces. A time is `1500`, or `1500-2200` with an end, in milliseconds, and nothing for a piece without one.

`KeptWork` has such a text for each music that was under a path: the length of the music in milliseconds, `U+001D` and the
text, with `U+001C` between two of them. What was changed last is at the end. A text without a length is from before that.

Before the words have times, `to_saved` keeps the pieces as a text: `U+001F` is between two pieces, and a line feed
between two lines. Reading it splits nothing again.

## The file for other computers

`Qaraoke 7f3a91c2.sync` is what one computer knows, for [the others that share its folder](sync.md). It is JSON, packed with
gzip, with some lines for people first. `format` is 1, and goes up when an older app would read the file wrongly.

| Part | What it has |
|---|---|
| `writes` | Every write that the computer has seen, as number, computer and mark. All others give the place in this list |
| `songs` | The SHA-256 of the files of each song, as in a backup. The rest gives the place in this list |
| `favourites` | A song, and the writes that made it one |
| `settings` | A song, the write that set it, and the settings. The number of the write is 0 for settings from before |
| `names` | A random id, the name, and when it was used last |
| `gone_names` | The ids of names that were deleted |
| `history` | A song, the time, the writes or `old` for an entry from before, how many seconds were heard, and who sang with which score. `edits` is there when the song was edited since: each later song, with a number that is higher for a later one |
| `cleared` | A short number for each old entry that was cleared, from the SHA-256 of the song and the time |

A song in `history` is what was in its files when the entry was first shared, also after they were edited. What they became is
in `edits`, as a hint for where to show the entry. One entry of a song is enough to have it.

A file is used only when all of it is right: each place is in its list, each time is between 1970 and 9999, a score is between 1
and 100, a favourite has a write, and no number is higher than there are writes. What is missing in a file counts as taken away,
so half of one would do harm.

## Limits

| What | At most |
|---|---|
| `.kar`, `.mid` | 4 MB and 250,000 notes and settings |
| Lyrics, in `.lyr` or in a `.kar` | 256 KB |
| `.cur` | 512 KB |
| The files that a [plugin](plugins.md#a-reader) gets for one song | 4 MB each, 5 MB together |
| The file for other computers, unpacked | 20 MB, 300,000 entries in the history with the cleared ones, and as many in each other list and in all `edits` together |
| All such files in a folder | 50 files and 60 MB together, unpacked. More are left alone, and the ones that were good before are read first. Packed files of more than 1.2 MB get their room in any order |
| What comes in from other computers | Five sixths of the limits for one file, so that there is room for what happens here. One file may take three quarters of what is left of that. One that is more is left alone, and the others come in. New `edits` come in only while the file is at most half full with them, and the rest of a file comes in without them |
| One line | 120 characters. A longer one is split at a space, or between two characters without one |

The file for other computers has 86 to 109 bytes for an entry of the history, more with names and scores. So its 20 MB are full
before its 300,000 entries:

| Songs a day | Full after | Files of others stop coming in after |
|---|---|---|
| 10, at home | 50 years | 42 years |
| 100, in a bar | 5 to 6 years | 4 to 5 years |

A computer that is new in the folder takes at most 12.5 MB from one file, which a bar has after 3 to 4 years. Clearing the history
makes room again. An entry from before the folder leaves a number, which takes about a fifth of the bytes and still counts as an
entry. We measured this with made-up data: 3,000 songs in the bar, 50 new names a year, and up to two names for each song.

## Not supported

Encrypted or proprietary containers, such as EMK.
