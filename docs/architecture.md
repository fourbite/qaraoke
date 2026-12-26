# Architecture

One desktop app, one process, one Cargo workspace. Start small: split a crate only when a second
user of it appears.

## Crates

| Crate | Holds | Depends on |
|---|---|---|
| `qaraoke-song` | The song model, readers for `.kar` and NCN, text decoding, lyric lines | nothing of ours |
| `qaraoke-engine` | The player: clock, key, speed, seek, guide melody, synthesizer, audio output | `qaraoke-song` |
| `qaraoke-library` | Folder scan, search, queue, per-song settings, storage | `qaraoke-song` |
| `qaraoke` | The GPUI app: screens, keys, messages, countdown | all of the above |

The first three have no GPUI in them, so their tests run fast and on any system.

## Threads

```mermaid
flowchart LR
  UI[Interface thread] -- commands --> ENG[Audio callback]
  ENG -- position and state --> UI
  UI -- requests --> BG[Background work]
  BG -- songs, results --> UI
  BG -- prepared song --> ENG
```

- **Audio callback:** owned by the system. It takes commands from a bounded lock-free queue, renders
  the synthesizer and publishes its position. It never allocates, locks, logs or reads files. A song
  or SoundFont is prepared elsewhere and handed over whole. The old one is handed back to be freed
  outside the callback.
- **Interface thread:** draws and takes input. It never waits for a file, a device or the callback.
- **Background work:** scanning, reading songs, loading a SoundFont, saving.

## Player

The synthesizer (RustySynth) turns notes into sound. The player around it is ours, because the
sequencer that comes with RustySynth has no key change, no seek and no lyrics.

- The song becomes one list of events in time order, with a tempo map from ticks to seconds.
- **Speed** scales the time between events, so the key does not move.
- **Key** adds semitones to each note, but not on the drum channel (10). A note that would leave the
  range 0 to 127 moves by octaves until it fits. Each note that is on remembers the key it started
  with, so its note-off always matches after a change.
- **Seek** stops all sound, then replays programs, controllers and pitch bends up to the new place
  without playing the notes in between.
- **Guide melody** is a channel that can be silenced. The guess compares each channel's notes with
  the lyric times: one note at a time and starting where syllables start scores high. The user's
  choice always wins.

## Clock

`lyric time = time of the last sample sent - output delay + the user's setting`

The callback publishes how many frames it has rendered along with the time of that report. The
interface estimates between two reports and never moves backwards. The output delay comes from the
audio system when it reports one.

## Lyrics on screen

A line is shaped once for a window size, as a whole, so that Thai marks are placed by the font. It is
then drawn from that one shape, with the sung colour on the characters that are sung and the base
colour on the rest. Never shape or draw a line letter by letter.

The colour changes between whole characters (grapheme clusters), and not at a place on the screen. A
mark can reach over the next letter, as in รัก, and an edge there would cut it in two.

![Words with marks above and below, half sung](images/thai-marks.png)

What the stage shows depends only on the lyrics, the position and the window size, so seeking needs
nothing special. `cargo run --release -p qaraoke --example stage` shows it with a made-up song and
prints the frame times.

## Storage

One SQLite database in the user's application data folder holds the song index, settings, per-song
settings and the queue. Schema changes are numbered and run at start. The index can always be
rebuilt from the folders; settings cannot, so a damaged database is moved aside, never deleted.

Search runs on an in-memory copy of the index, so that a key press never waits for the disk.

## Log and problem files

They are plain text in the place the system has for logs: `~/Library/Logs/Qaraoke` on macOS and
`%LOCALAPPDATA%\Qaraoke\logs` on Windows. SRS D-1 to D-5 say what goes in.

- Only our own crates write to the log. What a dependency logs can hold a path or a text.
- A panic message is never kept, because it can quote the text that was being read. The place in the
  code is enough. It is written from the name of the crate, without the folders of the computer that
  built it.
- The panic hook also runs in the audio callback and for a panic that is caught. In the callback it
  only stores the place for another thread to write, and a caught panic does not count as a crash.
- A small file exists while the app runs and is removed when it closes. Finding it at the start means
  that the last run did not end normally. This also covers what a panic hook never sees.

## Tests

| What | How |
|---|---|
| Readers | Small files made in the test, plus random and cut-off input |
| Player | Render to memory without a device; compare events and timing, not audio bytes |
| Clock, breaks, countdown | A fake clock |
| Thai text | A picture or the glyph positions of words such as ที่ น้ำ ผู้ ปิ่น เก็บ ก๋วยเตี๋ยว |
| Problem files | A second process that panics on purpose, with a song title and lyrics that must not appear in any file |
| Long play | Two hours in real time before each release, counting dropouts |

## Packaging

The app is a normal macOS bundle first; Windows is built in CI from the start. The SoundFont is not
in Git: a script downloads it from a fixed commit, checks its SHA-256, and puts it in the bundle.
