# Qaraoke: requirements

| | |
|---|---|
| Version | 0.1 (draft) |
| Date | 2026-12-26 |
| Target | 0.1 on 2026-12-31 |

## 1. Purpose

Qaraoke turns a computer and a television into a karaoke machine for a party at home. The host
opens it, types a few letters, and someone is singing. It is for people who want to sing, not for
people who want to mix: other players already serve musicians well.

### Goals

| # | Goal | Measured by |
|---|---|---|
| G1 | Singing starts fast | From launch to the first song in under 15 seconds with a library already added |
| G2 | The words are right | Lyrics and music stay together for a whole song, and Thai marks sit where they belong |
| G3 | The party never stops | Two hours of continuous play with no crash and no audible dropout |
| G4 | It works anywhere | Every feature of 0.1 works with the network off |

### Not in scope

- Selling, streaming, finding or downloading songs
- Mixing consoles, plug-ins for the sound, and chord editing
- Required accounts, advertising, or statistics that leave the computer

## 2. Words used here

| Word | Meaning |
|---|---|
| Song | One playable item: music, timed lyrics and details |
| Stage | The full screen the singer reads |
| Picker | The screen for finding songs and seeing the queue |
| Guide melody | The instrument that plays what the singer should sing |
| Break | The pause between two songs in the queue |
| Idle screen | What shows when the queue is empty |

## 3. Requirements for 0.1

### Songs and library

| Id | Requirement |
|---|---|
| L-1 | Read `.kar` and NCN songs as described in `formats.md` |
| L-2 | The user adds one or more folders. Scanning runs in the background and shows progress; songs found so far can be sung at once. A folder can be taken out again, and what was set for its songs is there when it comes back |
| L-3 | A file that cannot be read is skipped and listed with a reason a person can understand. It never stops the scan. One that is still being copied is not skipped |
| L-4 | Search by title, artist, song code and words of the lyrics, in Thai and English, ignoring case. Songs that are found by their lyrics come last and show the line. Results follow each key press |
| L-5 | New, changed and removed files are picked up without being asked: a song that is put into a folder can be found within 10 seconds, and one that is taken away is gone. One that is written again in its place is seen within about a minute. A file that is still being copied is read when it has stopped changing for 2 seconds. Only what changed is read |
| L-6 | Text encoding is detected (UTF-8, otherwise Windows-874). The user can override it for one song, and the choice is kept |
| L-7 | Qaraoke never changes, moves or deletes a song file |
| L-8 | The user marks favourites. The picker lists all songs, the favourites, what was sung lately, what was sung most, what was never sung and what was not sung for 30 days, and searches inside the open list. The last two have another order each day |
| L-9 | A song counts as sung when it came to its end or more than half of it was heard. The history keeps the song, the time, how much of it was heard and who sang it, and the user can clear it. The favourites and the names stay then |
| L-10 | Everything that a scan cannot find again goes into one file and comes back on another computer: the favourites, the history, the names, the settings of each song and of the app, and the songs made here. Songs from elsewhere are not in it, and are found by what is in their files, also under another name and when they come later. What is there already stays. A broken or newer file changes nothing and says why. The file says in words what is in it |
| L-11 | From 0.4 on, the favourites, the history, the names and the settings of each song stay the same on several computers, through a folder that a person syncs already. Without a folder nothing changes and no file is written. The app opens no connection for it in either case |
| L-12 | Computers that were apart come together in any order and have the same then. Nothing is gone that nobody took away, also when a computer was copied or a file is broken, half there, too large or newer. Of one song setting that was changed on two, one value stays. An entry of the history stays one when its song is edited. No single file can stop the others from coming in |
| L-13 | Before anything is written, the app says how much comes in, and that names go along. Coming together happens in the background at the start and at the end of the app. No key and no song waits for it |
| L-14 | A person can stop, which deletes the file of this computer, now or at a later start when it cannot be deleted yet, or delete the files of all computers in the folder, which ends it on each of them. The app touches no other file there. What is on each computer stays |

### Singing

| Id | Requirement |
|---|---|
| S-1 | The stage shows the current line and the next, and fills the current line in time with the music |
| S-2 | Filling moves by whole Thai characters: a consonant and its vowel and tone marks fill together. It moves through a syllable that is held |
| S-3 | Key changes by semitone from -12 to +12, while playing. Drums never change key |
| S-4 | Speed changes from 50% to 150% while playing, without changing the key |
| S-5 | The guide melody turns on and off. Qaraoke guesses its channel; the user can pick another |
| S-6 | Pause, go back and forward, restart, and skip to the next song. Going back or forward leaves no stuck notes and keeps the right instruments |
| S-7 | Key, speed, guide melody and lyric timing are remembered for each song |
| S-8 | Before the first word, and after a long instrumental part, the stage counts the singer in |

