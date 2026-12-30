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
- **Background work:** scanning, reading songs, loading a SoundFont, saving. Scanning and saving have a
  thread each, see Library.

## Player

The synthesizer (RustySynth) turns notes into sound. The player around it is ours, because the
sequencer that comes with RustySynth has no key change, no seek and no lyrics.

- The song becomes one list of events in time order, with a tempo map from ticks to seconds.
- **Speed** scales the time between events, so the key does not move. The position is a whole number of
  hundredths of a frame, so that a speed in percent never drifts. A time is rounded up to it, and after
  the end the position is the length of the song.
- **Key** adds semitones to each note, but not on the drum channel (10). A note that would leave the
  range 0 to 127 moves by octaves until it fits. Each note that is on remembers the key it started
  with, so its note-off always matches after a change.
- **Pause** and a silenced channel let go of their notes and lift the sustain pedal. The song gets its
  pedal back when the channel is heard again.
- **Seek** stops all sound, then replays programs, controllers and pitch bends up to the new place
  without playing the notes in between.
- **Too high to play:** the synthesizer panics when one step through a looped sample is longer than the
  loop, and a song can cause that with a wide pitch bend. How high each note can go is worked out when
  the SoundFont is loaded, and a note that could go higher is left out. Nobody can hear one that high.
- **Guide melody** is a channel that can be silenced. The guess compares each channel's notes with
  the lyric times: one note at a time and starting where syllables start scores high. The user's
  choice always wins. The guess is made in the background, when the song is read, and again when its words
  are read in another encoding, because the times can belong to other letters then.
- **Settings of a song:** the app compares what the speaker has with what the library remembers, and sends
  only the difference: before the first note, and after each change. A new song starts in its own key and
  speed with every channel on, so nothing of the one before stays.

## Clock

`lyric time = time of the last sample sent - output delay - the user's setting`

After each buffer, the callback publishes the place in the song after its last frame and when that
frame is heard. The output delay is part of that time, when the audio system reports one. The
interface counts back from there, so it never runs ahead of the audio, and it never moves backwards
without a jump.

On macOS, that time already has the wait for the buffer in it, and `cpal` 0.18.2 adds the length of the buffer once
more: measured, 44 ms became 90 ms with 2,048 frames. So the callback takes the same length off again: the
buffer that the device says it has, read once when the speaker opens, as `cpal` does. A device can ask for less at a
time than that, as Bluetooth headphones do. Only when it does not say its size, it is the length of what it asked for.
Look at this again with every new version of `cpal`.

**The buffers on macOS have 2,048 frames**, 43 ms at 48 kHz. The system would choose 512, which is 11 ms, and on a very
busy Mac its sound service can wake up later than that has room for. In 90 minutes on such a Mac there were 5 gaps with
512 frames, 2 with 1,024 and 1 with 2,048. No size closes them all: the one that was left was 130 ms long.

- **The price** is that a pause, a new key or a new volume is heard later: 48 ms on average, and 64 ms at the most, which
  is up to 90 ms from the key to the sound in the speaker of a Mac. A jump still shows at once.
- **Always a power of two**, the nearest that the speaker allows. With 2,000 and 2,016 frames, macOS never came back
  from starting the speaker.
- **At less than 44.1 kHz it has fewer frames**, so that it lasts no longer. Headphones have 16 kHz while their
  microphone is on.
- **When the speaker says no**, or does not say what it allows, it opens with the size that the system chooses. That is
  for an error. There is no way back from a size that never starts: after one, no other size starts in the same process
  either, so a time limit with a second try would not help.
- **Windows** keeps the size of the system. There, `cpal` uses a fixed size only for the length of the queue: the
  system still asks every 10 ms, and the range that it reports is just those 10 ms.

The user's setting is for what the audio system does not report, as with many wireless speakers. It is up
to a second either way and is kept under the id of the device that plays. Only the lyrics use it. The
place in the song stays the one that is heard.

The test of that setting plays a beat every second, and a small light goes on by the clock of the lyrics.
The light keeps half a second between two flashes, also while somebody holds the key that moves it,
because quick flashes are dangerous to some people.

The stage asks for the next frame only while that place can still change: while the song plays, and
after a pause until the last sound is heard. A new song is at its start until the callback has taken it,
because the report before that is about the song it replaces. In the same way, a jump counts as done as soon
as it is sent, so that a paused stage draws the new place and two quick presses go twice as far.

