# How to use Qaraoke

From the download to a whole evening of songs, in a few minutes of reading. Everything works from the keyboard.
This is about version 0.2, for macOS and Windows. On Windows, press Ctrl wherever this guide says Cmd. The app speaks
Thai and English, and most pictures here show it in Thai.

[อ่านภาษาไทย](th.md)

## The first start

You need a Mac with Apple silicon and macOS 12 or later, or a computer with Windows 11. There is no account, and singing
needs no network.

**On a Mac**

1. Download the file that ends in `macos-arm64.zip` from [Releases](https://github.com/fourbite/qaraoke/releases/latest).
2. Open the zip and move Qaraoke to Applications.
3. Open Qaraoke. The first time, macOS asks whether to open an app that you downloaded. Click Open.

**On Windows**

1. Download the file that ends in `windows-x64-setup.exe` from [Releases](https://github.com/fourbite/qaraoke/releases/latest).
2. Open it. It needs no administrator. Windows warns first, because the setup has no signature yet:
   [how to go on](../known-problems.md#windows-warns-before-it-opens-the-setup).
3. Open Qaraoke from the start menu.

Then press Enter to sing Auld Lang Syne, which comes with the app.

![The first start](../images/released/first-run.png)

These keys are not the same on both:

| What it does | macOS | Windows |
|---|---|---|
| Every key with Cmd in this guide | Cmd | Ctrl |
| Full screen | Cmd + Ctrl + F | F11 |
| End the app | Cmd + Q | Alt + F4 |

The app is in Thai on a Thai system, and in English on every other. To change that, press Cmd + , and go down to
`ภาษา / Language`, then press Left or Right.

When the party is over, end the app. The queue is there again the next time. When you remove the app, your songs and settings
stay.

From 1.0 on, there is also a file for Linux, for Ubuntu 24.04, Fedora 40 and later. Download the one that ends in
`linux-x64.AppImage` and put it where it can stay. Allow it to run, in its properties or with `chmod +x`, and open it. It is
the whole app, so there is nothing to install, and you remove it by deleting the file. The keys are the
ones of Windows. The lyrics can go to a television of their own when the desktop uses Wayland, as Ubuntu and Fedora do.

**You have 0.1?** It does not update itself. Download 0.2 once by hand and put it over the old one in Applications. After
that, updates come by themselves.

Qaraoke updates itself. It looks for a new version when it starts and once a day, and installs it when you
close the app, never during a song. The next start says what is new, and Cmd + U shows the rest. The app only asks GitHub for the list of versions
and gets a new one from there. To turn it off, press Cmd + , and go down to `Update by itself`, then press Enter. Nothing goes
over the internet then. On a Mac, an app that is not in Applications may not be able to update itself. That row says so, and what to do:
`Not here. Move the app to Applications first`. On Linux, the file has to be on the same drive as your home folder, in a folder
that you can change.

## Add your songs

The app comes with no commercial songs. It plays files that you already have the right to use. Press Cmd + O and
choose the folder with your songs. Folders inside it are read too, and a song can be sung as soon as it is found.

| Kind | The files of one song |
|---|---|
| KAR | One `.kar` file |
| NCN | A `.mid`, a `.lyr` and a `.cur` file with the same name, in one folder or in folders called `Song`, `Lyrics` and `Cursor`. Choose the folder that has these three inside |

- A song is not there? Cmd + E shows the files that were skipped, and why. An NCN song with a few times too few or too many is read when its words go on to the end of the music. From 0.4 on, an NCN song is skipped when most of its words come after the music, because they would never show. Also from 0.4 on, a song plays with all its instruments and at its own speed when its file has a start time that Qaraoke could not read before.
- A new file in the folder shows up by itself after a few seconds, also while somebody sings.
- Qaraoke never changes, moves or deletes a song file.

The folders are at the top of the settings. Press Cmd + , to see them, each with the number of its songs.
Enter on a folder asks whether to remove it, and Enter again does. Its songs leave the search and the queue, but your files
stay, and so do the key and speed of each song for when you add the folder again. `Look again` looks for songs that are new,
changed or gone.

## Find a song and queue the next

Type a title, an artist or a song code. There is nothing to click first.

![Looking for a song while somebody sings](../images/released/picker.png)

| Key | What it does |
|---|---|
| Up, Down | Move in the list |
| Enter | Add to the queue, or sing at once when nobody sings |
| Cmd + Enter | Sing this one now |
| Tab | Go to the queue, and back to the songs |
| Cmd + Up, Down | Move a song in the queue |
| Cmd + Backspace | Take a song out of the queue |
| Esc | Clear the search. Press it again to go back to the lyrics |

From 0.4 on, Thai titles are in the order of the dictionary: `แมวส้ม` stands under `ม`, and not at the end of the list.

You can also type a line that you remember. Songs that have the words in their lyrics come after the
others, with the line under the title.

![Songs found by a line of their lyrics](../images/released/lyrics-search.png)

There are six lists under the search:

![The lists, with two favourites](../images/released/lists.png)

| Key | What it does |
|---|---|
| Cmd + D | Make the song a favourite, or take that away again. This also works while you sing it |
| Cmd + 1 | All songs |
| Cmd + 2 | Your favourites |
| Cmd + 3 | What you sang lately |
| Cmd + 4 | What you sing most |
| Cmd + 5 | What you never sang |
| Cmd + 6 | What you have not sung for 30 days or more |

The last two are for when nobody knows what to sing. They have another order each day.

A search looks inside the list that is open. A song counts as sung when more than half of it was heard, or at its end.
This stays on your computer. To clear what was sung, press Cmd + , and choose `Clear the history`. Your
favourites stay.

The queue knows who sings. Press Tab to go to the queue, and then:

| Key | What it does |
|---|---|
| Cmd + N | Type who sings the song, and press Enter. Names from the last months show below. The next songs get the same name until you choose another one |
| Cmd + Shift + N | Singers take turns, so nobody sings twice while others wait. Press it again to end that |

A song that you move yourself stays where you put it. The break and the start of the song say whose turn it is. Names stay
on your computer. To delete one, press Cmd + N, go down to it and press Cmd + Backspace twice.

![The field for a name, with the names of the last months below it](../images/released/singer.png)

## Sing

Three dots above the words go out one by one to count you in. Then the words change colour in time with the music.

![The lyrics, just after the key was changed](../images/released/key.png)

| Key | What it does |
|---|---|
| Up, Down | Key up, key down, by a semitone |
| Shift + Left, Right | Slower, faster, by 5%. The key stays |
| Tab | Guide melody on, off: the tune that plays along with the words. |
| Space | Pause, and go on |
| Left, Right | Back, forward 5 seconds |
| Cmd + Right | The next song |
| Any letter, or Esc | Look for a song while this one goes on |
| Cmd + Ctrl + F, on Windows F11 | Full screen |

The app remembers the key, the speed and the guide melody of each song.

## At a party

- **Television:** connect it, let it show the same picture as the computer, and fill the screen with Cmd + Ctrl + F, or F11 on Windows. Or keep the laptop free to [look for songs](#lyrics-on-the-television-songs-on-the-laptop).
- **Choose a speaker:** press Cmd + , and go down to the one you want, then press Enter. When a speaker goes away, the song waits, and goes on by itself when there is one.
- **Wireless speakers:** when the words come before the sound, press Cmd + , and choose `Lyric timing`, then Enter. Press Left or Right until the light blinks with the drum. The app keeps this for each speaker.
- **Microphone:** connect it to the speaker, because the app does not play its sound. From 0.3 on, the app can listen to one: press Cmd + , go down to `Microphone` and press Enter on yours. macOS asks once whether Qaraoke may use it. While a song plays, a bar shows how loud you are. A dot with `Listening` beside it is in the top right corner of every screen for as long as it listens. In the last minutes of the year the dot stands alone, next to the time that is left. It listens only while a song plays, also one that a guest starts from a phone, and for up to 5 seconds when the speaker goes away and the song waits. The sound is never saved, sent or played. A wireless headset often sounds worse while its microphone is on, so choose the one of the computer then.
- **Score:** from 0.3 on, a song that you sing to its end with a microphone gets a score for fun. It compares your voice with the guide melody, in any octave. It is an experiment: it depends on the microphone and the room, and a loud speaker next to the microphone makes it lower. A song without a guide melody has no score. With a name on your song, your best score is in the summary of the night. To turn it off, press Cmd + , go down to `Score` and press Enter.
- **Nobody knows what to sing?** After a minute without a song, the screen shows a clock and offers a song that you never sang or not for a long time, another one each minute. Enter sings it.
- **Guess the song:** the clock also shows a line from one of your songs, and its title 10 seconds later. Who knows it first? Enter sings it, also before the title is there. After 15 minutes without a key everything stands still and the display may sleep, and any key brings the app back. To turn it off, press Cmd + , go down to `Guess the song`, then press Enter.
- **Between songs:** there is a break of 10 seconds. Enter starts the next song at once, and Space waits.
- **Look back at the night:** press Cmd + Shift + S when nobody sings. It shows how many songs you sang and for how long, who sang the most, and the song that was sung most. Press Enter to save it as a picture for your friends, and Esc to go back. A new night begins after six hours without a song, so it is still there the next morning. All of it stays on your computer, and goes away when you clear the history.
- **New year:** on 31 December the time that is left shows in the corner from 23:55, and the last 10 seconds fill the screen. A song that is on waits, and goes on by itself. Cmd + T shows it at any time.

- **A new computer:** from 0.4 on, press Cmd + , and choose `Keep everything in one file`. It has your favourites, what was sung, the names, the settings of your songs and of the app, and the songs you made in it. On the other computer, choose `Bring back from a file`, look at what is in it, and press Enter again. Copy your songs there yourself: they are not in the file. Their folder may have another name, and may come later. What is there already stays. The speaker, the microphone, the display, your own background picture, the instrument file and whether the app updates itself are chosen anew. Words for a MIDI file that you are still working on stay on this computer too. The file has names of people. It can also have the full path of a song, such as `/Users/malee/Music/Moon.kar`, which often has a name in it: that is so for a song that the app has not read since the update to 0.4, for example because its drive is away. So give the file only to somebody you trust.

- **Two computers:** from 0.4 on, both can have the same favourites, history, names and song settings. You need a folder that both have, from a service such as iCloud Drive, OneDrive, Dropbox or Syncthing.
  1. Take a folder of your own that you share with nobody. The names of people go into it, and whoever can open it can read them. They can also delete the favourites, the names and the history on all your computers.
  2. Make a backup first: press Cmd + , and choose `Keep everything in one file`.
  3. Go down to `Other computers`, press Enter and choose the folder. Qaraoke says how much would come in, and Enter again begins.
  4. Do the same on the other computer.
  5. From then on each one looks when it starts, and writes when it ends. So close Qaraoke on one before you open it on the other, and give the service a moment.

  Songs do not go along: copy them yourself. To end it, press Enter on the folder twice. `Delete everything in the folder` deletes the files of all your computers there, and what is on each computer stays. The service may keep deleted files for some weeks. When a file could not be deleted, for example because its drive is away, Qaraoke tries again at each start. `Stop trying to delete the old files` ends that, and the file may still be there. If you deleted the file yourself, press it too.

  After very many songs, the history is too much for one file, and the settings say so. At home that takes about 50 years, in a bar with 100 songs a day about five. Make a backup on each computer with `Keep everything in one file`, then choose `Clear the history`. This clears it on your other computers too. When the settings say that the file of another computer is too large, clear it on each of them. Close Qaraoke and open it again, one computer after the other, and sharing goes on. Keep the backup, but do not bring it back: all of it would be there again.

![The summary of a night](../images/released/summary.png)

![The countdown and the greeting](../images/released/new-year.png)

![The score of a song, from 0.3 on](../images/score.png)

### Songs from your guests' phones

From 0.3 on, guests can look for songs and add them with their own phones. They need no app, only the same Wi-Fi as the
computer.

1. Press Cmd + , and go down to `Songs from phones`. Press Enter. The first time, Qaraoke says who can use it, and Enter again turns it on.
2. Guests scan the code, or type the address next to it into their browser. The clock and the break between songs have a small code too.
3. A guest gives a name once. It stands before their songs in the queue. You can move or remove these songs like all others.

![The settings while phones can join](../images/settings-phones.png)

- **Somebody plays tricks?** Press Cmd + Shift + P on any screen. All phones are out at once, and only who scans the new code comes back.
- **A phone cannot open it?** Look whether it is in the same Wi-Fi, and not in one for guests that keeps devices apart. When the
  computer asks whether Qaraoke may take connections, allow it. On a Mac you find that later in System Settings, Network, Firewall, and on
  Windows in Windows Security, Firewall. Fedora and other Linux systems may need the port opened in their firewall. A VPN on the phone or the computer can be in the way too.
- **Nothing starts in the night.** When nobody touched the computer and no song was on for 15 minutes, a song from a phone waits. The
  clock says who wants to sing what, and Enter starts it.
- **It is not clear which network is yours?** On Windows, Qaraoke lets phones in only through the Wi-Fi or the cable of the computer
  itself, and never through a VPN.
- **It is off** each time Qaraoke starts, and when the computer leaves the Wi-Fi.

### Make it look like your party

Press Cmd + , and go down to these two rows:

- **Theme:** press Left or Right for Night, Sea, Forest or Rose.
- **Background picture:** press Enter and choose a photo. It shows behind the lyrics, the break and the clock. Qaraoke
  makes it darker, so that the words can always be read, and keeps its own copy. Cmd + Backspace takes it away.
- **A background that moves with the music:** on the same row, press Left or Right until it says `Moves with the music`.
  Drums, bass, piano and guitar, strings, and the guide melody each move a dark shape behind the lyrics. Left or Right
  again brings your picture back. From 0.4 on, it changes once, also when you hold the key down.

![Lyrics on a white picture and on a busy one](../images/released/background.png)

![The background that moves with the music](../images/released/moving.png)

The picture can be a JPEG, PNG or WebP file with up to 25 megapixels. Photos from an iPhone are often HEIC: export them as
JPEG first.

### Plugins that other people made

From 0.5 on, a plugin can bring a new look, draw a stage around the lyrics, or open songs in another kind of file. It is one
file that ends in `.qaraoke` or `.wasm`.

- **Add one:** drop the file on the window. Or press Cmd + , go down to `Plugins`, press Enter, and choose the file with `Add a plugin`.
  Read the page that comes. It says who made it, where it draws and what it may use. Enter adds it, and Esc does not.
  Qaraoke does not check plugins, so add one only when you trust where it is from.
- **What it may do:** one that draws hears the title, the words, who sings, the score and the queue. It can search your songs, have up to three in the queue, pause,
  skip, go to another place in the song, and change the key, the speed and the guide melody of this one song. It can also say a line at the top of the stage and play a sound. It cannot cover the lyrics, make them late, get your files, or change your favourites and settings.
  When it asks for the microphone, it hears how loud and how high somebody sings, and never the sound. What is marked `Not in this version yet` it does not get, and it runs without that.
- **You always win.** For five seconds after you press a key, no plugin changes the same. `F1` to `F8` are for plugins, and each says what it does with them.
  On a Mac, hold Fn with them.
- **Turn it off or on:** press Left or Right on its row. Enter opens its page, with its own settings and a row that removes it.
  After a change there, the plugin begins anew when nothing was changed for 0.7 seconds.
- **One has the stage, and one the background.** The last one that you turn on gets it, and the row of the other one says so. Up to four
  draw on top. A fifth stays off until you turn one of them off.
- **All off at once:** press Cmd + Shift + X on any screen, and again to bring them back. When Qaraoke closed by itself, the next
  start is without plugins, and the same keys bring them back.
- **It says `Stopped`?** The plugin was too slow or has a mistake. Qaraoke stopped it so that the song goes on, and tries again with the next song.
  The row says why. When it happens often, turn it off and tell the person who made it.
- **Programs on the same computer:** lamps that follow the music, or the words over a live video, can connect to Qaraoke. Press Cmd + , go down to
  `Programs on this computer` and press Enter. Enter on the row below copies the code, which goes into the program. One with the code can do what a plugin that draws can do. But it is a program
  like any other, with your files and the network, so give the code only to one that you trust. When somebody else got it, press Enter on `Send all programs away and make a new code`.
  [How to make one](../plugins.md#a-program-outside).

### Lyrics on the television, songs on the laptop

The lyrics can fill the television while you look for songs on the laptop. Let the television be a
display of its own, not the same picture as the laptop. Then press Cmd + Shift + F. Or press Cmd + , go down to
`Lyrics on`, and press Left or Right until it says the name of the television.

![The laptop with the songs, and the television with the lyrics](../images/released/two-displays.png)

- **The keys look for songs** at first, also after a song starts. Esc gives them to the singer, for the key, the speed or a pause, and Esc again goes back to the songs. The bottom of the laptop says which keys work now. When there is text in the search, the first Esc clears that.
- **Cmd + Shift + F** again brings the lyrics back to the laptop. With more displays, they go to the next one first.
- **When the cable comes out**, the song does not stop. The lyrics come back to the laptop, and go to the television again when you connect it.
- The app remembers the choice for each display.

## Put words on a MIDI file

Most MIDI files have no words. From 0.4 on, you can give them some. Press Cmd + K while you look for songs and nobody sings:

1. **Song:** press Enter and choose the MIDI file.
2. **Words:** copy the words somewhere, for example from your notes, and press Cmd + V. They fall into pieces, one for each
   tap. A piece is wrong? Go to it with the arrow keys, and press Space to split or join there. Press Enter when it is fine.
3. **Timing:** press Enter, and the music plays. Press Space each time the underlined piece is sung. Hold it down for as long
   as the singer holds it. When every word has its time, press Cmd + Enter.
4. **Correct:** press Enter to listen from the underlined word's line. A word comes too early or too late? Go to it with the
   arrow keys, and press Shift + Left or Shift + Right. Each press moves it by 0.05 seconds, and you hear it again at once. For
   a wrong word, press Cmd + E and change the line. The other words keep their times. Press Cmd + Enter when it is fine.
5. **Save:** check the title and the artist, choose a folder with the down key, and press Enter. Press Enter again to sing it.

| Key | What it does while you tap |
|---|---|
| Space | The next piece starts now |
| Enter | Pause, and play again from a little before the next piece |
| Up, Down | Another line, while the music stands still |
| Backspace | Do the line again |
| Left, Right | Back, forward 5 seconds |
| Tab | Half the speed, and back |
| Cmd + Z | Undo |

![The words in pieces, and the timing with the next piece underlined](../images/tap-words.png)

![The word that is corrected, and the last step](../images/save-song.png)

Everything is kept at once, also when you close the app in the middle. Press Cmd + K again to go on. The song is in your
list of songs once you save it. Until then, the work belongs to the name of the file and its folder: do not move or rename the file until you
are done. When another file is in its place, the page says so. Put the old one back, and your work on it is there again. The
page knows them apart by the length of the music. A song that a guest adds from a phone waits until you close the page.

Saving makes a new `.kar` file. Your MIDI file and your other songs stay as they are. To correct a song later, press Cmd + K:
the last one is there. For another one, press Esc until you are at the first step, then Cmd + O, and choose its `.kar` file. Save
it with another title, because no file is written over. How long the last word of a line is held is not in the file.

Sing it at home as you like, and share only what you wrote or may share.

With a wireless speaker, set the lyric timing first, as [above](#at-a-party).

## When something is wrong

The [known problems](../known-problems.md#known-problems-in-02) have a way around what comes up often, such as
garbled lyrics, or a melody that plays on with the guide melody off. Not there? See [where to ask](../../SUPPORT.md).

Press Cmd + R to report a problem. You see all that is sent: the version, the system and a problem code when
there is one. Send it by email or on GitHub, copy it, or scan the QR code with a phone and send it from there. Write what
happened above it. Qaraoke sends nothing by itself.

![The page for a report](../images/released/report.png)

When Qaraoke closed by itself, the next start says so once, with the same key. The app also keeps a log on your computer,
without songs or names. Near the end of the settings you can open it or delete it. `About Qaraoke` there has the version and the system,
and Enter copies both.