### Queue and party

| Id | Requirement |
|---|---|
| Q-1 | Add, remove and reorder songs while another song plays |
| Q-2 | The queue survives closing the app and a crash. The song that was playing is first in the queue, stopped |
| Q-3 | Between songs, a break shows the next song and counts down 10 seconds. It can start now or wait longer |
| Q-4 | After one minute with an empty queue and nobody touching the app, the idle screen shows a clock and invites people to sing. It offers a song that nobody sang, or not for 30 days, another one each minute. A line of its lyrics comes 10 seconds before its title, so that people can guess it. This can be turned off |
| Q-5 | Any key leaves the idle screen. A typed letter also goes into the search box, and Enter sings the song that is offered |
| Q-6 | On 31 December, a small countdown shows from 23:55 on every screen. For the last 10 seconds it fills the screen, also during a song: the song pauses, and goes on by itself 15 seconds after midnight |
| Q-7 | The countdown can be turned off, and can be tried at any time from settings |
| Q-8 | A song in the queue can have the name of who sings it. The names of the last months are offered, and the last one stays for the next songs. The break and the start of the song say it |
| Q-9 | Singers can take turns: the queue alternates between them. The songs of one singer keep their order, and a song that was moved by hand stays where it was put |
| Q-10 | A summary of the last night: how many songs, how long people sang, who sang the most, the song that was sung most, and the best score of each singer with a name (M-6). A night begins with the first song after six hours without one. It can be saved as a picture, which has only what the page shows |

### Your own songs, from 0.4 on

| Id | Requirement |
|---|---|
| O-1 | Put words on a MIDI file: they are split into pieces, every split can be changed, and each piece gets its time from a key while the music plays, at full or half speed, from any line on |
| O-2 | The time of a key has the delay of the speaker taken out, with the lyric timing of A-2 |
| O-3 | Every step can be undone, and is kept at once. Closing the app or a crash loses nothing. Work belongs to the path of the file and the length of its music. The page says so when that path has other music, and the work on the old one stays |
| O-4 | Listen from any line, move one piece by 0.05 seconds, and hear it again at once. Words can be changed, and the ones that stay keep their times |
| O-5 | Save it as a new `.kar` file in a folder of the library, with a title and an artist, and sing it right away. No file is ever written over. The page says first what may be shared |
| O-6 | Open a `.kar` file again to correct it |

### Sound and system

| Id | Requirement |
|---|---|
| A-1 | Choose the output device and volume |
| A-2 | Move the lyrics earlier or later, up to 1 second, for each output device. Wireless speakers need this |
| A-3 | When the output device disappears, the song pauses with a message and can go on with another device. The app never crashes |
| A-4 | Use another SoundFont from a file. A bad one leaves the working one in place |
| A-5 | The display does not sleep during a song, a break or the last five minutes of the countdown, nor while people guess songs on the idle screen. That ends 15 minutes after somebody was there last, and then nothing is drawn |
| A-6 | Everything works from the keyboard alone, with a Thai or an English layout |
| A-7 | Messages appear inside the app and never cover the lyrics |
| A-8 | The interface is in Thai and English. It follows the system until the user picks one, and a change shows at once. Titles, artists and lyrics are never translated |
| A-9 | The lyrics can be on another display than the picker. The choice is remembered for each display. When it is disconnected, the lyrics come back into the first window and the song goes on |
| A-10 | The settings show the version of the app and the system, copy both with one key, and open the licenses of what is in the app |
| A-11 | Choose one of four themes. Every text has a contrast of at least 4.5 to 1 in each. A change shows at once |
| A-12 | Put a picture of one's own behind the stage, the break and the idle screen: JPEG, PNG or WebP, up to 25 million pixels. The app keeps a copy, and dims it until every text has its contrast on every pixel. One that does not open leaves the background as it was, with a message |
| A-13 | The log can be opened and deleted from the settings, together with the problem files |
| A-14 | Choose a background that moves with the instruments of the song, in time with the lyrics. It is off until then, never brighter than `surface`, never gets brighter more than twice in a second, and stands still when the system asks for less motion |

### Microphone, from 0.3 on

| Id | Requirement |
|---|---|
| M-1 | No microphone is used until the user chooses one in the settings. The system asks for the permission only then. After a no, the app works as before and says where to change it |
| M-2 | It listens only while a song plays. Without a speaker the song waits in silence, and the microphone goes on for up to 5 seconds, because that of a wireless headset takes its speaker away for a moment. A song that a guest starts from a phone counts like any other. A sign is there on every screen and in both windows for as long as it listens |
| M-3 | A microphone that goes away never stops the song, and is used again when it is back |
| M-4 | What it hears stays in memory for a moment and is never saved, sent or played |
| M-5 | A song that comes to its end gives an experimental score, for 5 seconds after it: a number up to 100, a kind sentence, and what the number depends on. It compares the voice with the guide melody, in any octave and in the key of the song, and a little early or late costs little. Without a guide melody, or when nobody sang, there is none. Nothing about it shows while somebody sings |
| M-6 | Without a microphone there is no score, and it can be turned off by itself. It is kept only next to the name of a singer, and goes away with the name and with the history |

