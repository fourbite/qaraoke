# Decisions

Newest last. To change one, add a new entry that names the old one.

## 1. Rust and GPUI, on a fixed commit

2026-12-26. The whole app is Rust, with GPUI for the interface: it draws on the graphics card and runs
on macOS, Windows and Linux.

GPUI is not at 1.0, and version 0.3.0 places raised marks wrongly on macOS, which affects Thai. The
fix ([gpui#1002](https://github.com/zed-industries/gpui/pull/1002)) landed on 2026-12-25 and is not in
a release. So we depend on Git commit `9b5c8f975d1888f4d4c343af726f7a463d027bba` or a later one that
passes our Thai text test, and never on a branch. Move back to a released version when one has the fix.

## 2. RustySynth for sound, our own player around it

2026-12-26. RustySynth is pure Rust under the MIT license and plays SoundFonts. Its own sequencer can
change speed but not key, cannot seek and gives no lyrics, so we use only the synthesizer.

## 3. GeneralUser GS as the bundled SoundFont

2026-12-26. It is about 32 MB, covers General MIDI, and its license allows use in software projects.
Its author notes that the origin of some samples is not certain, so the SoundFont stays a separate,
replaceable file and its license ships with the app. If a problem appears, we can change it without
touching the app.

## 4. Songs and copyright

2026-12-26. Qaraoke ships only songs that anyone may share: old enough to be free of copyright, and
arranged by us. It never bundles, links to or downloads other songs, and issues and pull requests with
such songs are removed. The first demo song is "Auld Lang Syne", a traditional tune with words by
Robert Burns (1788). Thai words for it are added only after their rights are checked. Since 2026-12-29 the web page plays
"สามัคคีชุมนุม" to the same tune. Its words are by M.R. Pia Malakul, who died in 1917, so they are free of copyright. The app
does not have them.

## 5. No update feature in 0.1

2026-12-26. Updates need a signed app, and signing is not ready. 0.2 adds them with
[Velopack](https://github.com/velopack/velopack), which can read GitHub Releases, so no server is
needed.

## 6. Apache-2.0

2026-12-26. The same license as GPUI. It allows free use and includes a patent grant.

## 7. No statistics, and people send their own reports

2026-12-26. Qaraoke is an offline app, and saying that nothing leaves the computer is only worth
something when it is true without exceptions. So there are no usage statistics and no automatic crash
reports. The log and the problem files stay on the computer, and a person who wants help sends a report
by email or on GitHub after reading it. Email matters because most people who sing have no GitHub
account.

The number of downloads for each release and the visitors of the repository, which GitHub counts, are
enough to see interest. Sending crash reports automatically can be looked at again after 1.0, and only
as something people turn on themselves.

## 8. Tests that draw take turns

2026-12-27. On Windows, the app's tests now and then ended with an access violation
(`0xc0000005`). The fault is in GPUI, at the commit of decision 1, and only in debug builds. When a renderer closes, it
asks the debug layer of Direct3D to list all live objects (`report_live_objects` in
`gpui_renderer_d3d11`). That list covers the whole process, so it crashes when another thread is opening
or closing a renderer at that moment.

The app's tests, repeated on a GitHub runner with 4 cores:

| Renderers | Runs | Crashes |
|---|---|---|
| One at a time in each process, 1 or 4 processes | 120 | 0 |
| Up to 2 at once in one process | 60 | 4 |
| Up to 4 | 60 | 9 |
| Up to 8 | 60 | 17 |
| Up to 16 | 60 | 18 |

All 8 crashes caught in a debugger were in that call. So each test that draws waits for the one before
it, in `off_screen.rs`, and the other tests run as before.

People who use the app cannot meet this. A release build does not contain the call, and the app draws
all its windows on one thread, also when the countdown gets a second one. GPUI has no report of it yet.
When a later commit has a fix, the turns can go.

## 9. The last ten numbers are shapes, not text

2026-12-27. On Windows, a number that filled a large window did not show at all. GPUI asks DirectWrite
for the bounds of each glyph, and for a very large one DirectWrite gives empty bounds and no error, so
GPUI draws nothing. Measured on a GitHub runner with Windows Server 2022 and our font, in pixels of the
screen:

| Digit | Largest text size that was drawn | Smallest that was not |
|---|---|---|
| 0 and 5 | 1080 (512 x 794) | 1400 |
| 1 | 1600 (426 x 1143) | 1800 |

So the limit seems to be the area, near half a million pixels, and not the width or height. In the
countdown it starts with the 0 and the 5 in a window of 960 x 1400, and with all three in one of
1920 x 1080, both at a scale of 2.

`countdown/number.rs` takes the outlines from the bundled font with `skrifa`, which GPUI already brings,
and GPUI fills them as a path. A path has no such limit and stays sharp at every size. All other
text is far smaller than the limit and stays text. The tests draw up to 3840 x 2160 at a scale of 2.

## 10. 0.1 is signed on a maintainer's Mac

2026-12-27. Decision 5 says that signing is not ready. It is now: there is a Developer ID certificate, so 0.1
is signed and notarized. Updates still wait for 0.2, as decision 5 says.

CI builds the app without the certificate, because a secret in CI needs a place that no pull request can
reach. That is part of 0.2. Until then a maintainer signs on their own Mac.

The app is known to macOS as `dev.fourbite.qaraoke`. This name never changes, because macOS keeps what a person
allowed the app under it.

## 11. Packages by Velopack 1.2.161

2026-12-28. Decision 5 chose Velopack. It makes the packages of both systems, which can replace themselves. The
version is the newest one that is not a preview. `packaging/vpk.sh` downloads it, and the .NET 10 it runs on, by
their SHA-256, so that a package is made the same way everywhere and nothing has to be installed. A newer version
comes in by a pull request, which tries an update on both systems.

- **Velopack signs the app.** It puts its updater into the bundle, and that breaks a signature from before. This
  changes how decision 10 is done, not where: signing stays on a maintainer's Mac. The app still has no exception
  from the hardened runtime. Velopack would ask for the three that .NET needs.
- **The package is `dev.fourbite.qaraoke`.** On Windows, everything in the folder with that name is deleted with
  the app. Songs and settings are in the folder `Qaraoke` next to it, so the package must never have that name.
- **An app without a certificate has its own channel** on macOS. The updater does not look at signatures, so only
  this keeps a signed app from becoming an unsigned one.
- **The C runtime is inside the program for Windows.** Windows does not come with it, and Velopack would download it
  during the setup, which needs a network.
- **A zip for macOS, no `.pkg`.** That would need a second certificate, and does not do more.
- **No small updates yet.** Velopack can make packages with only what changed. They need the release before, and can
  be added at any time.

## 12. One guide, one web page, no wiki

2026-12-28. People who sing need two things: one address to give to a friend, and one page that says how to use
the app. People who build it have the documents here already.

- **The guide** is in `docs/guide`, in Thai and English. It changes in the same pull request as the app, and it is
  the only copy: the web page shows these files, and so will the app.
- **The web page** ([#86](https://github.com/fourbite/qaraoke/issues/86)) is made from this repository and published by
  GitHub Pages, at an address of fourbite.dev. That is free for a public repository, and needs no server and no key in
  the repository. The limit is 100 GB a month, and the app itself is downloaded from Releases, which does not count. To
  stop it, unpublish it in the settings of the repository and take the address out of the DNS.
- **No wiki.** It would be a second place to keep right, a change to it is not reviewed, and it does not belong to a
  version.

## 13. The app has its own code for updates

2026-12-28. Decision 5 chose Velopack. Its packages and its updater do the work as planned. Its library for Rust is not
in the app:

- Version 1.2.161 needs `zip` 8.6, which has open security advisories, and `derivative`, which nobody maintains.
- It gives the whole package to the updater after a look at the SHA-256 only, and the version and an id go into some
  of its requests.

What the app needs of it is small: where the files are, the lock, and what the updater is told. That is in
`updates/installed.rs`. When the version in `packaging/vpk.sh` changes, compare it with the new one. `packaging/try-update.sh`
tries both together on both systems.

- **What an update is trusted for.** The list and the package come from our releases at GitHub, over HTTPS. On macOS the
  signature has to be from the same team too, so nobody can bring another app with the account at GitHub alone.
  On Windows there is no certificate yet, so there the account is all that protects people. An app without a certificate on
  macOS only compares the name.
- **The updater for Windows stays the one of the setup.** Velopack would replace it with each update. That can wait until
  there is a newer one.
- **What is left:** when the updater for Windows cannot move the new folder into its place in 30 tries, or the power
  fails in that moment, the app is gone and the setup has to run again. Songs and settings are somewhere else.
- **`ureq` stays at 3.4.** Later versions bring a library in C that needs more tools to build. With `rustls` come two more
  licenses, ISC and CDLA-Permissive-2.0, which ask for nothing but their text.

## 14. The note finder is ours

2026-12-29. Finding the note of a voice takes about 200 lines, and the hard part is what a party needs: no note for
noise, and the right one while music plays. So we wrote it from the paper of McLeod and Wyvill, "A Smarter Way to Find
Pitch" (2005), and it adds no package. YIN compares the sound in nearly the same way, but the method of the paper also
gives a number from 0 to 1 that says how sure a note is. A trained network would hear a voice in loud music better, but
it brings a model file and a runtime for it.

## 15. The server for phones is our own

2026-12-29. Phones need four kinds of short requests and a few files. `qaraoke-remote` has its own server for that, with
threads and the standard library. `httparse`, which was in the app already, reads the head of a request.

- **`hyper` and what is built on it** need an asynchronous runtime, for a few phones that ask every few seconds.
- **`tiny_http`** is as small as ours, but has no limit for the time and the number of connections, which is most of what the
  server has to do.
- **`if-addrs` is new.** Which addresses belong to the home network depends on the mask of the interface, and only the
  system knows it. Asking it needs unsafe code that differs on each system.
- **No HTTPS.** Nobody vouches for the certificate of a computer at home, so each phone would show a warning.
  [What that means](remote.md#what-it-does-not-stop) is in the page about threats.

## 16. The page on the phone is one file in Git

2026-12-29. The page is made with React and shadcn/ui, as the web page is, and needs Node to be built. The app must not: so the
finished page is in Git, 162 KB packed, and CI builds it again and compares.

- **One file**, with the script, the styles and the font inside. It is there or it is not, never half of it, and phones
  behind one router share the few connections of their address.
- **Not a part of `site`.** A newer package for the web page would change what the app has inside, and the other way round.
  The two have only copies of the same components.
- **Browsers of the end of 2020.** Tailwind needs those of 2023, so `phone/build/styles.ts` rewrites its styles. In Safari 14.0
  things stand closer together, because it knows no space between the parts of a row.

## 17. The microphone is chosen by name, and apart from the speaker

2026-12-29. Speakers follow the system until somebody chooses another one. A microphone does not: a computer has several, and
listening to one that nobody chose would be wrong. So there is no default, and the first row is `Not used`.

- **A part of its own.** Adding it to `Speakers` and `Player` would be less code, but then a microphone that hangs could hold a
  song. The two share only what a device is called and how it is seen that it is gone.
- **`AVFoundation` without a package of its own.** The app calls two methods of `AVCaptureDevice`. `objc2` can do that, and `block2`
  came with it already. `AVAudioApplication` would be newer, but it needs macOS 14.
- **The level moves only while a song plays.** Trying the microphone before that would be nice, but the promise that it
  listens only during a song is easier to believe with as few exceptions as possible. There is one: 5 seconds without a speaker.

## 18. Plugins are WebAssembly, and only read songs

2026-12-29. People have songs in more formats than we want to read ourselves. Others can add them, in a closed box:
[Plugins](plugins.md).

- **A library of the system** (`.dylib`, `.dll`) could do everything that the app can, could end it, and needs a file for each
  system. A signed app on macOS also refuses one that another team made.
- **A program of its own** cannot end the app, but it can read every file and use the network.
- **A script language** can be closed in as well, but then everybody has to write that language.
- **`wasmi` runs them.** It interprets, so the app needs no right to make code while it runs. It counts steps, limits the memory
  and was audited twice. `wasmtime` is faster, but brings a compiler, and most song files are small.
- **It goes from step to step in a loop** (`portable-dispatch`). Its other way is up to three times as fast, but needs the
  compiler to turn calls into jumps. Where that fails, a plugin overflows the stack and ends the app.
- **Its code has a limit of 1 MB,** far less than the file. Translated, code can take over a hundred times as much memory, and
  over four hundred times with functions and blocks that have more than one result, so those are off.
- **They give back `.kar` or NCN,** no form of their own. Nothing behind the reader changes, and there is no second way into
  the player.
- **No store and no list.** Somebody would have to look after it, and the app would need the network for one more thing.

This is about reading songs, and stays. 20 adds the other kinds, and a market for those.

## 19. The score knows what the speaker plays

2026-12-29. A microphone beside a speaker hears the guide melody, and would give a good score to nobody. So the score learns how
loud the music alone is in the microphone, and counts only what is louder.

- **Leaving out the notes that the music has too** is simpler, but takes nearly all points from somebody who sings along with the
  guide melody, which is what it is for.
- **Taking the music out of the sound**, as in a phone call, needs a time that is right to a fraction of a millisecond. A
  wireless speaker is late by a time that nobody knows, and a filter that learns while somebody sings the same note as the
  music takes out the singer.
- **No score in the place of a low one.** Under 25 of 100 the number says more about the room than about a person. Nobody is told
  a number that hurts, and one that is not known is not there.

## 20. What the app can do, a plugin can do, and there is a market

2026-12-29. 18 let plugins read song files and nothing else. But a karaoke night is also a stage, a game, the colours of a
birthday. We cannot make all of that, and people want it their own way. So the rule is now that a plugin can do what the app can
do. [Plugins](plugins.md) says how, and what it has to ask for.

- **Three plugins of our own prove it:** a stage on a truck, a game for two teams, and messages from the phones of guests. They
  get nothing but what everybody gets. When one needs more, a word is missing for all.
- **Scripts are JavaScript.** Most people who make such things know it. The file that somebody writes is the file that others
  read and use, and a change shows at once. Reading songs stays with WebAssembly, where any language will do.
- **A script says what to draw, and the app draws it.** It never runs where frames are drawn or sound is made. So it can be late,
  or stuck, and no word of the song is.
- **Numbers first.** [#181](https://github.com/fourbite/qaraoke/issues/181) measures that before anything is built on it, and
  also whether the engine can run inside the closed box of 18. It is written in C, and a mistake in it should not become a hole
  in the app.
- **`gpui-shell` draws from scripts already,** and can do more. But it brings about 200 crates, among them a compiler and a
  network stack, runs scripts on the thread that draws, and asks for exactly GPUI 0.3.0, while we need a commit after it (1).
- **A market after all.** Somebody has to look after it, but a stage that nobody finds is no use to anybody. It begins with
  plugins of our own. It is a list on our web page, so it costs nothing, and the app asks for it only when somebody opens it.
- **No readers in the market.** Nobody can look at a `.wasm` and say what it does.
- **No shop.** Everything is free. The web page is on GitHub Pages, which is not for selling either.

## 21. One AppImage for Linux

2026-12-29. Velopack makes it, as it makes the packages of the other systems, so the app updates itself in the same way
everywhere. It is one file for Ubuntu, Fedora and most others, and needs no administrator.

- **A `.deb` and a `.rpm`** would be two packages, with an update that needs an administrator or a server of ours for each.
  **A Flatpak** loads a runtime first, and has its own updates, for which it needs a store or a server too.
- **It is built on Ubuntu 24.04** and runs with the C library of that system and every later one.
- **What is inside:** everything but the C library, ALSA, `fontconfig`, `libxcb` and the graphics driver. Those belong to the
  computer, and every desktop has them. The start program needs `fusermount`, which comes with Ubuntu and Fedora. In it is
  libfuse, under the LGPL 2.1; the folder `Licenses` has the text and says where its source is.
- **An app that is open cannot be replaced.** The updater locks with `lockf`, and the lock of Rust's standard library is of another
  kind, so the two would not notice each other. On Linux the app takes a lock of the updater's kind.
- **The packages wait in the cache folder of the person.** Velopack takes `/var/tmp` by itself, which all people on the
  computer share.
- **No signature.** Linux does not ask for one. As on Windows, HTTPS and the account at GitHub are what protects people.
- **Not in the list of apps.** An AppImage is a file, and who wants it there adds it with a tool of their desktop.

## 22. On Linux, the sound goes to the server

2026-12-29. Ubuntu and Fedora have PipeWire, and older systems PulseAudio. Both understand the protocol of PulseAudio, and
`cpal` can speak it in Rust, over a socket. Nothing has to be linked, so the app also starts where neither is there. Then it
is ALSA.

- **ALSA alone would play too,** because PipeWire stands in for it. But then all speakers are one, nobody can choose, and nobody
  hears that one is gone.
- **The own library of PipeWire** would have to be on the computer, or the app would not start at all.
- **25 milliseconds, twice.** The server keeps two seconds when nobody asks for less.
- **The app looks for its speaker and its microphone** every half second. The server moves the sound of one that went to
  another, or to a speaker that is none, and says nothing. A device that comes back has its old name and another number, so
  the look compares both. `cpal` has the number only in what it prints of a device for debugging, and the app reads it
  there, because asking the server itself would take a second connection. When a new version of `cpal` prints something
  else, only the name counts, and `packaging/linux/try.sh` fails.
- **One connection for the whole app.** The server has 64 for all programs, and the client in `cpal` does not end its own when
  nobody needs it any more. So the speaker, the microphone, the looks and the lists share one. It is opened again when
  the server has ended it, and when the devices are not the same any more: PipeWire 1.0, which Ubuntu 24.04 has, does not tell an
  old connection that a speaker which came later is the default. Its thread also asks our callback for sound, so an answer to a look is read between two calls.
- **A lock next to the callback.** After each call, `cpal` takes one for a moment, to wake the thread that measures the delay.
  That is outside of our code, and the thread holds it only to read a flag.

## 23. Scripts run in the closed box too

2026-12-31. [#181](https://github.com/fourbite/qaraoke/issues/181) tried two ways to run QuickJS: as WebAssembly in the box of 18, and
straight in the app. The box is 7 to 16 times slower, and still quick enough. Measured there with a truck of about 150 shapes that are
all new with every beat, on GitHub's Mac with Intel, a slow one:

| | In the box | Straight in the app |
|---|---|---|
| An answer: the median, 99 of 100, the longest | 12.7, 16.5, 24.2 ms | 0.8, 1.2, 1.3 ms |
| Shapes that can be new with every beat in 50 ms | 200 | over 500 |
| Until the first picture | 99 ms | 4 ms |
| Memory with one script and with three | 6.6 and 11 MB | 0.8 and 2.9 MB |
| A loop that hides inside of the engine | is stopped | cannot be stopped |

- **The last row decides it.** `Array.prototype.reverse.call({length: 2 ** 53 - 1})` is one line, and QuickJS never looks up from it. In the
  app, one core would be busy until the app ends.
- **The engine is written in C.** A mistake in it stays in the box and is no hole in the app. That is not a thought only: QuickJS-ng had
  several of them reported in 2026.
- **We build it ourselves,** from QuickJS-ng 0.19.0 and `glue.c`, with a script of a few lines next to it. The result imports nothing. It is
  in Git, 1 MB, because building it needs a compiler that nobody else here needs. A test compares it with its SHA-256, and a job on GitHub builds it again when
  something of it changes.
- **Time and not steps.** The same number of steps can take a thousand times as long, depending on what a script does. It is the time
  that its thread has worked, because on a busy Mac a script that did nothing wrong got no time for half a second.
- **Answers are values and not JSON.** That made the truck twice as fast in the box.
- **The guard against flashes draws a small picture** of 128 x 72 points for itself, in the way that the graphics card does. Reading the screen back
  would be exact, but takes longer than drawing. A first try reckoned the mean light of 32 x 18 places from the outlines. A script
  could go round that at full contrast, for example with stripes that lie side by side and then on each other.
- **The points of that picture are other ones at each start,** because a script that knew them drew around them. And next to the points, the light of
  many of them together is followed: a floor of lamps that take turns flashes eight times in a second, and no lamp more than twice.
- **And the points that get brighter together are counted.** The mean of a block hardly changes when a third of its lamps fade in purple, so such a
  floor went by. A smaller number for the mean did not help either: with 0.025 in the place of 0.1, purple lamps to eighths were never held. So when more than a quarter of a block gets
  brighter within a tenth of a second, that is one flash, whichever points it is, and the next one has to wait for half a second. It is only another one when as many
  got darker in between. Otherwise a colour that wipes over the stage in 0.2 seconds, or one that fades into another, would be held.
  [The numbers](https://github.com/fourbite/qaraoke/issues/262) are with the issue.
- **A text that goes on counts for each point by itself,** from the moment at which it came there. When it counted for all of its place at once,
  a point that a line had just reached counted twice, and slow credits stood still.
- **A flash that is late stays late.** At exactly 120 beats in a minute there is no time to catch up, so each frame that comes late costs something for the rest
  of the song. The page says 110 for that reason.
- **Not more than a quarter of a third by a half may flash.** WCAG 2.3.1 means a quarter of any 10 degrees of what one sees, and that is about a
  twentieth of a television seen from the sofa. The block of a third of the width and half of the height is our own number, wherever on the screen it
  is. Twice in a second is allowed, where WCAG allows three times.
- **A saturated red counts apart from the light,** when it is at least four fifths of the light of a colour. How much of it has to change is from the older
  formula of WCAG, red less green and blue by a sixteenth. The one of WCAG 2.2 has no answer for black.
- **Two texts can lie on the same place, and no third one.** Nobody knows here how much of its place a text fills. So the guard looks at the picture with every
  choice of them, there or not, and each more makes that twice as much.
- **The lyrics are over everything,** also over scripts on top. Otherwise nobody could promise that they can be read.
- **Texts and images do not turn,** because GPUI cannot turn them. Turning an image by hand would take a copy for each angle.
- **No picture letters,** such as a cat's face. They have colours of their own, whatever the script says, and would go past the guard.

## 24. A folder keeps two computers the same, and no server

2026-12-31. [Two computers](sync.md) compares a folder that people sync already with a server of ours. The folder won. It costs
nothing, we never hold the names of people or what they sang, and nothing breaks for anybody when we stop.

- **Each computer writes one file and reads the others,** so a service has no conflict to solve.
- **No clock decides.** Each write has a number, its computer and a random mark. With the mark, the writes of two copies of one
  computer are never taken for each other. The proposal wanted to find out about a copy first and then number its changes
  again, which would lose something when both copies wrote before either of them noticed.
- **The list of writes is never cut short.** A computer that was off for a year would otherwise lose what it has. A write
  takes about ten bytes in the file, and there is at most one for each start and each end of the app.
- **Taking away is written down when it happens,** and not found by comparing. A song that was edited or a drive that is gone
  looks like something that was taken away.
- **The ids of the history lie 2^32 apart.** So an entry from another computer fits between two others while the library is open,
  and no part of the app has to learn new ids. They are put apart again each time the library opens. What comes in at the end goes
  in small steps below the next whole multiple, because a song that is sung in that moment gets that one.
- **The settings of the app stay out for now.** They matter less, and a theme that changes by itself has to be thought about.

## 25. Programs come in over a WebSocket of our own

2027-01-03. A program outside hears and does what a script does. It needs messages in both directions at any time, from every language and also from a page in
a browser, which is what shows the words over a live video. Only a WebSocket gives all of that.

- **The code is a subprotocol.** A page can set no other header, and an address ends up in histories and logs. Asking for the code in the first message
  would say to every website that the app is there.
- **About 200 lines and not `tungstenite`.** Its `WebSocket` reads and writes through one object, and here one thread waits for the program while another one waits for
  the song. `sha1_smol` and `base64` make the greeting, and both were in the app already.
- **No timeout on writing.** On Windows nobody can say how much of a write went out that took too long. So a thread waits as long as the program
  does, and letting go of the program closes the connection, which wakes it.
- **The same port each time, and a code that stays.** Both are written into programs that nobody looks at during a party.
- **All programs count as one script.** They share a code, so nobody can tell two programs from one that connects twice.