A wireless speaker still plays old audio for a moment after a change of speed or a pause, so the
report also holds the stretch of audio before the last change. After a jump, the new place shows at
once and waits until it is heard.

## Speaker

A song on the stage keeps its music, so that any speaker can go on with it. The speaker has the song or
the song waits at a place, never both. While it waits, what the user does changes only what the next
speaker is told: the song, its key, speed and guide melody, the place, and "play" when somebody wants to
hear it and the countdown does not hold it. A song starts the same way.

A song waits in three cases:

- **The speaker is gone.** The app looks for another one every half second, for as long as a song needs
  it: the device that the user chose, or the one of the system when that is away or does not work. Without
  a song it tries once, so that the settings are about the speaker that will play.
- **The user chose another device or SoundFont.**
- **The test of the lyric timing** has the speaker.

A speaker counts as gone when the audio system says so, and when it has not asked for sound for five
seconds. It also counts as gone when the system moves the sound to another device. On macOS the stream
would play on there by itself, but nobody would know that the delay is another one. Windows ends the
stream at that moment.

A SoundFont is read while the one before plays on, and takes its place only when it works. The volume is
part of the player and moves in small steps, because a jump would click.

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

## New year countdown

What the countdown shows depends only on the time and its time zone. It looks at the clock at every full
second, all year, because a single long wait would be wrong after the computer slept or its clock was
changed. When the system does not say its time zone, there is no countdown.

`Countdown` is a view that goes on top of any screen. It tells its observers when it changes, and says
whether a song has to wait at that moment. It does not touch the player itself: the window draws it on top of
every screen and hands that on as `Player::hold`. The player keeps this apart from what the user wants, so a
paused song stays paused and a song that starts in that time waits too. The fireworks are a view
of their own, so that their frames reach nobody else. The last ten numbers are drawn as shapes, because
Windows does not draw text that large (decision 9).

Trying it moves the clock of the countdown to the last ten seconds, so it takes the same way as the real one,
which goes first. Whether it is on is a setting in the library. Until the library is open it counts as on, and
it does not need one.

`cargo run --release -p qaraoke --example new_year -- 23:59:45` shows it as if it were that time.

## Between songs

`Break` counts the seconds and then asks the host for the next song. It stays until that one is on, so that a
song that does not open leaves no silence behind while others wait. It does not count while the
countdown to the new year fills the window, or while a song that somebody chose is read. The window ends it
when a song starts, when nothing is left that could start, and when the next song finds no speaker. One that
goes away earlier can be back by then.

The window also waits for the idle screen. Every key, before it does anything, and the mouse start its minute
again, and so does the end of the last song. Trouble with the sound takes the screen away, because the picker
says what to do. `Idle` draws at most 30 times a second, from a timer and not
from the frames of the display. The place of its clock comes from the time since it opened.

## System

`system.rs` has what the app asks of the computer apart from sound: the time, whether the user wants less
motion, and to keep the display on. Tests hand in their own. GPUI does not read the setting for motion, and
what it has against sleep keeps the computer awake but not the display. The setting is read whenever the
countdown changes. The display stays on while a song plays, a break counts or the countdown shows, and may sleep
otherwise, also behind the idle screen.

## Library

`Library` holds the songs, the folders, the queue and all settings in memory, so the interface never
waits for a disk. Two threads work behind it:

- The **storage thread** owns the database and is its only writer. It also starts the scans, one folder
  at a time, so that each starts from what the last one found.
- The **scan thread** looks at files and reports one at a time. A song can be found as soon as it is
  read, and a long scan does not hold up saving the queue. What the user does is saved before what a scan
  has found, because only the scan can be done again.

The app has one `Host` around the library and the player. It is neither in the library, which knows
nothing about sound, nor in the picker, because the stage, the settings and the break between songs need
it too. It says when a song starts and ends, and what comes next. The window decides what to show.

What is new comes back in order, and the interface takes it in with `update`. When saving fails, for
example on a full disk, the app goes on with what is in memory and says so.

`Host` also changes what is remembered for the song that is on: first in the library, then in the player. An
encoding is the exception. The song is read with it first, in the background, and it is kept only when
that works. With a wrong one, the times of an NCN song do not fit its letters, and the next scan would take
the song for a broken one.

