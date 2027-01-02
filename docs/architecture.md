# Architecture

One desktop app, one process, one Cargo workspace. Start small: split a crate only when a second
user of it appears.

## Crates

| Crate | Holds | Depends on |
|---|---|---|
| `qaraoke-song` | The song model, readers for `.kar` and NCN, a writer for `.kar`, text decoding, lyric lines | nothing of ours |
| `qaraoke-engine` | The player: clock, key, speed, seek, guide melody, synthesizer, audio output, the microphone, the note of a voice, the score | `qaraoke-song` |
| `qaraoke-library` | Folder scan, search, favourites, history, queue, singers, per-song settings, storage | `qaraoke-song` |
| `qaraoke-plugins` | Reads packages with a look and their typeface, runs scripts that draw, and runs plugins that read other kinds of song files in a closed box | nothing of ours |
| `qaraoke-plugin` | The kit for people who make such plugins, with an example in `lrc`. The app does not have it | `qaraoke-song`, and one file of `qaraoke-plugins` |
| `qaraoke-remote` | The server for phones on the home network: who may ask, for what, and how much | nothing of ours |
| `qaraoke` | The GPUI app: screens, keys, messages, countdown | all of the above |

All but the last have no GPUI in them, so their tests run fast and on any system.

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
- **Phones:** while the server for them is on, it has a thread that waits for connections and one for each of them. None
  touches the library or the sound, see [Remote](#remote).

- **Scripts:** each has a thread of its own, see [Scripts](#scripts). The interface thread only takes its last picture.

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

### How strong the instruments are

`Controls::strengths` says it for five groups, from 0 to 1: drums, bass, piano and guitar, strings and pads, and the
guide melody. It is for a picture that moves with them.

- **From the notes.** The synthesizer only gives the sound of all instruments together, so a meter next to it hears
  the same messages. A note is as strong as its velocity, the volume and the expression of its channel. It fades within
  a second, but strings, pads, winds and the melody stay up while it is held. The strongest channel of a group counts.
- **Which group** a channel belongs to comes from its instrument in General MIDI. Channel 10 is the drums, and the app
  says which one is the melody. A channel that is off sends no notes, so it is 0.
- **Atomic numbers only.** The callback writes one for each 20 ms of the song, with the place and all five strengths in
  it, so that none is ever half old. The last 5 seconds are kept, and a jump forgets them.
- **At the place of the lyrics.** The interface asks for the place that the lyrics show, so the delay of the speaker,
  the speed and the user's setting are in it. With lyrics that are earlier than the sound that was made so far, it gets
  the newest strengths. That happens only when the setting is earlier than the speaker really is, because what is
  heard was made before.

## Clock

`lyric time = time of the last sample sent - output delay - the user's setting`

The delay and the setting are time of the speaker. At half speed the song comes only half as far in it, so both count half
there.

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
- **Linux** keeps its own: 25 ms for a sound server, and what the device has for ALSA.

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

A moment that has passed has a place in the song too: what a singer heard when they sang a note.
`Controls::place_at` gives it from the same report, and leaves the clock of the lyrics alone. The report says when
each of its two stretches of audio began and ended. A moment in neither has no place: the song stood still, was at
another place before a jump, or it is too long ago.

## Voice

`NoteFinder` turns the sound of a microphone into notes, 50 times a second: which note, how sure it is from 0 to 1,
and when it was sung. The score uses it. It opens no device and keeps less than a tenth of a second of the sound.

- **How:** the sound is compared with itself a little earlier. The step back at which the two are most alike is one
  round of the wave. With 40 ms of sound, a voice from 80 to 1,000 Hz is found.
- **No note** for silence and noise, for a tone above or below that, and for several things at once. Music from
  the speaker does not matter while it is 10 dB quieter than the voice in the microphone. Music without a voice can
  give notes, because the finder does not know who makes a sound.
- **Thread:** it allocates, so it never runs in an audio callback. The callback of a microphone hands the samples on
  through a bounded lock-free queue, and a thread of its own finds the notes. That takes well under 1% of a core.
- **Time:** the samples come with the time at which they reached the microphone, so its delay is taken out before.
  The time of a note is the middle of the sound it was found in. After a hole of more than 20 ms the finder starts
  again.
- **Place in the song:** `Controls::place_at` with the time of the note, on the same clock as the speaker. To compare
  it with the lyrics, take the user's setting off, as for the lyrics.

## Score

`Singer` in the engine takes the sound of the microphone and gives 50 moments a second, each with the note that somebody
sang, or none. `Judge` compares them with the guide melody. `Score` in the app brings the two together.

- **The music is in the microphone too**, and the guide melody is in the music. So the callback of the speaker hands on
  what it plays, in one channel, through a queue like the one of the microphone (`Controls::take_played`). `Singer` follows
  how loud both are, in 17 bands of a third of an octave. How much of a band reaches the microphone hardly changes during a
  song, so it is learned from the quietest seventh of the time: a singer rests, and never sings in every band at once. A
  note counts when one of its first three overtones is 6 dB louder than the music alone would be.
- **Echoes and a late speaker:** the music is taken to be as loud as it was at any time in the last 0.3 seconds. The user's
  lyric timing moves it too, for a speaker that is later than that.
- **It learns again** each time the microphone opens. Whoever sings from the first moment on, without a rest, is taken for
  music until they take a breath of a second or so. Most songs begin with a few bars for that.
- **What that gives,** with the sounds of the app, a made-up room and made-up singers: with music as loud as a voice and nobody
  singing there is no score, and with music 10 dB under the voice a perfect singer still gets 100. With music
  as loud as the voice, a perfect singer gets 45 to 80. A quiet singer beside a loud speaker is not heard for sure.
- **Right** is a note up to half a semitone off, in any octave, up to 0.15 seconds from its place. Half of a note is enough,
  because of breath and of letters without a tone. A wrong moment takes off a quarter of what a right one gives, so that
  speaking collects nothing by chance. Long notes count more.
- **What counts** is only what was listened to. Less than half of the melody gives no score, and neither do fewer than 25
  points, which speaking or an odd room can reach.
- **When:** the score is made when a song comes to its end by itself (`PlayerEvent::Finished`). That comes before the song
  leaves its place in the history, so the score finds its entry. A song that is skipped has none.
- **Kept** in the history, only in an entry with a name. The database makes sure of that, because a name can be deleted
  while its song is still on.

## Microphone

`Input` in the engine opens a microphone. `Microphone` in the app decides when. The player knows nothing about it, so
nothing that happens to a microphone can stop a song.

- **The way of the sound:** the callback takes the loudest channel at each sample, so that one voice on a big interface
  stays as loud as it is, and puts them into a bounded lock-free queue, in pieces of
  at most 256 samples. It allocates nothing. Each piece has the time at which it reached the microphone, on the
  clock of the speaker. So a piece that found no room in the queue moves no other one, and `NoteFinder` can take them as
  they are.
- **What happens to it:** `take_in` in `microphone.rs` empties the queue every 50 ms, in the background. It keeps how
  loud it was, and hands on the notes that were sung. That is the only place in the app that sees the sound, so it is the one to look at for the promise that it
  is never saved, sent or played. A test looks for the samples in every file of the app, and compares which files there
  are and the sound of the speaker with and without a microphone.
- **When it listens:** while `Player::wants_voice` says so. The song is on, and is not paused, held by the
  countdown, or behind the timing test. It is opened in the background, and starts only after the interface thread has looked
  again whether it is still wanted and has put up the sign. The thread for the sound looks once more before it starts. The
  sign goes after the device is closed. `with_window_keys` draws it over every screen, so a new page cannot hide it.
- **The one that was chosen, or none.** Nobody chose another one, so there is no default. A speaker is refused, because
  the audio library would record what it plays.
- **Away:** the signs of a lost device are the ones of the speaker, also the look twice a second on Linux, where the sound
  server would move the recording to a microphone that nobody chose. The app tries the chosen one again every 2 seconds.
- **Without a speaker** it goes on for 5 seconds. The microphone of a wireless headset turns the speaker of that headset into
  another one, so the speaker is lost for a moment. Closing the microphone then would turn it back, and so on.
- **At the end of the app** it closes, also when it is still being opened, and the app waits for that as it does for a
  speaker: ten seconds at most, through a channel of its own. One task in the background has the microphone from before
  it opens until it is closed. The interface thread never has it, because it takes nothing any more when the app ends.
- **Permission:** on macOS, `AVCaptureDevice` says what the user allowed. Only a choice in the settings asks. A later
  choice drops the question, so a late yes means nothing. When macOS forgot the answer, nothing opens, because opening
  would ask. Windows asks nobody about a desktop app. There, a no is an error with the number `0x80070005` when the microphone
  opens.

`cargo run --release -p qaraoke-engine --example listen` prints the notes of a real voice.

## Words on a MIDI file

`TappedLyrics` has the words in pieces and the times that were tapped for them. `TapPage` is the page, and does nothing
but turn keys into its steps.

- **The time of a tap** is the place that the lyrics show at that moment, so the delay of the speaker, the user's setting
  and the speed are out of it already. A key counts only while the music moves.
- **Times always grow**, and what is tapped or moved by 50 ms at least, because two pieces on one tick become one in a `.kar`
  file. The times of a file only have to grow, and are rounded to the nearest millisecond, so that saving a song and opening
  it again and again moves nothing. A tap takes away
  the times further on that are not later any more. That is how a line in the middle can be done again.
- **A key that is down for 0.3 seconds or more** also gives the piece an end. A `.kar` file has no place for it, so it becomes
  the time of the space after the piece. Without a space there, the end is not in the file.
- **Other words:** the pieces at the start and at the end of a line that are the same, and the same lines of a text that is put
  in again, keep their splits and times. A piece is only the same when the new text can be split behind it: `ก` is not the
  start of `กาง`.
- **Saving** is in `Host`, in the background, so it ends also when the page is closed. The library reads the new file at once,
  without waiting for a look, and marks it as made here, for the backup. While a backup goes in, the library is closed, and
  gets the song when it is open again. The kept work goes only when it is still what was saved. Otherwise the page also
  opens the old file the next time, because the change is kept under that one.
- **Undo** keeps the state before each step. The lines that a step leaves alone are the same ones in memory.
- **The music is no song.** `Player::try_out` plays it on the way of a song, so a lost speaker, the test of the lyric
  timing and the new year work as always. But `Player::song` does not give it, and no event tells of it, so it never gets
  into the queue, the history or the stage. At its end it stands still.
- **Kept** as one text in a setting of the library, under the path of the file, after each step. So a crash loses nothing,
  and every file has its own work. `KeptWork` keeps it apart for each length of the music that was under that path, so another
  file there never writes over the work on the old one. There is no limit, because one would throw work away. Work from before
  the length was kept gets it when it is opened. Other music with the same length is not noticed. The page also keeps the bytes of
  the file for the new song, because the file can be replaced while the page is open. The page does not open without a library. When something could not be saved, the library
  saves all settings together every three seconds until that works, because a later change that is saved does not bring back
  the one that was refused. The page tells of the trouble until then.
- **Only two lines are shaped** for a frame, the one with the next piece and the one after it, because a text can have ten
  thousand. Their size is the one at which the widest line of all fits. It is worked out once, and again when the words or
  the window change.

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
stream at that moment. The sound server of Linux says nothing, so there the engine looks every half second whether the
speaker is still in its list, over the connection that the whole app shares, and with the same number. One that went and came
back between two looks has another number, and counts as gone too. The server also has a speaker that is none, for when the last one goes, and that does not count.

Windows can refuse its default speaker from the moment one was away, although it is back. Then the app opens the
device that the default one stands for. Windows does not tell that stream when the sound moves to another device, so
the song stays on this one until it is gone or somebody chooses another.

**No speaker is open any more when the app has ended.** macOS can keep the session of a program that ends before that,
and its sound service stays busy with it. Every speaker holds one end of a channel, from before it is opened until its
device is gone, so the channel closes when the last one goes. `Player` lets go when the app ends or the last window
closes, and the end waits for the channel, up to ten seconds, because a speaker can hang. One that is still being
opened goes again as soon as it is there. When the sound service of macOS is very busy, ten seconds can be too short,
and a session stays all the same. The library is saved before this, and the updater starts after it.

A SoundFont is read while the one before plays on, and takes its place only when it works. The volume is
part of the player and moves in small steps, because a jump would click.

## Lyrics on screen

A line is shaped once for a window size, as a whole, so that Thai marks are placed by the font. It is
then drawn from that one shape, with the sung colour on the characters that are sung and the base
colour on the rest. Never shape or draw a line letter by letter.

The colour changes between whole characters (grapheme clusters), and not at a place on the screen. A
mark can reach over the next letter, as in รัก, and an edge there would cut it in two.

![Words with marks above and below, half sung](images/thai-marks.png)

A character has two times. `start` is the one in the file. It decides which line shows and which channel
is the guide melody. `reached` is when the colour comes to it. The two are the same in an NCN song, which
has a time for each character. A `.kar` has one for a whole syllable, and there `follow_melody` moves
the colour through a syllable that is held:

- A syllable lasts until the next one starts, or until its last note in the guide melody ends. One under 0.3
  seconds changes at once.
- Its characters share that time evenly, or a second when it is longer, because nobody knows how much of a
  pause is sung. The last syllable of a line has half the time until the next line, which takes over then.
- With several notes in the guide melody, the characters are shared out over them, and each note starts with
  a whole character. The melody is the channel that the user chose, or the guess, also while it is off.

![A held word at four moments](images/held-syllable.png)

What the stage shows depends only on the lyrics, the position and the window size, so seeking needs
nothing special. `cargo run --release -p qaraoke --example stage` shows it with a made-up song and
prints the frame times.

## Splitting Thai

Thai has no space between words, and spelling alone does not say where a syllable ends: ดีกว่า could be ดีก|ว่า.
`split/syllables.rs` tries every way to cut a stretch of Thai into the shapes a syllable is written in. Each has a
cost, and the cheapest one wins, in a time that grows with the length of the text.

- The words come from the dictionary of `icu_segmenter` and are only a hint: a syllable that reaches over the edge
  of a word costs more. The dictionary takes the longest word it knows and goes wrong after it, as in มีด|า|ว for
  มีดาว, and it has no names or slang.
- `EXCEPTIONS` has what spelling cannot say, such as เพ|ลา. A word that is split wrongly goes there, and into
  `words.txt`, which the tests read.
- `unseen.txt` has words that the rules were not made with. It shows how good they are with others, so never change
  a rule for one of them.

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

The same task of the window ends the game after 15 minutes. `Idle::rest` drops the timer that draws and the song, and
keeps the moment, so the clock on another display goes on from the same place after a key.

## Two windows

`MainWindow` is the view of the first window and also decides what the second one shows. `Displays` knows which
displays are connected, which one the first window is on, and the settings, one for each display. `place_lyrics`
compares where the lyrics have to be with the window that is open, and opens or closes it. It runs after every change
of these, so nothing depends on the order in which the system tells them.

- **Nothing is there twice.** Both windows draw the same `Break`, `Countdown` and `Idle`, and the one `Stage` is in
  one window at a time. The song belongs to the player, which knows nothing about windows.
- **Both make their keys from the same state**, with `with_keys` and `with_window_keys`. What a key does with a window,
  such as the full screen, is done with the first one.
- **Closing the first window closes the other**, which only has a weak reference to it, and the app ends.
- **Frames:** GPUI draws a window without the keys at most 30 times a second. The window of the lyrics turns that off,
  and each window follows its own display.
- **On macOS** it is a window without a frame over the whole display, because the full screen of the system is a space
  of its own. The Dock and the menu bar hide while it is there.
- **Leaving full screen:** on Wayland the desktop may send no size, as Weston does, and GPUI then keeps the one of the
  display. `WindowSize` remembers the one from before and gives it back. A size that the desktop sends always counts.
- **On Linux** this needs Wayland. On X11, GPUI knows all displays only as one, so there is no other one to choose.
- **Which display it is:** the UUID on macOS. On Windows, GPUI only knows the place of a display, so the path of the
  monitor is asked from Windows, with its name. On Wayland it is the UUID that GPUI makes from the connector, and there is no name.

## System

`system.rs` has what the app asks of the computer apart from sound: its language, the time, whether the user wants
less motion, what a display is called, and to keep the display on. Tests hand in their own. GPUI does not read the setting for motion, and
what it has against sleep keeps the computer awake but not the display. The setting is read whenever the
countdown changes. On Linux the desktop answers over D-Bus, which can take a while, so `reduces_motion` gives a task: the last
answer counts until the new one is there, and the interface never waits. The display stays on while a song plays, a break counts, the countdown shows or the idle screen has a
song to guess, and may sleep otherwise, also behind the idle screen after its 15 minutes.

## Language

`words.rs` has every text as a `Text` with one field for each language, so a text that misses one does not compile.
A sentence with a number or a name in it is made in all of them at once. What is kept for later, such as the
notice on the picker or the trouble on the stage, keeps the whole `Text`, and the view takes the one it needs when it
draws. So a change shows at once, and nothing that plays knows about it.

`Language::current` is a global of GPUI and not a `static`, because each test has an app of its own. It starts as the
language of the system. When the library opens, a choice in its settings takes over. The menus of macOS do not draw
themselves again, so they are made anew after a change.

## Theme and background

`theme.rs` has the colours of every theme. The one that is on is a global, for the same reasons as the language, and a
choice in the settings of the library takes over when that opens.

`Background` looks after the picture behind the stage, the break and the idle screen. `background::behind` gives those
three an empty screen with it, in both windows.

- **The app has a copy**, `background.png` in the application data folder. Without that file there is no picture. The copy is at most 2560 pixels long, so it takes at most 26 MB of memory, and
  as much on the graphics card for each window. It has nothing of what a phone writes into a photo, such as the place.
- **A picture is untrusted input**, like a song. Its size is checked before it is decoded, only three kinds are read, and
  a panic is caught.
- **It is dimmed once**, for the darkest text of all themes, so that another theme does not need the original. All of it is
  dimmed evenly until 95% fits, and what is brighter than that is dimmed by itself. So a few lamps do not turn a photo of
  a night black. Then no pixel is too bright for any text, and the graphics card cannot make one by mixing two.
- **One thing after the other.** Reading the copy at the start, choosing and taking away wait in one line, in the
  background. So the last choice wins, however long a large photo takes.
- **What was chosen is done before the app ends.** The end waits for that line, up to ten seconds, after the library is
  saved. Only a disk that does not answer takes longer. The copy gets its name last, so also then the one before is whole,
  but `background.new` may stay beside it until the next choice.
- **The picture that moves** (`background/moving.rs`) takes its place while the setting `background` is `moving`. The file
  stays. A picture that is chosen then turns it off, but only when it opens. `Background` changes this, and the window
  writes the setting, because a large picture can be ready after the settings were closed.
  It writes `still` as soon as a picture is chosen, because the app may end before that one is ready, and `moving` again
  when the picture is refused. Only when the app ends before a refusal, nothing moves the next time.
- **Never a flash.** `Motion` is between the strengths and the picture. All of it may begin to get brighter once in half a
  second, and only fades in between. That is real time and not the time of the song, which can be faster, and it is kept
  for the whole app, because a new song makes a new stage.
- **Less motion** is asked from the system when the window comes to the front too, because somebody may have turned it on
  during a song.

`cargo run --release -p qaraoke --example stage -- --picture` prints the frame times with one, and `--moving` with the
one that moves.

## Looks

A [look](plugins.md#a-look) is a layer. It lies on top of the theme, the picture and the words, and nothing of it is ever written into
what somebody chose. So without it everything is as before, whatever happened in between.

- **`Package`** in `qaraoke-plugins` reads the file. It unpacks into memory, counts what comes out, and believes no size. The zip
  is read by our own code, because no reader for it was in `Cargo.lock`, and because the two places in which a zip names its files
  have to say the same here. `flate2`, which was there, unpacks. Files that share their bytes, or that are packed far larger than
  they are, are refused before that, and all of them together have ten seconds.
- **`Plugins`** in `plugins.rs` of the app owns what is on. It reads and checks every part in the background, and only then changes anything.
  Its copies are `plugins/<SHA-256>.qaraoke` in the application data folder, and the setting `look` has the SHA-256 of the one that
  is on. A copy with other content is not turned on.
- **Colours:** `Theme::current` stays the theme that somebody chose, and `theme::colors` is what shows. `LookColors::check` in
  `qaraoke-plugins` has the rules, for our themes in the tests and for a look when it is added.
- **The background** goes through `picture.rs`. It has its own place in `background.rs`, above the own picture and the one that
  moves. When the darkest text of the look is darker than ours, a black layer lies on every picture.
- **A typeface** goes to the font code of the system, which is not ours. So `Typeface` in `qaraoke-plugins` writes a new file with only the tables that are needed, no programs and no pictures, and draws each outline of that
  once, for at most ten seconds. Tables that share their bytes are refused. A glyph that does not fit gets empty in the new file,
  because `GSUB` can put one that no letter has in the place of another, and GPUI makes a picture as large as the glyph before it
  asks whether that is too large. The box in front of an outline counts too: Core Text believes that one. `typeface/rules.rs`
  counts what `GSUB` and `GPOS` name before any of that, because the system goes through all of it for each new text, and a few KB
  can name billions of rules. The typeface has a name of its own, so
  that it never takes the place of another font, the line height of ours, and only the letters that fit. GPUI takes ours for the
  rest. In the drawing of the summary, each piece of text names its font, because a drawing would take any font of the system.
- **Sounds** are read into a `Clip` when the look is turned on. `Command::Sound` hands it to the callback, which only mixes it, at the
  rate of the speaker and before the volume. The one before goes back to be freed. Its loudest twentieth of a second has a strength of
  0.02 at most. With the instruments of the app, the demo song has 0.038 in the middle and 0.077 at its loudest.
- **Words:** `CHANGEABLE` in `words.rs` has the sentences. `words::said` gives each as it is now.

## Scripts

What a [script](plugins.md#a-script) hears and draws is on the page for plugins, and why it runs in the closed box in
[decision 23](decisions.md#23-scripts-run-in-the-closed-box-too).

```mermaid
flowchart LR
  STAGE[Stage] -- place, line, beat --> SCRIPTS[Scripts]
  WINDOW[Window] -- song, queue, keys, voice --> SCRIPTS
  SCRIPTS -- things to do --> WINDOW
  SCRIPTS -- events --> T[A thread for each script]
  T -- the last whole picture --> SCRIPTS
  SCRIPTS -- what may be shown --> SHAPES[Shapes]
```

- **`Script`** in `qaraoke-plugins` is one that runs: its thread, what waits to be heard, and its last whole picture. The lock between them is
  only held to move something in or out. Dropping it waits for nothing: the thread sees that at its next look at the clock and ends.
- **`ScriptBox`** has the engine. It gives out steps in portions, and between two of them looks at the time that the thread has worked. After
  that time it writes a 1 into the memory of the engine, which then ends by itself. `CompilationMode::Eager` has to stay, because a
  call that runs out of steps while a function is translated cannot go on.
- **The clock** is `CLOCK_THREAD_CPUTIME_ID`, and `GetThreadTimes` on Windows. That one counts in steps of 16 ms, so a script gets one step
  more there.
- **Wants all memory:** filling 32 MB takes far longer than an answer may, so such a script is late before its memory is full. It is named
  as one that wants all of it when each late answer took at least 1 MB more than ever before.
- **An answer is read once,** with all limits, in `reading.rs`, and trusted after that. A part that stays is the same object in the next picture.
  By that, `Shapes` knows that its texts and paths are still good.
- **`Look`** follows what is seen. For each frame it draws all shapes into `Small`, a picture of 128 x 72 points. The guard gets the light and the saturated
  red of each point, and the brightest points say how dark it has to be behind the texts of the app. When the guard says no, the pictures, the
  moment and the place of the lyrics from before stay together. The time is real time, and there is one guard for the whole app, as for the
  picture that moves.
- **What the guard sees has to be what is drawn.** Otherwise a script could flash where the guard looks at something else. So both take the
  same `Outline` of a shape, `Small` mixes colours in sRGB in the same order as GPUI, and an image is mixed between its pixels as on the graphics card.
  `the_small_picture_of_the_guard_is_the_one_that_is_drawn` compares the two. `Outline` is the one place that cuts a shape at the edge of the screen, puts it
  on whole pixels, and leaves out what is thinner than one. GPUI would make a whole row of a thin line here and nothing there. An image has copies that are each
  half as large, and `Copies::fitting` says to both which one is used, because a pixel of the screen looks at four pixels of an image only.
- **Where the points are, nobody knows.** Each lies somewhere in its place, and `scripts::seed` gives another number for that at each start of the app. With the
  same points on every computer, an image could be black only there. The tests always have the same ones.
- **Many points together** are followed too: the mean light of tiles of 8 x 8 points, and of blocks of 5 x 4 tiles. When lamps take turns, each point is quiet and
  all of them flash. A tile that flashes counts whole, unless its points that flash themselves are enough to say why. The points lie anywhere, so a mean is a
  little rough, and only a tenth of the light of white counts there. So the points that get brighter within a tenth of a second are counted
  as well, in blocks of 44 x 36: `lights_up_again` in `guard.rs` holds a second time within half a second, when as many got darker in between.
- **Texts:** nobody knows where in its box a text has ink. So a point keeps a colour for every choice of the texts on it, there or not, and a flash in one of
  them counts. That is why a third text on the same place is not drawn. A text is cut off at its box. A text that
  changes its letters, or goes more than half a letter farther than when it last counted at a point, may have ink at each of its points now where there was none. So there the darkest and the brightest
  choice count as if both had been seen.
- **One budget for a frame.** The limits of a script are for its answers. What takes time in a frame is what all of them cover together,
  so they share that, and the small picture takes no more than about 92,000 tests of a point for it. When three frames in a row come more than 45 ms
  apart, `Pace` lets them draw half of what they drew. When that does not make the frames a tenth shorter, it tries nothing at all, and stays with that when it takes three tenths of the time away.
  Otherwise it goes back to the last step that helped. After a while it tries more again. In 4K without a graphics card, the darkness behind the lyrics alone takes
  about 45 ms, so it is only drawn where something is dark.
- **`Scripts`** in the app knows which ones are on and what each has heard, and tells it what is new. The window says what happens at the party, whatever screen is there,
  and the stage tells the line and the beat when it asks for a frame. `Plugins` says which ones are on and in which order, see [Adding plugins](#adding-plugins).
- **What a script asks for** comes in the same answer as its picture, is checked in `asks.rs`, and waits in `Script` until `Scripts` takes it. Nothing of it
  calls into the app from the closed box. The box imports nothing, and a list in an answer has an end and can be refused as a whole. What is for the song is dropped
  when another one has begun, in the same lock.
- **The window does it** (`main_window/acts.rs`), with the methods that its keys call, and a song goes into the queue like one from a phone. It knows when somebody pressed a key of each
  kind last, and what each package did in the last minute. That is kept by its SHA-256 while the app runs, so turning a script off and on gives it nothing new.
  What is refused for another reason counts as well, and `many` is told once. Otherwise two answers could go round without an end.
- **For this song only:** `Host` has the key, the speed and the guide melody of a script next to those of the library (`passing`). Somebody who presses a key goes on from what is heard, and only what they
  changed goes into the library.
- **A song that was found** is a number for that script. No path goes into the box.
- **What it remembers** is in the setting `plugin_memory:<id>`, with its maker. It is written two seconds after a change, or at once when the script is turned off or another version comes, and is not in a backup.
  The thread of a script has the last value too and puts it into each `start`, because the next song can be told before the app has taken what was asked at the end of the one before.
  A name that is deleted goes out of all these settings, whoever made the package and whether it is still there. What was said to a file names its package also when our copy is damaged.
- **What guests send** comes through `Scripts::hear_guest`, by the number of a script (`owner`), which is never used again. So a page from before never reaches another script, or the same
  one after it was off. A miss on it does not count in `Worker`, because a guest could stop a script with it, and only 16 wait.
- **The voice** comes from `Score`, which is the one reader of the notes and passes the last one of each batch on. Only scripts with a yes hear it.
- **Another answer to its questions** begins a script anew in the same place, with the same owner. Its last picture stays as a layer until the new one has
  answered, so neither the guard nor anybody else sees an empty stage in between. One that was turned off while the guard holds a picture of it is drawn until
  the guard lets go, because the next picture is compared with that one.
- **`Shapes`** draws, and knows nothing of plugins. GPUI keeps a picture of every letter in every size and never lets go of it, so texts come
  in four sizes between one and twice as large, and no new letter is drawn once they take 64 MB. A path is cut at the edge of the screen,
  because GPUI divides all of it into tiles.

- **One list of words:** `script/words.rs` has every word that a script hears and says, with its limits, and `package/words.rs` the fields of
  `plugin.json` and of a look. The readers take their limits from there. `cargo run -p qaraoke-plugins --example words` writes the types and the tables of the page in
  `plugins/start-here` from it, and tests compare all of them. A new word goes into the list first.
- **Where a mistake is:** the engine gives the stack of an error behind its text, which has the line. An answer that is not taken has none, so
  `lines.rs` looks for the lines with the word and the values of the shape that is wrong, and says nothing when there are more than three.

`cargo run --release -p qaraoke --example scripts` measures the frames of the stage with none, one, three and six scripts.

## Library

`Library` holds the songs, the folders, the queue and all settings in memory, so the interface never
waits for a disk. Two threads work behind it, and one more for each
folder, see [below](#songs-that-come-and-go):

- The **storage thread** owns the database and is its only writer. It also starts the scans, one folder
  at a time, so that each starts from what the last one found.
- The **scan thread** looks at files and reports one at a time. A song can be found as soon as it is
  read, and a long scan does not hold up saving the queue. What the user does is saved before what a scan
  has found, because only the scan can be done again.

The app has one `Host` around the library and the player. It is neither in the library, which knows
nothing about sound, nor in the picker, because the stage, the settings and the break between songs need
it too. It says when a song starts and ends, and what comes next. The window decides what to show.

What is new comes back in order, and the interface takes it in with `update`. When saving fails, for
example on a full disk, the app goes on with what is in memory and says so. What the user did is kept in its order, and goes
first when something is saved again, at the latest with the next look for new songs. What a scan found is not kept, because
the next scan finds it again.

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
- **A single song goes between two files of a scan** (`Between` in `scan.rs`), because a plugin can take seconds for each file of the
  folder. It is not counted in what the scan found. The rest of the scan uses the encodings that came with it.
- **One bad file never stops a scan.** When the reader panics, that file is skipped with the reason
  `panic`, and the scan goes on.
- **A song can need a helper**, which for the app is a [plugin](#songs-that-a-plugin-reads). The library only knows its name.
- Links to folders are not followed, so a scan always ends. `._` files from macOS are ignored.
- When folders of the library lie inside each other, the nearest one around a song looks after it.
- **Taking a folder out** forgets it and its songs, and nothing else: what is kept by path waits until they come
  back. The storage thread does that in one change of the database. `Host` takes the songs out of the queue at once, but not
  the one that is on. A song that is also inside another folder stays.

Search runs on the copy in memory. It compares texts in one form: no upper case, single spaces, nothing
invisible, and one way to write ำ and แ, which can be typed in two. The exact song code goes first, then
titles that start with the text, then the rest by title.

"By title" is the order of a Thai dictionary. For it, each song has a key that no search looks at: `เ แ โ ใ ไ` go behind their
consonant, and the marks from ็ to ๎ are left out. They decide only between titles with the same key.

Every word of the text has to be there. What the title, artist and code of a song do not have can be in its lyrics, and
these songs go last: first the ones with a line that has all of it. `lyric_line` gives the line to show, only for the
songs on the screen.

- **The lyrics are in memory** too, because reading them from the disk for each key would take longer than N-2 allows.
  Their second form, for comparing, is only there when it differs. The reader keeps at most 16 KB for a song.
- **Behind a scan**, the storage thread reads what it knows about the files without the lyrics.
- **In the list**, a song with a line has two rows of the same height, because the list of GPUI can only draw rows that
  are all as high as each other. `Selection` counts songs and knows where these begin.

### Songs that a plugin reads

`reader.rs` is the only way into a song, for the scan and for the player. It asks its own `Plugins`, a list that both share with the
interface, who reads the ending of a file. The one that was turned on last goes first. It gets the file and the ones of
`with` that lie next to it, 4 MB for one and 5 MB for all of them. What it gives back goes into `SongBytes::read`, which also reads
our own files, so there is one set of checks.

- **The fingerprint** of such a song starts with `by ` and the SHA-256 of the plugin. So another version, or another
  plugin for the same ending, makes the next look read the song again, and nothing else. Songs without a plugin have the same
  fingerprint as before.
- **Turning one on or off** changes the list, and `Library::reader_changed` asks for a look at every folder that says nothing.
- **A song that nobody reads now is out of reach**, not gone. The library sees the `by ` in its fingerprint. A database step that empties
  fingerprints has to leave that there. A file that the plugin could not read is out of reach too, and in no list of skipped files
  until it is back. So the same plugin never reads it twice: these files can take the longest.
- **The scan names the plugin** that it wrote into the fingerprint when it asks for the song. When another one has taken
  over in that moment, the reader gives `Cancelled`, the song stays as it is, and the look that comes next reads it.
- **Every read has a flag that ends it.** The plugin keeps those of its reads and sets them when it is turned off, and when the app
  ends. `Wanted` sets the one of the player when somebody chooses another song. A plugin can take 20 seconds,
  and some of these would hold up every other song.
- **The list is locked only to look something up**, never while a plugin works. So the interface does not wait for one.
- **In the queue**, a song whose plugin is off keeps its place, as one on a drive that is away does.
- **A `.mid` that belongs to a song of a plugin** is not listed as an NCN song without its words.
- **The app keeps a copy** as `plugins/<SHA-256>.wasm` in the application data folder, and the setting `readers` has those that are
  on, in their order. They are turned on after the library opens and before its first scan. A copy that is gone or has other content is
  not turned on, and stays in the setting. The setting is not in a backup.
- **What a plugin says** about a file is kept as the reason `plugin-says:` with the text, on one line and without what nobody sees or
  what turns the direction of the text. A song that our own readers refuse is the fault of the plugin and not of the file, and the
  reason says so. The log gets only the kind of the failure, once for each kind while the plugin is on.

### Adding plugins

`Plugins` in `plugins.rs` adds and removes all kinds, and `plugins_page.rs` shows them. `Scripts` runs the scripts, and `Host` the readers,
because the library needs them before its first scan.

- **The folder with the copies is the list** of what was added (`plugins/added.rs`). No other list could say something else after the
  app was ended by force. A copy with other content is listed as damaged, and can only be turned off and removed.
- **An `Offer`** holds the bytes that were read and checked. A yes takes these, whatever is in the file by then, and nothing is written
  before it. The new version is kept and on before the old copy goes.
- **What is on** is in two settings: `look` has the SHA-256 of one package, and `scripts` a list of `<SHA-256>:<place>` in the order in which they were
  turned on. A package with both can have only one of them on, when the other went for another package. `ChosenScripts` (`plugins/chosen.rs`) is the only
  place that says who goes: one has the stage, one the background, and four lie on top. It needs no files, so it is the same while all are off.
  Neither setting is in a backup. What has no copy any more is taken out of them once the folder was read. When it cannot be read, nothing is.
- **One after the other** (`plugins/orders.rs`): what is turned on waits in a row, is read in the background, and is written into the settings only when all
  of it fits. Showing what the settings have already changes nothing in them. A yes waits there too until the folder was read, because only that says which
  versions have to go.
- **What somebody allowed** is in the setting `plugin:<id>`, with the answers and the SHA-256 of the file that they said yes to
  and its maker (`plugins/consent.rs`). What was taken back stays there, also when a version does not ask for it. A package with the
  same `id` from another maker gets nothing of it. It is written before the look is on. Another file with the same `id` may use nothing and is offered again before it can be turned on. The setting
  is not in a backup. It has the number of the question too: a yes from before the question said what a script hears and does lets none run. What this
  version cannot give (`Plugins::gives`) is not written down as a yes. A file that wants something which was never answered is not accepted, so the version that
  can give it asks.
- **All off** is the setting `plugins`. After an end that was not normal, `Host` starts as if it were set, for this run only. What is on is
  not touched by either.
- **`Host::follow_readers`** is the one place that says which readers run: none while all are off, or those in the setting. What has to
  stop does so at once, the rest is translated in the background, and then the setting is asked again. A copy that cannot be read is
  not tried again until somebody turns it on.
- **A reader that reaches a limit** on five files in a row gets no more questions from the scan. These files stay as they are, with no
  fingerprint, so the next look after it was turned on again reads them.
- **Without free memory on the computer** a plugin only hears that it got none. `Limits` remembers why, and the file is tried again at
  the next scan.

### While somebody makes a package

`making.rs` has what `--try`, `--check` and `--pack` do. All three read the folder with `Made`, which packs it in memory and reads that like a
file from somebody else, so nothing fits here that does not fit there.

- **`Trying`** looks at the names, sizes and times in the folder five times a second and takes a change when two looks see the same.
  `try_out` runs the new script in the background with all that the one before has heard, and only what passes that goes on, through
  `Order::Try`. It is the way of every package, without the question. What was tried before goes, also with another `id`.
- **The library** of `--try` is the folder `try` beside the usual one. There is no log, so neither of the two takes an end of the other one
  for a crash, and no update.
- **`Scripts::past`** has the starts and the scores of the evening, only while somebody makes a package. `Script::start_after` lets a new script hear them
  before anything else, and nobody sees what it answers. A name that somebody deletes goes out of them too.
- **The old script stays as a picture** (`On::old`) until the new one has answered, with its own images, because a picture names them by
  their number. The guard against flashes sees both like any two pictures.
- **`script::check`** runs a script with `Running`, the same step that its thread in the app takes, and the pictures go through three `Look`s with other
  points, because the app takes other ones at each start.

### Favourites and history

Both are kept by path and apart from the scan, like the settings of a song. So a song that is away, or whose folder was
taken out of the library, finds its places again when it comes back.

- **In memory** there is the set of favourites, and for each song how often it was sung and the id of its last entry. So a
  key press never goes through the history, however long that is.
- **The order is by id** and not by time, because somebody may put the clock back.
- **The player says when a song counts**, once, at the moment when more than half of its seconds were heard, or at its
  end. It does not wait until the song is left, so a skip, a lost speaker or a crash after that loses nothing. It
  looks four times a second which second of the song is heard, so jumps need no code of their own.

### Backup

`Kept` is everything that a scan cannot find again, without the queue and the folders. `Backup` is that in a file: JSON, so that
it opens in any editor, with some lines for people first and a format number.

- **A song is known by its digest**, the SHA-256 of its files. A scan takes it when it reads a song, also one it cannot
  read, because the encoding that helps may come from a backup. It is kept by path for as long as the song is here or
  something is kept for it. So a backup needs no drive. A song that was never read since version 8 of the database goes by its path.
- **A song that is not here yet** has everything under `digest:<digest>` in place of a path, in the same tables. When a scan
  finds it, all of that moves to its path before the song can be seen, and it is read again when an encoding came along.
  The song and the move are saved together. When that is refused, the next scan finds both again.
- **The library is closed while a backup goes in**, and only while no song is on or on its way. One transaction puts both
  together, and the library opens as at the start. So the ids of the history can be given anew, and nothing changes in
  between. It is refused while a change is not on the disk, because closing would lose it. `Host` keeps the queue
  meanwhile and gives it back, because phones know its entries by their ids. It keeps the settings too, with the changes that
  are made in that moment: the page for words can be open, and saves each tap as a setting.
- **What is here wins.** `Kept::put_together` is a pure function. Two entries of the history are one when they have the same
  song and second, so a file can go in twice. The song is the one that other computers know the entry by, which is in the
  backup as `known_as`, and then the one in the file now. The two histories come together by time, each in its own order.
- **Settings of songs keep their origin** (`Origin`) when they are here, and the ones out of a backup are from before. Otherwise
  a backup would make old settings new for [other computers](#other-computers).
- **Settings of the app** go through `goes_along` in both directions. A speaker or the path of a file means nothing on
  another computer, and a made-up file must not set one. Neither must it turn off the updates, so these are not in it.
- **Songs made here** have a mark, `Library::mark_made_here`, and only their files are in a backup. They go into the folder of
  the demo song, never over a file, and are read once as a check. One that does not open is left out when the backup is
  made, so that it does not spoil the rest.
- **A file is untrusted input.** At most 100 MB are read, and all of it is checked before anything changes. Paths and values
  have a longest length, and so have the paths of the whole history together, because a small file can name one long path
  many times. A backup is checked in the same way before it is written, and so is everything together before a file goes in:
  otherwise no later backup would work.
- **A score goes along** only next to a name, and only to an entry with the same name.
- **A damaged database is not replaced here.** That is an error, and opening the library after it replaces the database and
  says so.

### Other computers

[Two computers](sync.md) says what the folder does and why. The code is in `sync.rs` of the library and the folder `sync` beside it.

- **`Shared` is what one computer knows.** `join` brings two of them together, in any order and any number of times with the same end. It
  has no file and no clock in it, and a test goes through every order of a few steps on three computers.
- **`Member`** is this computer: the folder, its id, the notices it has seen, and `Shared` as it was after the last look. It is one row
  in the database, and is not there without a folder.
- **What was added** is found by `note`, which compares the database with that row, but for a new favourite: that is put into the row
  when somebody marks it or brings back a backup that has it. **What was taken away** is put into the row in the
  transaction of the change itself, by `share` in `store.rs`. Nothing else ever takes anything away.
- **One job of the storage thread** does all of it in one transaction while the library is open: note, join, and `put_into`, which gives
  what the database should have. Only the difference is saved, and not at all when something else is refused by the disk.
- **The interface gets the new state** as `CameIn`, with the number of changes that are in it. When it has made more, they are
  still on their way, and it asks again. The answer waits until everything is saved: without a song that the disk refused, its
  number would be given to the next one. A history that is cleared in that moment keeps the entries that only just came in,
  because nobody saw them.
- **`Host` looks at the folder** when the library opens, on a thread of its own, and hands in what it found once no song is on. The own
  file is written after that, and again when the library closes. The end waits for what the user did to be saved, and then at most 5
  seconds for the file. What a look found and could not go in yet is left for the next start. Both ways to end the app go there:
  the last window, and quitting.
- **Files are read at once and opened one after the other.** One that never comes holds up none of the others, and the room for all of
  them together has a limit.
- **Whatever asks the folder gives up** after `PATIENCE`, through `in_time`, which leaves the work to a thread of its own. Each folder has
  its own lock for changes, so one that hangs holds up no other. In one folder there is a single change at a time, and a
  computer that left is noted there, so a write that comes late brings nothing back.
- **The files that were good before are read and opened first.** `Member` keeps their numbers in the column `good`, the oldest in
  front, and `Library::good_files` gives them to the next look. A small file can always be read, and only larger ones share the room.
- **Names** are texts in the database and ids in `Shared`. Two ids whose names differ only in case, spaces or signs that nobody can see
  are one name here. A name that is deleted elsewhere leaves the queue too, or the next song would bring it back. For the
  same reason the queue takes the way to write a name that stays. Both happen to the saved queue in the same transaction,
  because the app may end before the interface knows. One from an older version in which nobody sees anything stays
  on its computer and is not shared, and it is left out of a file that has it.
- **An entry of the history keeps its song** in the column `song` once it was shared, and from the moment when a scan finds another
  file at its path, whether a folder is shared or not. By the digest of the file alone the entry would be a new one, and the
  old one would come back beside it.
- **`Entry::edits`** says what the file of a song became. `note_edits` adds to it after the others came in. Whether the file was
  edited or only moved, `Moves` tells by the known edit that was at the path at the last look, or else by the song. `Places` shows
  an entry at the song itself or at the last edit that is here, also one that was at another file until now. It looks for each song
  once, and not for each entry: a made-up file can have very many of both.
- **Settings of a song say where they are from,** in the columns `song` and `is_from_before`. `Origin::Chosen` is what somebody
  chose since the last look, and gets a new write. `Origin::SharedFor` has the song that they were shared for: when the file has
  another one now, they only moved along, with the write of before. `Moves` tells that from a file that only got another name, by
  the table `last_look`: which song was at which path at the last look. `Origin::FromBefore` gives way to all others. When a scan
  finds a song that settings wait for, `gives_way` in `store.rs` goes by the writes too. It cannot know yet whether the song of
  before comes under another name in the same scan, so the next look has the last word.
- **A favourite is a path and the song for which it was marked,** in the column `song` of `favourites`. `mark_favourite` puts a new one
  into `Shared` in the transaction that saves it. A mark at a file with another song by now is then the one of the song before, and
  `note_favourites` shares the song of now only when `Moves` calls it an edit. A look that knows all files makes each mark the one of
  the song that is there (`save_marked`). When a scan finds an edit at a name that the song got since the last look, `bring_mark` puts
  its mark there, so that the look sees both. `last_look` cannot say it, because songs that came since then are not in it, and a row for
  these would hide from `Moves` that they moved. Without a folder nobody reads the column.
- **An edited song becomes a favourite with `Write::along_to`,** which makes a write from the one of the song before. Each computer
  that sees the same edit makes the same write. When it is in `seen` already and the song is no favourite, somebody took that away.
  No computer has the number 0 that these have, so none takes them for its own. At most 50 go along, because a made-up file can have
  very many.
- **`Member::look_alone`** is a look at nothing, on a copy that is thrown away. `Keeper` uses what it gives for a backup, and saves it
  in the transaction that ends the sharing. `Files::is_last` says that nobody looks after it, so nothing waits.
- **A file that cannot be read** gets a fingerprint with `UNREAD` at its end, so that every scan tries again. `last_look` has the
  fingerprint of each song. When the sizes and times in both are the same, `Files::unread` has the song, and `Moves` takes it for one
  that moved. As long as that is so, `last_look` keeps the song under its `waiting_path`, because it is at no path that is known.
  The table `last_unread` has the files that could not be read at the last look. One that looks the same since then is an old copy
  and says nothing, but for a song that is under its `waiting_path` and a file with `is_awaited`. A song that can be read
  somewhere waits no more.
- **A look in the middle of a scan** sees some files as they are and others as they were. `Keeper::is_partial` says so: a folder is being
  scanned or waits for that, was not scanned since the start, or has files that are still written to. Then, and for files out of
  reach, nothing counts as an edit. Settings and the favourite of the song of before stay at the path as they are, and `last_look` stays too, so the first
  look after the scan decides it with all that is needed.
- **`Shared::take_in` takes a file whole or not at all.** Other computers can fill at most five sixths of the limits, and one file at most
  three quarters of what is left of that. So a change here always has room, and so has the next file. Only hints may be left out:
  they never fill more than half, and a file that is too much with them comes in without.
- **A file that has to go is remembered** in `left_behind`, in the transaction that ends the sharing, until `SyncLeft::remove` worked
  or somebody gives up on it. In a folder without any file of ours, `remove` is an error.
- **Two copies of one file** are one song: a favourite goes when no copy is one, and settings go to every copy that has some. A file
  that was edited is another song, as in a backup, but for its entries in the history, its settings and whether it is a favourite. The old one
  stays a favourite too, and what else it had waits for it.

### The last night

`Night` has the entries of the history since the last six hours without a song. It is in memory, and at the start only
the end of the history is read for it.

- **How long a song was sung** is known when it leaves the stage, and it is in the history already by then. So the player
  says how much was heard when the song counts and again when it is gone, and the second time only changes the entry. One
  that was cleared in between does not come back. When the app ends in the middle of a song, `Host` does this itself.
- **The page is a drawing.** `summary/card.rs` makes one SVG, and GPUI turns it into the page and into the file. The
  elements of GPUI cannot be drawn into a file in a release, and two layouts would not stay the same. Titles and
  names are escaped, and cut between letters.
- **A picture whose place was chosen is saved before the app ends.** It is drawn and written in the background, and the end
  of the app waits for that, up to ten seconds. Only a disk that does not answer takes longer. The file gets its name
  last, so also then there is no half picture under it, but `<name>.qaraoke` may stay beside it.

### Singers

`Queue` has who sings each song, the name for the next songs, and whether singers take turns. It is saved as a whole.

- **Turns are the order of the queue** and not another view of it. After each change, `take_turns` gives every place to the
  first song of the singer whose last turn is the longest ago. Who sang last counts too, so that nobody sings twice
  while another one waits. Doing it again changes nothing, and neither does the next song when it starts: a test goes
  through every small queue.
- **Songs that keep their place** were moved by hand, or started. So the song that was cut off is still the first one after a
  crash. A song that cannot be reached keeps its place until another one starts, and is no turn for its singer.
- **Names** are kept with the time of their last use. The one that is typed takes the spelling that is there already.
- **Every name goes through `tidy`** in `singers.rs`, whether it is typed or comes from a phone, a backup or another computer. Signs
  that nobody can see go first, and so does the one for the colour of a picture when a word starts with it. Then every line
  break and space becomes one space, and then it is cut at 100 letters, where a
  letter goes with all of its marks. In another order, hidden signs alone could fill the 100. `known_as` is the form in which two names are compared. The phones have
  the same list of signs in `wish.rs`, because that crate shares nothing with the library.
- **A deleted name is gone from the file**, because SQLite overwrites what is deleted. A damaged database that was moved
  aside is not touched, so it still has its names.
- While somebody types a name, the picker has a second `SearchBox` with the same focus, and the window has other keys. The names
  are rows of the queue, so a row is not always the place of a song: `queue_row_at` knows which it is.

### What to sing

`Never` has the songs without an entry in the history, and `LongAgo` those whose last entry is 30 days old or more. Their
order is a number made from the path and the day of the user. So nothing has to be kept for it, it is the same after a
restart, and a new song leaves the others in their places. The app hands in the time, because the library has no clock.

`Library::suggestion` goes through both lists in turns, without the songs that are away. The number is the minute of the
clock. The idle screen keeps the song until the next minute, whatever a scan finds, so that Enter sings the one that
people read. `Library::puzzle` takes the same turns through the songs with a line to guess them by, and a song that comes
again has its next line. Every key makes the idle screen go before the key does anything, so the window remembers the
song for this one key.

Nothing is kept for the songs to guess: the lines are looked at when a song is chosen, once a minute, by the thread that
draws. So a list with more than 50 songs is not looked through. The search starts at the song whose turn it is, which is
nearly always enough, and looks at 50 of them at most, spread over the whole list. After that there is only the offer until the
next minute.

### Songs that come and go

The app calls `Library::look` every 3 seconds. The timer is in the app, because its tests have a fake clock there.

- **A look lists the names** and opens no file. It reads size and change time only of files that are new or
  still change, and of all files once a minute, because that takes several times as long. We do not ask the
  system to tell about changes: each has its own way, not every drive can do it, and the package for it has
  a license that is not in `deny.toml`.
- **It only asks for a scan**, the same as at the start, but one that says nothing. Something that is gone, or a
  folder that can or cannot be listed again, asks at once. A new or changed file asks when two looks at
  least 2 seconds apart found it the same.
- **A scan leaves a file alone that still changes.** A new song is not there yet, and a known one stays as it
  was. It knows these files from the looks.
- **The scan at the start,** the first one of a folder and `Look again` can meet files that no look has seen yet. They do not
  wait for one, so that the songs can be sung at once: each is told as soon as it is read. Only the files that cannot
  be read are kept back, also those of known songs. When all others are done, the scan waits 2 seconds and takes their
  fingerprints once more. When one is the same, the scan tells what it found: a damaged file is counted and listed with its
  reason. Another one is still written to, so the scan says nothing about it. While a scan waits, single songs are still
  read, and it ends when its folder is taken out. In the tests that time passes at once.
- **The next look gets the files that a scan left** and reads every size. It asks for a scan when one of them looks settled,
  even if nothing changed since the look before: the copy may have ended while the scan waited, and of a link a look
  sees only the link. The first look at a folder asks for a scan in any case.
- **A copy can look finished when it is not:** one that stands still for more than 2 seconds, or one on Windows, which can give
  a file its full size at once and the final time at the end, and may lock it until then. Such a file is listed as
  damaged until a look sees that it changed.
- **A look also says when a folder went away or came back**, and the settings show it.
- **Each folder has a thread that looks**, with one look at a time, because a network drive can hold it for
  minutes.
- **A slow drive rests** for four times as long as the last look at it took, unless a file in it still changes.
  When the window comes to the front, the look goes there too and reads every size.

## Demo song

The song that comes with the app has no file in Git or in the bundle. `demo/song.rs` has its tune, words,
chords and beats, and is the source from which the app makes the `.kar` file, the same bytes each time.

An empty library offers it. Choosing it writes the file to `Songs` in the application data folder and adds that
folder to the library. From there on it is a song like any other, so nothing else in the app knows about
it. Whoever only adds their own folder never gets it. A file that is there is left alone, because people save their own songs in
the same folder. Only one that was cut off while it was written is made again.

## Storage

One SQLite database, `library.db` in the user's application data folder, holds the song index, settings,
per-song settings, the queue, the names of singers, the favourites and the history, with the time and the singer of each entry and
how much of the song was heard. It also has the digests of the songs and which ones were made here. The index has the lyrics too. Songs are known by their path everywhere, so the index can always be
rebuilt from the folders, and what the user chose for a song waits until it comes back.

- Schema changes are numbered and run at start. When a reader understands more than before, or refuses more, a schema
  change empties the fingerprints, and the next scan reads those files again: every song, or only the files for
  which something can change, such as the ones that were skipped or the NCN songs.
- One Qaraoke at a time can have the database open. A kill loses nothing that was saved. When the power
  fails, the last changes may be lost.
- Settings cannot be rebuilt, so a damaged database is moved aside with its log, never deleted. The app
  hears its new name. Damaged means that SQLite says so, or that a table or column is missing. Every
  other error, such as a database that is in use or comes from a newer version, leaves it where it is.
- The first entry of the queue is the song on the stage. That makes it first after a crash. A song goes
  there when it has started and not when it was chosen, so one that does not open changes nothing.
- When the next song does not open, the one behind it is tried. A broken song leaves the queue. One that
  cannot be reached keeps its place.

## Updates

`Updater` decides when: once the library is open and the setting allows it, every 24 hours after that, and at the end of
the app. `Installed` is the app as Velopack installed it, and does the work, in the background. For an app that
Velopack did not install, or that is in a place where it cannot be replaced, there is none, and nothing goes over the network.
`NoUpdates` says why, and the settings show it. It names Applications only when an app there could be replaced.

1. It reads `releases.<channel>.json` of the latest release at GitHub. The address and the head of the request say
   nothing about the computer or the version. Nothing else is asked, unless the list has a newer version.
2. That one is loaded into a `.partial` file, which gets its name when size and SHA-256 are the ones in the list. What
   is there from the last time is checked in the same way.
3. On macOS, the app in the package has to be whole, from the same team, and of the version in the list. The
   updater then gets a package that is made from what was checked. It reads packages in its own way, so another one could show
   it something else. In a package of Velopack every link is a file, so the links are made again before the check.
4. When the app ends, it starts the updater of Velopack, which waits for that and then replaces the app.

- **Nothing replaces an app that is open.** It holds the lock of Velopack from its start until its process is gone. A second
  Qaraoke does not get the lock, so it neither looks nor installs. Without this, its end would end the first one on
  Windows, where the updater closes every program in its folder.
- **Opened again at once:** the file `installing` says that an updater was started. When there is one and the lock is taken, the
  app waits before it opens a window or its library, and then starts again as the new version. On Windows the updater may
  close it in that time, and it has to be opened once more.
- **What goes wrong** is only in the log, as its kind. This version stays, and the next look tries again.
- **On Linux** the app is one file. The start program of the AppImage says which one in `APPIMAGE`, and hands that to every
  program that the app starts. So it only counts when this program came out of that file, or an update could replace an editor
  whose terminal started Qaraoke. The program that runs is inside the old file, so what starts again is the file.
- **When Windows shuts down**, nothing is installed. The updater moves two folders there, one after the other, and would leave no
  app when it is ended between them. On macOS the two apps change places in one step. On Linux one file takes the place of the
  other, which is one step on the same drive, and on another drive the app does not update itself.
- **To try it**, `--updates FOLDER` takes a folder in the place of GitHub, with the same checks.

The version that ran last is a setting. When it is another one, the picker says once what is new.

## Log and problem files

They are plain text in the place the system has for logs: `~/Library/Logs/Qaraoke` on macOS and
`%LOCALAPPDATA%\Qaraoke\logs` on Windows, and `~/.local/state/Qaraoke` on Linux. SRS D-1 to D-5 say what goes in.

| File | Holds |
|---|---|
| `qaraoke.log` | The start with the version and the system, when a speaker opens, with the frames in its buffers, or is lost, when an update is ready, what else did not work, panics, and the end. Times are in UTC |
| `qaraoke.old.log` | The part before that. Each of the two has at most 2.4 MB, and a full one replaces the old one |
| `problem-<time>-<code>.txt` | One panic. The newest 20 stay |
| `qaraoke.running` | When this run began. It is there, and locked, while the app runs |

- Only our own crates write to the log. What a dependency logs can hold a path or a text. The app hands in a
  `log::Event`, which has no text in it, so an error is logged as its kind and never with its message. No
  song is logged so far, and no search or line of lyrics.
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
- Somebody can delete the log in the settings, with its older part and the problem files. The log thread does that,
  so there is still one writer, and begins the new log with the version and the system. `qaraoke.running` stays.

### A report

`report.rs` makes everything that leaves the app, from four things: the version, the system, the problem code and how many
plugins were on.
The page shows the same text that is in the email, in the QR code and on the clipboard. The app opens a `mailto:` link or
the form on GitHub with the system, and the mail program or the browser does the rest.

- **Which problem:** the newest problem file of this run, or of the last run when that one did not end normally. An
  older one is about something else. The first three things come from that file, so a crash before an update is
  reported with the version that had it. A value that does not look like ours is not used, because it goes into links.
- **Told once:** the setting `told_problems` keeps the last 20 codes that the line at the start was about. An end
  without a code, such as a power cut, is told once, because the next start finds no `qaraoke.running` from it.
- **Links:** GitHub refuses a link of about 8,000 characters, and one that sets labels from people who may not. So the
  link only fills in fields of `problem.yml`. A test compares their names with the file.
- **QR code:** by `qrcodegen`, which needs nothing else. A Thai letter takes nine characters in a link, so the text around
  the three things stays short, and the squares stay large enough for a phone. A test reads the drawn code.

## Remote

`Remote` is the server for phones, from its start until it is dropped. [Phones on the home network](remote.md) has what
they can ask, the limits, and who could do harm.

- **The threads of the server refuse, and the app grants.** What is allowed arrives as an `Ask`. The app takes it to the
  thread that has the library and answers it there with its `Party`, which has the queue and what plugins want on phones. So the library
  keeps one owner, and no lock is held while a phone is slow.
- **A search is an `Ask` of its own kind.** In a library of 10,000 songs it can take longer than a frame of the lyrics, so it
  runs in the background, one after the other, on the copy that `Library::songs` gives. That is a reference to the sorted
  list, which a change replaces and never touches. `Guests` is locked only when the songs are there, to give them their numbers.
- **A song and its guest go together.** `Guests` is only used inside of an answer, so a phone that goes away in the middle never
  leaves a song that nobody can take back. An `Ask` whose phone stopped waiting does nothing, because the guest
  may have asked again.
- **A new code** takes the place of the old one while the server goes on, with new `Guests` and new limits. Every request
  belongs to the code that it came with, so one that waits for the app at that moment does nothing. The port stays, because a
  phone keeps the name of its guest for it.
- **Turning it off** takes `Guests` away first. An `Ask` that waits for the app then does nothing either. The drop waits only for
  the thread that takes connections, which looks every 25 milliseconds, and never for a phone or for the app.
- **`Phones` is the switch.** It owns the `Remote`, and neither the host nor the window does: the host has the songs and
  knows nothing of a network, and the settings, the idle screen and the break all look at the same code. It starts the server,
  closes the port and looks at the network in the background, because each can take longer than a frame. A start waits
  until the last port is closed, and one that is not wanted any more is closed as soon as it is there.
- **The first song of a guest** starts by itself when nobody sings and nothing waits that can be sung. The host only says that it
  waits, and the window decides, because only the window knows whether somebody is there. Its stage opens when nobody touched the
  computer for 10 seconds or since then, because the same keys do something else there. After 15 minutes without a touch and
  a song, it waits for an Enter on the idle screen.
- **The home network** is one of a real adapter, never just the one with the way out. On Windows, `GetIfEntry2` says
  whether an adapter is hardware for Wi-Fi or a cable: `if-addrs` knows only two kinds of VPN there, and most look like a cable.
- **The page** is made in [`phone`](../phone/README.md) and lies finished in the crate, as `page.html.gz`. The server hands it
  out by itself. Whoever has the code gets it, also when there are too many phones: the page can say so.
- **The page follows the queue and never its own guess.** After each change the server sends the whole queue. When the answer to
  a new song is lost, the next look at the queue says whether it is there, so nobody adds it twice.
- **Buttons and messages** of plugins are `Panel` and `Message` here, because the crate knows nothing of plugins. `Phones` asks `Scripts` for the panels at the
  moment of each request and keeps no copy. So what is off is off for the next request, whatever a page still shows. `Guests` looks whether a panel takes
  the message, and counts only what was handed over.
- **The page drops panels by itself,** 4.5 seconds after it began to ask for the last queue that came, and at once in trouble. Looking every 3 seconds alone would not do: a look
  can be slow or refused, and none goes out while a song is on its way. A message goes past the row of songs, and only once.
- **`Library::add_for`** adds a song for a guest. The name of a guest must not become the one for the songs that somebody
  adds at the computer next.

## Tests

| What | How |
|---|---|
| Readers | Small files made in the test, plus random and cut-off input |
| Player | Render to memory without a device; compare events and timing, not audio bytes |
| Library | Made-up songs in a folder of the test, and a second process that is killed |
| The note of a voice | Voices, noise and music made in the test, and the share of right notes. Never a recording of a person |
| Remote | Real connections on the same computer, plus random and damaged requests. The limits on a fake clock |
| Page on the phone | Its rules on a fake clock. In Chrome and WebKit of today and of 2020, against the real server |
| Clock, breaks, countdown | A fake clock |
| Thai text | A picture or the glyph positions of words such as ที่ น้ำ ผู้ ปิ่น เก็บ ก๋วยเตี๋ยว |
| Problem files | A second process that panics on purpose, with a song title and lyrics that must not appear in any file |
| Long play | Two hours in real time before each release, counting dropouts: see below. Two minutes of it on a fake clock with every change |

### Two hours of karaoke

`cargo run --release -p qaraoke --example long_play` plays made-up songs with the real `Host`, `Player` and
speaker. It changes key, speed and guide melody, jumps, skips, pauses, and takes the speaker away and gives it
back. It also copies 1,000 songs into the folder and takes them away again, and each time they have to be
found or gone within 10 seconds. A seed decides when, so that a run can be done again. The report is
`target/long-play.txt` and ends with yes or no. A report without its last line is from a run that crashed.
With `--microphone NAME` it listens to that one too, and the report says for how much of the songs it was open.

- **`--speaker NAME`** opens only that speaker, whatever the system uses. Without one of that name, the run does
  not start. When it goes away during the run, that is an error, and no other one opens. The report names
  each speaker that opens, with the frames in its buffers.
- **`--launches no`** opens no window at the start, so a run can go on beside other work. The report says that
  launches were not measured, and that is no failure.
- **Ctrl + C** ends the run early and lets go of the speaker first. The report has no result then. The app that is started for
  the measuring gets half a minute to do the same, and is killed only after that.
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
- **Launch** has two times: until the picker is drawn with its songs, and until the speaker is open. N-1 is about
  the first. In a first start after a while the second is some seconds longer on macOS, because the system has
  stopped its service for audio components and looks for all of them again.
- Launch, search and memory are measured before the run with 10,000 songs, and the search also
  while 1,000 more come in. The window is only open for the launches, so the screen has to be on, and may be locked
  when the songs play. The numbers are from a build with the test code of GPUI, as all examples are.

## Packaging

The app is a bundle on macOS and a folder on Windows and Linux, and Velopack makes packages from all three. The SoundFont is not
in Git: a script downloads it from a fixed commit, checks its SHA-256, and puts it in the app.

| | macOS | Windows | Linux |
|---|---|---|---|
| Makes the app | `packaging/macos/build.sh` | `packaging/windows/build.sh` | `packaging/linux/build.sh` |
| Makes the packages, called by it | `packaging/macos/pack.sh` | `packaging/windows/pack.sh` | `packaging/linux/pack.sh` |
| What people download | A zip with `Qaraoke.app` | A setup for one person, without an administrator | An AppImage |
| Where it goes | Where people put it | `%LOCALAPPDATA%\dev.fourbite.qaraoke` | Where people put it |
| SoundFont and licenses | `Contents/Resources` | Next to the program | Next to the program, in the AppImage |

The font is inside the program, and on Windows the icon and the C runtime are too.

- **Updates:** Velopack puts its updater into the app. It replaces the whole app, and never touches the library,
  which is somewhere else. `packaging/try-update.sh` shows that with the real app on every system. [Updates](#updates) says what the app
  does.
- **When the setup calls:** on Windows, Velopack starts the app with `--veloapp-install` and three others like it,
  and warns people when that fails. The app ends at once and opens nothing. Before it is removed, it deletes its
  logs, so that only songs and settings stay.
- **Tried on Windows 11:** `packaging/windows/try-setup.ps1` installs the app in CI, opens it from the start menu,
  presses keys with a Thai layout, turns the speaker off and on, and removes the app again. For Thai it writes the
  language into the closed library, and it fails when the settings look the same as in English. Its pictures of
  each screen are in the run. The machine has an ARM processor and cannot sleep, so a person tries a PC and sleep.
  ![On Windows 11: the first start, a lost speaker, a search in Thai and the settings](images/windows.png)
- **Tried on Ubuntu and Fedora:** `packaging/linux/try.sh` runs in clean containers of both in CI. It first gives them only
  what every desktop has and looks for missing libraries. Then it opens the AppImage on X11 and on Wayland, presses keys
  with a Thai layout, measures the window before and after full screen, and takes the speaker of a real PipeWire away three times, and once the chosen microphone while another one is there. It also brings each of them back at once. On X11 it also plays through ALSA with no
  sound server in sight. The display is a virtual one, there is no sound card, and Weston stands in for GNOME, so a person
  tries a real desktop.
  ![On Fedora: the first start, the stage, a search in Thai and the settings](images/linux.png)
- **Which SoundFont plays:** the file after `--sound-font`, then the one that worked last, then the one in the
  app. When the one from last time does not open, the one in the app takes its place, and the choice is
  kept for the next start. A bad file after `--sound-font` is told and not replaced. The path in the app is
  never remembered, because people move apps.
- **Signing:** the hardened runtime is always on, with one entitlement: the sound of a microphone. The question of macOS
  has its reason from `Info.plist`, and from `InfoPlist.strings` in Thai and English. Without a certificate the app
  gets an ad hoc signature, because macOS calls a downloaded app without any signature damaged. `pack.sh` signs,
  because the updater of Velopack goes in first. There is no certificate for Windows yet.
- **Licenses:** `cargo-about` collects the text for each Rust package in the app. It stops the build when a
  license is not in `packaging/licenses/about.toml`, which has the same list as `deny.toml`.
  The ones of Velopack are in `packaging/licenses/Velopack.txt`, made with the same tool from its source.
- Our code and the packages leave no folder names of the computer that built them in the program. The shaders
  of GPUI do: they keep the place of `target`, and GPUI has no setting for that. So a release is built in a
  folder that names nobody.

[Release](release.md) has the steps from a tag to the download.