### First run

| Id | Requirement |
|---|---|
| F-1 | On first launch the user can sing the demo song at once, or add a folder |
| F-2 | No question is asked that has a good default |

### Updates, from 0.2 on

| Id | Requirement |
|---|---|
| U-1 | The app looks for a newer version when it starts and once a day, loads it in the background, and installs it when it closes. Nothing is installed while it is open, and nothing about it covers a song |
| U-2 | It can be turned off, and then nothing goes over the internet by itself. The settings say what is asked and where. In an app that cannot update itself, they say so and what to do |
| U-3 | Only a version whose SHA-256 is right is installed, and on macOS only one with the signature of the same team |
| U-4 | After a download that was broken, cut off or changed, the app stays as it is, and the next look tries again. Without a network nothing is said |
| U-5 | The first start of another version says once, in one line, what is new. A key opens the rest |

### Phones, from 0.3 on

| Id | Requirement |
|---|---|
| P-1 | Guests can search, add songs, see the queue and take back their own songs with a phone on the home network, without an app or an account. The app works the same without it |
| P-2 | It is off at every start, and nothing listens then. The first time, the app says who can use it before anybody can |
| P-3 | While it is on, the settings show a QR code, the address and how many phones there are. The idle screen and the break show a small code, and the stage never does |
| P-4 | One key sends all phones away at once and makes a new code |
| P-5 | It turns off when the network goes, and does not come back by itself. The settings say why, and what to check when a phone does not get through |
| P-6 | No phone makes the lyrics wait. [Phones on the home network](remote.md) has the limits, and what stops somebody who wants to do harm |
| P-7 | When nobody touched the computer and no song was on for 15 minutes, a song from a phone makes no sound. The idle screen says who wants to sing what, and Enter starts it |

### Plugins, from 0.5 on

[Plugins](plugins.md) says how they work.