The picker takes in what is new at most ten times a second. Each time it puts the songs in order and
searches again, which would hold up the keys if it happened for every song of a scan.

The app hands in the reader. It remembers the folders it listed until the next scan starts, because the
words of a song can be in another folder, with a name that differs in case. A scan asks it which files make up each song. It reads the song only when
a size, a change time, the list of files or the chosen encoding is not the same as last time.

- **Out of reach is not gone.** A folder that cannot be listed to its end keeps its songs as unavailable,
  and so does a known song that cannot be read this time. Before a song counts as gone or broken, the
  scan looks once more whether its files and folders can be reached, because a drive can go away at any
  moment. Only a file that is missing from a complete list is removed.
- **One bad file never stops a scan.** When the reader panics, that file is skipped with the reason
  `panic`, and the scan goes on.
- Links to folders are not followed, so a scan always ends. `._` files from macOS are ignored.
- When folders of the library lie inside each other, the nearest one around a song looks after it.

Search runs on the copy in memory. It compares texts in one form: no upper case, single spaces, nothing
invisible, and one way to write ำ and แ, which can be typed in two. The exact song code goes first, then
titles that start with the text, then the rest by title.

## Demo song

The song that comes with the app has no file in Git or in the bundle. `demo/song.rs` has its tune, words,
chords and beats, and is the source from which the app makes the `.kar` file, the same bytes each time.

An empty library offers it. Choosing it writes the file to `Songs` in the application data folder and adds that
folder to the library. From there on it is a song like any other, so nothing else in the app knows about
it. Whoever only adds their own folder never gets it. A file that is there and whole is left alone.

## Storage

One SQLite database, `library.db` in the user's application data folder, holds the song index, settings,
per-song settings and the queue. Songs are known by their path everywhere, so the index can always be
rebuilt from the folders, and what the user chose for a song waits until it comes back.

- Schema changes are numbered and run at start. When a reader understands more than before, a schema
  change empties the fingerprints, and the next scan reads every song again.
- One Qaraoke at a time can have the database open. A kill loses nothing that was saved. When the power
  fails, the last changes may be lost.
- Settings cannot be rebuilt, so a damaged database is moved aside with its log, never deleted. The app
  hears its new name. Damaged means that SQLite says so, or that a table or column is missing. Every
  other error, such as a database that is in use or comes from a newer version, leaves it where it is.
- The first entry of the queue is the song on the stage. That makes it first after a crash. A song goes
  there when it has started and not when it was chosen, so one that does not open changes nothing.
- When the next song does not open, the one behind it is tried. A broken song leaves the queue. One that
  cannot be reached keeps its place.

## Log and problem files

They are plain text in the place the system has for logs: `~/Library/Logs/Qaraoke` on macOS and
`%LOCALAPPDATA%\Qaraoke\logs` on Windows. SRS D-1 to D-5 say what goes in.

| File | Holds |
|---|---|
| `qaraoke.log` | The start with the version and the system, when a speaker opens, with the frames in its buffers, or is lost, what else did not work, panics, and the end. Times are in UTC |
| `qaraoke.old.log` | The part before that. Each of the two has at most 2.4 MB, and a full one replaces the old one |
| `problem-<time>-<code>.txt` | One panic. The newest 20 stay |
| `qaraoke.running` | When this run began. It is there, and locked, while the app runs |

- Only our own crates write to the log. What a dependency logs can hold a path or a text. The app hands in a
  `log::Event`, which has no text in it, so an error is logged as its kind and never with its message. No
  song is logged so far.
- One thread writes the log, so nobody waits for the disk. Only a panic that nobody catches is written where it
  happens, because the process may end right after it.
- A panic message is never kept, because it can quote the text that was being read. The place in the
  code is enough. It is written from the name of the crate, without the folders of the computer that
  built it.
- The panic hook also runs for a panic that is caught, and before it is known that it is. So code that
  catches one does it with `qaraoke_song::catch`, which says so first. A caught panic is one line in the log with
  its place and code. It does not count as a crash and leaves no problem file. A second panic before the
  first is caught ends the process, so that one leaves a file.
- In the audio callback the hook only stores a pointer to the place. The log thread looks for it once a second.
- `qaraoke.running` is removed when the app closes, after the library is saved. Finding it at the start
  without its lock means that the last run did not end normally. This also covers what a panic hook never
  sees. With its lock, another Qaraoke is open.

## Tests

| What | How |
|---|---|
| Readers | Small files made in the test, plus random and cut-off input |
| Player | Render to memory without a device; compare events and timing, not audio bytes |
| Library | Made-up songs in a folder of the test, and a second process that is killed |
| Clock, breaks, countdown | A fake clock |
| Thai text | A picture or the glyph positions of words such as ที่ น้ำ ผู้ ปิ่น เก็บ ก๋วยเตี๋ยว |
| Problem files | A second process that panics on purpose, with a song title and lyrics that must not appear in any file |
| Long play | Two hours in real time before each release, counting dropouts: see below. Two minutes of it on a fake clock with every change |

### Two hours of karaoke

`cargo run --release -p qaraoke --example long_play` plays made-up songs with the real `Host`, `Player` and
speaker. It changes key, speed and guide melody, jumps, skips, pauses, and takes the speaker away and gives it
back. A seed decides when, so that a run can be done again. The report is `target/long-play.txt` and ends with
yes or no. A report without its last line is from a run that crashed.

- **`--speaker NAME`** opens only that speaker, whatever the system uses. Without one of that name, the run does
  not start. When it goes away during the run, that is an error, and no other one opens. The report names
  each speaker that opens, with the frames in its buffers.
- **`--launches no`** opens no window at the start, so a run can go on beside other work. The report says that
  launches were not measured, and that is no failure.
- **A dropout is counted in the audio callback**, where the sound is made: a buffer that is late, one that took
  longer to make than it lasts, one that is silent because the player has failed, and one that the system
  reports. One hole can count in more than one way. The player counts for every speaker, also for one that
  plays to memory.
- **Late** means both: the buffer is heard more than half a buffer, or more than 6 ms, after the end of the one before,
  and the device asked for it more than 1 ms later than it should have. The clock of Bluetooth headphones moves by up to 10 ms to and
  fro while the device goes on asking at the same pace, and nothing is missing then. In measurements it asked at most
  0.4 ms late when only the clock moved, and at least 1.7 ms late when sound was missing. The time it asked is from the
  clock of the computer, because the one that comes with the sound moves too.
- **The length of each gap** is in the report, on the line of its dropout. It is known only for the late ones. The
  callback keeps the last 32 in memory that is there from the start, and the run looks four times a second.
- A callback that never comes counts nothing. So a song that does not move for a second is an error, and so are
  a speaker that is lost by itself, a panic, and a computer that slept.
- **Memory** is what the system counts for the process, with what is compressed. The first quarter of the run
  is left out. Then the middle of the second half may be 10 MB above the middle of the first.
- Launch, search and memory are measured before the run with 10,000 songs. The window is only open for the
  launches, so the screen has to be on, and may be locked when the songs play. The numbers are from a build with the test
  code of GPUI, as all examples are.

## Packaging

The app is a normal macOS bundle first; Windows is built in CI from the start. The SoundFont is not
in Git: a script downloads it from a fixed commit, checks its SHA-256, and puts it in the bundle.

`packaging/macos/build.sh` makes the bundle and a zip of it. `Contents/Resources` has the icon, the SoundFont
and the licenses. The font is inside the program.

- **Which SoundFont plays:** the file after `--sound-font`, then the one that worked last, then the one in the
  bundle. When the one from last time does not open, the one in the bundle takes its place, and the choice is
  kept for the next start. A bad file after `--sound-font` is told and not replaced. The path in the bundle is
  never remembered, because people move apps.
- **Signing:** the hardened runtime is always on, with no entitlement. Without a certificate the app
  gets an ad hoc signature, because macOS calls a downloaded app without any signature damaged.
- **Licenses:** `cargo-about` collects the text for each Rust package in the app. It stops the build when a
  license is not in `packaging/licenses/about.toml`, which has the same list as `deny.toml`.
- Our code and the packages leave no folder names of the computer that built them in the program. The shaders
  of GPUI do: they keep the place of `target`, and GPUI has no setting for that. So a release is built in a
  folder that names nobody.

[Release](release.md) has the steps from a tag to the download.