| Id | Requirement |
|---|---|
| X-1 | A person adds a plugin from a file, turns it on and off, and removes it. The app comes with none, and looks for one on the internet only when somebody opens the market |
| X-2 | A plugin reads kinds of files that the app does not know. Its songs are like every other: search, queue, key, speed, favourites |
| X-3 | One that reads songs sees only the files that it opens. It has no other file, no network and no clock |
| X-4 | Whatever a plugin does, singing goes on and the lyrics stay on time. A file on which it stops or takes too much is skipped with a reason. One that draws too late misses its own picture, and is stopped when that happens again and again |
| X-5 | Before the first use, the app says who made it, what it does, what it may use, and whether Qaraoke checked it |
| X-6 | When a plugin is turned off, its songs stay in the library as out of reach, with everything the user chose for them |
| X-7 | A plugin for API 1 works in every later version |
| X-8 | One without code changes the colours, the typeface, the background, the sounds and some of the words. Every text keeps its contrast. Turning it off brings back what the user had chosen |
| X-9 | One with a script draws a whole stage, a background, or something on top. The app draws the lyrics |
| X-10 | It can do what a person can do with the keys, and nothing that cannot be undone. A key that a person presses wins |
| X-11 | The network, the home network, the phones of guests and what the microphone hears are used only after a yes for this plugin. It never gets another file of the computer or the sound of the microphone |
| X-12 | One key turns all plugins off. After an end that was not normal, the app starts without them once, and says so |
| X-13 | A program on the same computer can hear the same and do the same, after a yes and with a code of 128 bits. Nothing listens until then, and after that only for this computer. The settings say so while it is on. A new code sends every program away. [A program outside](plugins.md#a-program-outside) has the limits |

### Market, from 1.0 on

| Id | Requirement |
|---|---|
| K-1 | The market shows plugins with a picture, who made it, what it does and what it may use. Everything works with the keyboard |
| K-2 | One key tries a plugin for one song. When nobody keeps it, everything is as it was before |
| K-3 | Everything in it is free, has an open license, and is code that a person can read. It has no songs, no places to get them, and no plugin that reads songs |
| K-4 | The app installs only a file with the SHA-256 of the list |
| K-5 | The app asks for the list only when somebody opens the market, and sends nothing with it. Without a network it says so, and what is installed works |
| K-6 | A plugin that turns out to do harm is closed. The app turns it off the next time it sees the list, and says why |

### When something goes wrong

| Id | Requirement |
|---|---|
| D-1 | A log on the computer says which version ran on which system, what went wrong and when. It never grows past 5 MB; the oldest part goes first |
| D-2 | When the app panics and does not recover, a problem file keeps the version, the system, the place in the code and a short problem code such as `QK-7F3A`. The same place in the same version gives the same code |
| D-3 | The next start notices that the last run did not end normally, also when the system, the graphics driver or a power cut ended it, and writes that in the log |
| D-4 | The log and the problem files never hold a song title, an artist, lyrics, a singer's name, or the name of a file or folder. A song is written as its number in the library |
| D-5 | When the log cannot be written, singing goes on |
| D-6 | A person can report a problem. They see the whole report first, and send it themselves: by email, with the form on GitHub, or as text that they copy. It has the version, the system and the problem code, how many plugins were on but not which, and nothing else. The app sends nothing |
| D-7 | A QR code opens the same email on a phone, for a computer without a network |
| D-8 | After a run that did not end normally, one line at the start says so and names the key for the report. It never shows during a song, and never twice for the same crash |

## 4. Quality targets

These are targets until the first measurements. Measure a release build with a generated library of
10,000 songs with their lyrics and write the numbers in the pull request.

| Id | Target |
|---|---|
| N-1 | Launch to a usable picker in 2 seconds or less |
| N-2 | Search results within 50 ms of a key press |
| N-3 | Lyrics within 50 ms of the music after the device setting is right, also after 5 minutes at another speed |
| N-4 | No audio dropout in two hours of play |
| N-5 | 300 MB of memory or less with the bundled SoundFont |
| N-6 | A steady frame rate while lyrics fill. The idle screen draws at most 30 frames a second |
| N-7 | 0.1 opens no network connection. From 0.2 on, only updates do (U-1), and none when they are turned off. From 0.3 on, phones on the home network can connect while somebody lets them (P-2). From 0.5 on, programs on the same computer can connect while somebody lets them (X-13), and a plugin reaches the places that it names, after a yes (X-11). From 1.0 on, the market is asked when somebody opens it (K-5) |

## 5. Privacy

Nothing leaves the computer by itself. There are no usage statistics and no crash uploads. The queue,
the settings, the log, the problem files, the favourites, the history of songs, the names of singers, the words that somebody puts on a MIDI file and the
copy of a background picture stay on the computer, and
the user can delete them. A name can be deleted by itself, and then it is gone from the queue, the history and the summary of
the night too. When the words on a MIDI file are taken away, the settings still have the path of the file. When other
files were under that path, their words stay until they are taken away with those files.

The summary of a night is made from the history and goes away with it. A picture of it is written only when somebody asks
for that, to the place that they choose. From then on it is their file: the app does not know it and does not delete it.

A backup is written in the same way. It has names of people in it, and its first lines say so. It is a text file that is not
encrypted. A name that is deleted later is still in it, and comes back with it.

From 0.3 on, the app can listen to a microphone. It does so only after somebody chose one, and only while a song plays, or
for up to 5 seconds while a song waits because its speaker is gone. A sign is on every screen for as long as it listens. The
sound is worked on in memory and thrown away: it is never saved, sent or played. The settings keep which microphone it is.
What is left of a song is its score, and that is kept only when the song has a singer with a name.

A person can choose to report a problem. They see the whole report first and send it themselves, from
their own mail program or browser.

From 0.2 on, the app asks GitHub for the list of versions, and loads a newer one from there. GitHub sees the address of the
computer on the network, as with every page. The request does not say which version asks. It can be turned off.

From 0.3 on, guests can add songs from their phones. That stays in the home network and is off until somebody turns it on. Everybody
who has the code sees the queue, with the names in it. The name that a guest gives stays
with their songs in the queue. It is kept like one that is typed at the computer once a song was sung with it.

From 0.5 on, a plugin that may use the network can send what it knows to the places that it names: which songs are sung, who
sings, and what guests write on their phones. The app says so before somebody allows it. We get none of it.

From 0.5 on, a program on the same computer that has the code hears who sings and the names in the queue. What it does with them is up to whoever made it. The app
says so before somebody turns that on.

A plugin that draws hears who sings and the names in the queue, and can remember up to 64 KB on this computer. The app says so before it is added. A name that is deleted takes all that a plugin
remembers with that name in it along, and the rest goes with the plugin.

From 0.4 on, somebody can choose a folder that they sync already, to have the same favourites on [several computers](sync.md). It is off
until then. The app writes a file there with the favourites, the history, the names of singers and the settings of songs, and says so
first. The file is packed but not encrypted, so everybody who can open the folder can read it, and so can most services. Who can write there can also take
away what the computers have, and the app says that too. We get none
of it. A name that is deleted is gone from the file of this computer when the app ends, and from the file of another one when the
app was open there. A service may keep deleted files for some weeks.
