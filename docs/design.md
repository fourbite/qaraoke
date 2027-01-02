# Design

Qaraoke is read from a sofa, three metres from a television, in a dark room, by people who are
laughing. Big words, few things on screen, no menus while singing.

## Principles

1. **The words win.** Nothing ever covers the lyrics.
2. **One hand on the keyboard.** Every action has a key, and the common ones need no modifier.
3. **Nothing to learn.** The screen says what the next key does, and stops saying it once you start.
4. **Kind when things go wrong.** Say what happened and what to do, in one sentence.

## Look

Every theme is dark. Colours are tokens in one file, and a theme is nothing but a value for each of them.

| Token | Night | Sea | Forest | Rose | Use |
|---|---|---|---|---|---|
| `background` | `#0B0B12` | `#061420` | `#0A140D` | `#180A12` | Every screen |
| `surface` | `#171722` | `#0E2333` | `#15241A` | `#28141F` | Lists, bars |
| `text` | `#F5F3FF` | `#EEF8FF` | `#F3FBEF` | `#FFF2F6` | Lyrics not sung yet, titles |
| `muted` | `#A3A0B8` | `#93ADBF` | `#9DB3A0` | `#BFA0AE` | Artist, hints, next line |
| `accent` | `#FFB224` | `#2FD0C8` | `#A4D63A` | `#FF8FB4` | Sung lyrics, selection, countdown |
| `danger` | `#FF6369` | `#FF7A73` | `#FF7B6B` | `#FFA24A` | Errors |
| `fireworks` | `#FFB224`, `#FF6369`, `#5CC8FF`, `#B58CFF` | `#2FD0C8`, `#FF7A73`, `#FFC857`, `#7AA2FF` | `#A4D63A`, `#FF7B6B`, `#FFC24B`, `#5FD6C0` | `#FF8FB4`, `#FFA24A`, `#C79BFF`, `#6FCBFF` | Fireworks, one for each in turn |

Night is the one at the start. In Thai they are `กลางคืน`, `ทะเล`, `ป่า` and `กุหลาบ`.

![A song in the four themes](images/themes.png)

- **The icon** is an orange cat that sings, in `accent` on `background`. Its face, open mouth and tail also make the
  letter Q. It is never a microphone. `packaging/macos/icon.svg` is the only drawing: the app on every system and the web
  page take theirs from it.
- **Drawings are flat and our own:** plain shapes with sharp edges, and things from a Thai home, a street or a fair. No glow, no
  gradients, no glass, and nothing from a library. What moves has a reason, such as the music. This holds for our plugins and
  the market too.
- **Type:** Noto Sans Thai for all text, bundled, so that every computer looks the same. Line
  height of at least 1.5, because Thai stacks marks above and below.
- **Lyrics** are as large as fits the longest line of the song, between 6% and 12% of the window
  height. A line that is still too long breaks at a space, never inside a word. When one stretch
  without a space is too wide by itself, that line alone gets smaller, so that no word is cut off.
- **Contrast:** text at least 4.5 to 1. The sung and not-sung colours also differ in brightness, so
  the difference does not rest on hue alone. Tests work both out for every theme.
- **A look** from a [package](plugins.md#a-look) can lie on top of the theme, the picture, the typeface and a few sentences. It keeps the
  rules of this page, and without it everything is as somebody chose it.
- **Your own picture** can be behind the stage, the break and the idle screen, where few and large words are. It fills
  the window and is dimmed until every text of every theme has its contrast on every pixel, also on a white one. A dark
  picture stays as it is.
- **A picture that moves with the instruments** can be there too: five wide shapes on the lower edge, for strings, bass,
  drums, piano and guitar, and the guide melody. Each grows with what is played, at the moment of the lyrics. Their
  colour is between `background` and `surface` and never brighter, so every text has its contrast on them. It is off
  until somebody chooses it. Nothing of it gets brighter more than twice in a second. When nothing plays, and with
  "reduce motion" on, the shapes are low and stand still.
- **Motion** is short and calm. With "reduce motion" on, screens change without sliding and the
  fireworks become a still picture.
- **Sizes:** works from 960 x 600 to a 4K television. Lay out by the space available. Where the app draws the title bar,
  the smallest window leaves 960 x 564 for a screen.

## Screens

### Picker

```text
+--------------------------------------------------------------+
|  Search: ร_                                                   |
+--------------------------------------------------------------+
|  All   Favourites   Sung lately   Sung most   Never sung  ... |
+--------------------------------------+-----------------------+
|  Song title              Artist      |  Queue                |
|> Song title              Artist      |  1  Song title        |
|  Song title              Artist      |  2  Song title        |
+--------------------------------------+-----------------------+
|  Enter add to queue   Cmd+Enter sing now   Tab queue          |
+--------------------------------------------------------------+
```

![The picker while a song goes on and others wait](images/picker.png)

The cursor is always in the search box. After a song was chosen, the next letter starts a new search,
also on the stage. While a song plays, its name and progress stay in a bar at
the bottom, and the queue has only the songs that wait.

Under the search box are the names of six lists: `ทั้งหมด`, `เพลงโปรด`, `เพิ่งร้อง`, `ร้องบ่อย`, `ยังไม่เคยร้อง` and
`ไม่ได้ร้องมานาน`. The open one is in `text` and the others in `muted`. Cmd + 1 to 6 opens them, and so does a click. A search looks inside the open one, and a text
that is left from a song that was chosen goes when a list opens. When a search
finds nothing there, the list offers Cmd + 1, because the song may be in another one. An empty list says how to fill
it. Without any songs, the names are not there.

The last two are for somebody who does not know what to sing: songs that were never sung, and those that were sung
last 30 days ago or more. They have another order each day, so that the same songs are not always on top.

A search also finds words of the lyrics. Songs that have all the words in their title, artist and code come first. Below
them are the ones that need their lyrics, each with a second row for the line that matches, in `muted`. Both rows are one
song for the keys and the mouse, and both have the colour of the selection.

![Songs found by a line of their lyrics](images/lyrics-search.png)

Cmd + D makes the selected song a favourite, or takes that away again. A favourite has a small filled star at the end
of its row, in `accent`, also in the queue. The star of the selected row has the colour of its text.

![The lists, with two favourites](images/lists.png)

A song counts as sung when more than half of it was heard, or when it came to its end. A part that is heard twice counts
once, and a jump leaves out what is in between.

When nobody sings and nobody waits, Enter sings the song at once, and the hint at the bottom says so.
Keys that do not fit in one line at the bottom take a second one, so none is cut off.
A song that somebody chose to sing now opens the stage. The next song of the queue does not take the
picker away from someone who is there.

Cmd + N on a song of the queue opens a field for who sings it, in its row, with at most five names under it. Enter
takes what was typed, or the name that Up and Down selected, and Esc leaves the song as it was. The next songs get the
same name until another one is chosen, and an empty field means nobody in particular, for them too. The name stands
before the title, in `accent`. The names are those of the last three months, the last one first. An older one shows when
it is typed in full.

Cmd + Backspace on a selected name asks once, and the same key again deletes it everywhere: from the names, the queue and
the history. The songs stay.

![The field for a name, with the names of the last months below it](images/singer.png)

Cmd + Shift + N lets singers take turns, and the same key ends that. The head of the queue says so: `คิว  สลับคนร้อง`.
The next song is always of the singer whose last turn is the longest ago. The songs of one singer keep their order, and
those without a name count as one singer. A song that was moved by hand stays where it was put, also one that was moved
before. When turns end, the order stays as it is.

![Singers take turns](images/turns.png)

Cmd + E shows the files that were skipped, each with its reason, in the place of the songs.

![The files that were skipped](images/skipped.png)

The first start of another version says in one line what is new, over the keys at the bottom, and Cmd + U opens the page
with the rest in the browser. The line goes with the next letter or song and does not come again. Only trouble goes before it.

![What is new, after an update](images/updated.png)

Without any songs, two things are in their place, and nothing else is asked: Enter sings the demo song, and
Cmd + O adds a folder. The demo song looks like a selected one, because Enter acts on it.

![The first start](images/first-run.png)

### Stage

The current line sits in the middle and the next line below it in `muted`. The next one moves up a
second before it is sung, or halfway through a shorter gap. Title and artist show for the first 5
seconds, with the key for the page of the song. Who sings stands above them, in `accent`: `ถัดไป พี่เอ`.

Three dots above the line count the singer in, and one goes out each second. They show before the
first word and after 5 seconds or more without words. The line then moves up together with them.

![The stage in the first seconds of a song](images/stage.png)

A new key, speed or place in the song, and the guide melody going on or off, show for 2 seconds at the
top, in the place of the title, and so does a song that becomes a favourite: `คีย์ +2` or `Key +2`, `ความเร็ว 95%` or `Speed 95%`, `0:12 / 3:20`, `เสียงนำ ปิด` or
`Guide melody off`.

![A new key over the lyrics](images/key.png)

From 0.5 on, [scripts](plugins.md#a-script) of plugins can draw around the lyrics. The lyrics stay above all of it. Where that is too bright
behind them or behind the texts at the top, something dark is put there. When a script is stopped, one sentence says so for 6 seconds
in the place of the title: `ปิด รถแห่ ไว้จนกว่าจะถึงเพลงหน้า เพราะวาดช้าเกินไป` or `Parade truck is off until the next song: it draws too slowly`.
The text of an error says nothing to people who sing, so it is only in the settings.

What a script does shows like the same thing from a key: a new key or place at the top. A line that it says stands there for 6 seconds too, behind the name of
its package, so that nobody takes it for a sentence of the app: `รถแห่: ทีมส้มนำ` or `Parade truck: ทีมส้มนำ`.

![A line that a script says over the song](images/script-says.png)

![Two scripts around the lyrics](images/scripts.png)

While the app listens to a microphone, a dot in `accent` stands in the top right corner, with `ฟังอยู่` or `Listening` beside
it in `text`. The word is there because a colour alone says nothing to somebody who cannot tell it apart. It is on every screen
that can be open during a song and in both windows, so nobody has to go anywhere to know. It stands still, because one that
blinks takes the eyes off the words. The dot is alone where the word does not fit into the corner. In the last minutes of the
year that is so, and it stands to the left of the small time.

![The sign on the stage and on the picker](images/listening.png)

### Two displays

The stage can be on a television while the picker stays on the laptop. Its window covers that display and has no
buttons and no frame. A break, the clock of the idle screen and the countdown to the new year show there too, in the
same second as in the first window.

The first window keeps the picker, and its bar has the song that plays or the seconds until the next one. After a
song was chosen, the keys still are for the picker. Esc gives them to the stage and back. Then no row
is bright, and the bottom of the picker has the keys of the stage or of the break. A letter or a click is for the
picker again. A key does the same in both windows. What the stage says about it, such as a new key or a favourite, is on
the television. The settings and the page of the song open in the first one.

Cmd + Shift + F moves the lyrics to the next display, and after the last one back into the first window. Each display
keeps its choice. Without its display, the stage comes back into the first window and the song goes on. It
goes back by itself with the display. When two that were chosen are connected, the first one in the list of the system
has it. The lyrics never cover the picker: when the first window is moved to their display, they come back into it.

![The picker on the laptop and the stage on the television](images/two-displays.png)

### Page of the song

Cmd + I on the stage opens a list of what is seldom changed: the text encoding, and the channel of the
guide melody. It takes the place of the stage, like the picker, so it never covers the lyrics, and the
song goes on. The first words of the song at the top show at once whether the encoding is right. It
closes with its song.

An encoding that does not fit the song changes nothing, and the page says so.

![The page of a song](images/song-page.png)

### Words on a MIDI file

Cmd + K in the picker opens it, and closes it again. While somebody sings, a song opens, a break counts or
a score shows, it does nothing.
Five names at the top say where one is: `เพลง`, `เนื้อ`, `จับจังหวะ`, `ฟังและแก้` and `บันทึก`. The open one is in `text`, the
others in `muted`. Enter goes on, and Esc goes back. Where Enter is for the music, Cmd + Enter goes on, once every piece has
its time.

1. **Song:** Enter asks for a file. The page goes on with the one from last time, and Cmd + O takes another one.
2. **Words:** Cmd + V puts in what was copied. Each line is a row, and each piece in it has a line below it. In the selected
   row a bar shows a place: Left and Right move it, and Space splits there, or joins the two pieces. A piece that was
   split wrongly gets right this way. Cmd + E opens the line in a field, and Enter takes what is in it. Cmd + Backspace takes
   all words away. Words that did not change keep their times, also when all of the text is put in again.
3. **Timing:** the lyrics look as on the stage, with one text size for all lines, and the next piece is underlined. Enter plays from three seconds before it.
   Each press of Space gives the next piece its time, and one that is held down lasts until the key is let go. Up and Down
   choose another line while the music stands still. Backspace takes the times of a line away and goes back to its start:
   the line that was chosen, or else the one that is being tapped, or the line before when nothing of this one is tapped
   yet. Music that plays goes on from there, and music that stands still waits for Enter. Tab is half the speed, and back.
   Left, Right, or another window in front ends a piece that is held, and another window in front also lets the music wait.
4. **Correct:** the same picture, but the colour follows the times. Enter plays from three seconds before the chosen line. Up
   and Down choose a line, Left and Right a piece, which is underlined. While the music plays they first stop it, at the line
   that is heard. Shift + Left and Shift + Right move the piece by 0.05 seconds, and it is heard again at once, from a second
   before it. Cmd + E changes the words of the line. When new words have no time yet, the page goes back to the timing, at the
   first of them. It is a step of its own because in the timing every Space gives a new time.
5. **Save:** three rows, for the title, the artist and the folder. What the file says is in them already. The folder is the
   one with the music file when it is in the library, or else the first one, and Left and Right choose another. The last one is
   the app's own. The sentence about rights stands below them. Enter saves a new `.kar` file, never over another one, and
   Enter again sings it.

The page goes on with the new file the next time. A file whose words all have their times opens at the step where they are
corrected, also when it was changed and not saved yet. So does every `.kar` file that is chosen for the first step.

Cmd + Z takes back every step, also the words. Backspace and Cmd + Z act once, however long they are held down. All of it is kept after each key, for each file. A letter does nothing here,
and neither does the key for the next song, so that a wrong key does not end the work. Settings, a report or the
summary on top let the music wait. A song that starts closes the page.

When another file is under the same path, with music of another length, the page says so over the keys, in the colour for
trouble, until the next step. A file with words of its own shows those. Another one shows a copy of the old words, for somebody who
only cut the end of the music. The work on the old file stays as it was, and is there again with that file. A new song
always gets the music that was opened, also when another file is there by then.

![The file has other music than before](images/other-music.png)

While the work cannot be saved, the page says so over the keys, in the colour for trouble, and not that all is kept. The app
tries again every few seconds, and the line goes away when it worked.

![The words in pieces, and the timing with the next piece underlined](images/tap-words.png)

![A piece that can be moved, and the last step](images/save-song.png)

### Break

When a song has ended and another one waits: the title of the next song in large type, a 10 second
countdown, and two keys: Enter to start now, Space to wait and to count on. When the song has a singer, `ถัดไป พี่เอ`
stands above the title in the place of `เพลงต่อไป`. It takes the place of the
stage. After Cmd + Right in the middle of a song, the next one starts without a break.

![The break before the next song](images/break.png)

![The break before the song of a singer](images/break-singer.png)

Somebody who looks for a song keeps the picker. The bar at the bottom has the next song then, and the
seconds until it starts. While a song that somebody chose instead opens, the bar has that one and `กำลังเปิด` or
`Opening`.

![The picker during a break](images/break-picker.png)

![The picker while another song opens](images/break-opening.png)

### Score

With a microphone, the first 5 seconds after a song have its score: one large number up to 100 in `accent`, and a kind
sentence under it. `ทดลอง` or `experimental` and what the number depends on stand below, in `muted`. Nothing about it shows while
somebody sings, because the words win, and no sentence makes fun of anybody.

![The score of a song, before the next one](images/score.png)

![The same in English](images/score-english.png)

- **In a break** it takes the place of the first half. The 10 seconds count on, the next song, who sings it and its seconds stand in one line at
  the bottom, and Enter and Space do what they always do there.
- **When no song waits** it stands alone. Enter, Space and Esc end it, and a letter goes into the search. After it comes the picker.
- **Nobody is told a bad number.** Under 25 there is no score, and neither when nobody sang, without a guide melody, or after a
  song that was skipped.
- Somebody who looks for a song keeps the picker. On two displays the score is with the lyrics.

### Idle screen

A large clock that moves slowly around the screen to protect the television, and one line that asks for the
name of a song. It comes when nobody sings or waits and nobody touched the app for a minute.
It stays away while a search is typed, from the settings, and as long as there are no songs or there is no sound.
When the sound fails while it is there, it goes by itself and the picker says why.

Under that line it offers a song from the last two lists of the picker, in turns, and another one each minute:
`กด Enter เพื่อร้อง Moon` or `Enter to sing Moon`. Enter sings it. When every song was sung lately, the line is not there.
A long title is cut off, and the clock never moves because of it. On a second display the offer is there only while Enter
is for it, and not while somebody uses the picker.

The song is one to guess when it has a line that says enough. The line stands between the two, in `text` and larger than
the offer, with `เพลงอะไรเอ่ย กด Enter เพื่อร้อง` or `Which song is this? Enter to sing it` below it. After 10 seconds the
offer with the title takes the place of the question. Enter sings the song before that too. Each one stays for a whole
minute, also when the minute of the clock ends earlier. When every song was sung lately, one of all songs is to guess.
In a large library where hardly a song has such a line, a minute can have only the offer.

- **A line says enough** with four words or more. It never has the title in it. Thai has no spaces between words, so a
  dictionary in the app finds them. A line that is too long is cut off.
- **The display stays on** for this. 15 minutes after somebody was there last, everything stands still, and the display
  may sleep. Only the line that asks for a name is left then: a clock that stands still would be wrong, and Enter must not
  sing what nobody sees. Any key brings the app back, and a letter also goes into the search.
- **A song [from a phone](#phones)** ends the rest. `พี่เอ อยากร้อง Moon` or `พี่เอ wants to sing Moon` stands in the place of the
  line to guess, and `กด Enter เพื่อเริ่มเพลง` or `Enter to start the song` below it. After another key it comes back a minute later,
  as long as the song waits.
- **`ทายเพลงบนหน้านาฬิกา`** or `Guess the song` in the settings turns it off. Then there is only the offer, the clock moves
  all night, and the display may sleep at any time.

![A song to guess, before and after its title is there](images/guess.png)

![A song from a phone that waits for an Enter, in Thai and in English](images/song-waits.png)

After a night with three songs or more, a line below that names the key for its [summary](#summary-of-the-night). It
keeps its place while it does not show, for the same reason.

Any other key or the mouse leaves the idle screen, and does nothing else. Only a letter also goes into the search. With "reduce
motion" on, the clock changes its place once a minute.

While [phones](#phones) can join, a small code for them is next to the clock, with `สแกนเพื่อจองเพลง` or `Scan to add a song`
below it. It moves with the clock and goes with it after 15 minutes. The break has the same one in its lower right corner. The stage never
has one. On a second display it is where the clock and the break are.

![The code for phones next to the clock, and in the break](images/phones-invited.png)

![The idle screen, with the small time of the new year in its corner](images/idle.png)

### Summary of the night

Cmd + Shift + S opens it from every screen but the stage, and Esc or the same key closes it. It takes the place of the
stage, and is made to be read from the sofa: the day on which the night began, two big numbers for the songs and for how
long people sang, and at most three lines of names. These are who sang the most songs, in `accent`, and the song that
was sung most, with its artist.

![The summary of a night](images/summary.png)

![The same in English](images/summary-english.png)

![A night with scores](images/summary-scores.png)

- **A night** begins with the first song after six hours without one, so it goes over midnight. It stays until the next
  one begins, also the morning after.
- **What is not known is not there.** Without names there is no line about singers. The song that was sung most is
  there when a song was sung twice or more, because otherwise all of them came once.
- **The best score** of each singer with a name stands below that, the highest first, in at most three lines. The rest is a little
  smaller then. When there is no room for all of them, the lowest are left out.
- **Of two singers** with as many songs, the one who sang longer is there. The time is the part of the songs that was heard:
  what is heard twice counts once, and a pause does not count.
- **Enter saves it as a picture**, a PNG of 1920 x 1080, in the place that somebody chooses. It is the same drawing as
  on the page, without the keys below it.
- It goes when a song starts whose lyrics it would cover, and a letter goes into the search. The clock of the idle screen
  does not come over it.
- With two displays it is on both while nobody sings and no break counts.

### New year

From 23:55 the time left, small, in the top right corner, because the lyrics can reach the bottom of the
window. The last 10 seconds fill the screen with one number at a time. At midnight: the greeting and
the year for 15 seconds, with fireworks. The year comes from the date, never from a fixed text. It is `สวัสดีปีใหม่`
with the year of the Buddhist calendar in Thai, and `Happy New Year` with the common one in English.

A song that is on waits from the last 10 seconds until the greeting is over, and then goes on by itself. One
that somebody paused stays paused. The keys of the stage and of the page of the song do nothing in that time,
because nobody sees them.

Every screen leaves the corner of the small time and of the sign that the app listens free all year, so a long title never reaches it and nothing
moves when it comes.

![The small time in its corner, on the picker and next to a long title on the stage](images/new-year-corner.png)

Cmd + T shows the last 10 seconds and the greeting at any time, and the same key ends that. The real new year
goes first. The settings have it too, and turn the countdown off and on.

No more than two fireworks start in one second, and the screen as a whole never flashes, because quick
flashes are dangerous to some people.

![The small time over another screen, a number, the greeting, and the still picture](images/new-year.png)

### Settings

One page: folders, sound (device, microphone, score, volume, lyric timing, SoundFont), the display of the lyrics, theme, background
picture, countdown, the song to guess, phones, [plugins](#plugins), [programs](#programs), what was sung, backup, other computers, language, updates, and about. Cmd + , opens it on every screen and closes it again, and the song goes on.

Up and down go through the rows. Enter uses the selected one, and left and right change a value: the volume
by 5%, the lyric timing by 0.05 seconds, the display of the lyrics between `จอเดียวกัน` or
`The same display` and the names of the others, and the language between `ไทย` and `English`. Held down, they go on
changing it. A row that is on or off changes once for each press, however long it is held down, because flashing is
dangerous for some people. That goes for the background that moves and for the plugins too.

Each folder has a row with its path and the number of its songs. A path that is too long loses its start, because
its end says which folder it is. A folder inside another one has its own songs in its own row. One that cannot be
reached is in `muted` and says so, and keeps its songs. Enter on a folder asks once, and a second Enter takes it out. Its songs
leave the search and the queue, and the one on the stage is sung to its end. The files stay where they are. Under the
folders, `เพิ่มโฟลเดอร์` or `Add a folder` asks for one, and `ดูใหม่` or `Look again` looks for new, changed and
removed files in all of them. That row says how many songs it has seen so far, and then what it found.

![The question before a folder is taken out, and a folder that is away](images/settings-folders.png)

Below the speakers are the microphones, and `ไม่ใช้` or `Not used` until somebody chooses one. On these rows the bottom of the page
says when it listens. While a song plays, the chosen one has a bar in `accent` that is as long as the voice is loud. Only
the choice makes macOS ask. After a no, the choice stays as it was and the page says where to change it.

Under them, Enter on `คะแนน` or `Score` turns the score off and on. Without a microphone the row says that one has to be chosen first,
and Enter does nothing. On this row the bottom of the page says what a score depends on.

![The row of the score](images/settings-score.png)

![The microphone in the settings while somebody sings, and after a no](images/settings-microphone.png)

Left and right on `ธีม` or `Theme` go through the four themes, and round again. Enter on `ภาพพื้นหลัง` or
`Background picture` asks for a picture, and Cmd + Backspace takes it away. Left and right on that row change between that
picture, or none, and `ขยับตามเพลง` or `Moves with the music`. The own picture is kept for later then, and one that is chosen
there takes its place. The end of the row names both, `Left/Right, เลือกไฟล์` or `Left/Right, choose a file`.
All of this shows at once in every window. The app
keeps a copy, so the original may go away. A picture that is damaged or too big changes nothing, and the page says so.

![The rows of the theme and the picture, after a file that is no picture, in Thai and in English](images/settings-background.png)

![A white picture and a busy one behind the lyrics](images/background.png)

![The picture that moves with the instruments, at two moments and in three themes](images/moving.png)

`อัปเดตเอง` or `Update by itself` is on at first. Enter turns it off and on, and the row says what the app asks for, and
where: `เปิด ถามแค่ GitHub ว่ามีรุ่นไหนบ้าง` or `On. Asks only GitHub for the list of versions`, and off
`ปิด ไม่ใช้อินเทอร์เน็ตเลย` or `Off. Nothing goes over the internet`. Nothing else is said about an update until it is there.

An app that cannot update itself says so there instead, and Enter does nothing on that row:

| The app | Thai | English |
|---|---|---|
| Is on the disk image, or in another place where nothing can replace it | `อัปเดตเองไม่ได้ ย้ายแอปไปที่ Applications ก่อน` | `Not here. Move the app to Applications first` |
| Would not be replaced in Applications either, or is on Windows or Linux | `อัปเดตเองไม่ได้ ดูรุ่นใหม่ที่ GitHub` | `It cannot. Look for new versions on GitHub` |
| Is a second Qaraoke | `ตั้งค่าใน Qaraoke ที่เปิดไว้ก่อน` | `Set in the Qaraoke that was opened first` |
| Was built by somebody | `อัปเดตเองไม่ได้ เพราะแอปนี้สร้างเอง` | `It cannot. Somebody built this app` |

![The row for updates of an app on the disk image, in Thai and in English](images/settings-no-updates.png)

![The row for updates](images/settings-updates.png)

The last rows are about the app: its version, the system, the report of a problem, its log, and the licenses. Enter on
the version or the system copies both in one line. Enter on the log or the licenses opens the folder that has them, in
the file manager of the system. `ลบบันทึก` or `Delete the log` asks once, and a second Enter deletes the log and the
problem files.

![The last rows, with the question before the log is deleted](images/settings-about.png)

Enter on `ล้างประวัติ` or `Clear the history` asks once, and a second Enter clears what was sung. A double click does the same as Enter. Another row or
Esc means no. The favourites stay. On this page Enter and Space act once for each press, however long they are held
down, so that no key answers its own question.

![The question before the history is cleared](images/settings-history.png)

Under it, `เก็บทุกอย่างไว้ในไฟล์เดียว` or `Keep everything in one file` asks for a place and saves a backup there, also while
somebody sings. The row then says how much is in it, and the line at the bottom how many songs were made here. `ใส่จากไฟล์ที่เก็บไว้` or `Bring back from a file` asks for such a file, and
the row says what it has and asks. A second Enter puts it in, and anything else means no. What is here stays, so nothing
more is asked. The theme, the language and the other settings that came along show at once. While somebody sings, it
says to wait for the end of the song. When something does not work, a sentence at the bottom says why.

![A backup after it was saved, in Thai, and the question before one is put in, in English](images/settings-backup.png)

`ใช้กับเครื่องอื่น` or `Other computers` is under the backup. Enter asks for a folder that the person syncs already, with iCloud Drive
or Syncthing for example. The row then says how much would come in from the computers that have it, and the line at the bottom
that the names and the history of this one go along, and that whoever can open the folder can read and delete them. Nothing is written before the second Enter, and another row or Esc means
no. From then on the row has the folder, with `ใช้อยู่` or `In use` behind it.

- **Enter on the folder** asks whether to stop, and a second Enter does. The file of this computer goes, and those of the others
  stay.
- **`ลบทุกอย่างในโฟลเดอร์` or `Delete everything in the folder`** is there only while a folder is in use. It asks once, and then
  deletes the files of all computers. The others stop when they see that.
- **With both questions** the line at the bottom says that the service may keep deleted files for a while.
- **When something does not work,** a sentence at the bottom says so, on this page only. No other screen tells of the folder. A
  file of this computer that could not be deleted is told again after each start until it is gone.
- **`ไม่ต้องลองลบไฟล์เก่าในโฟลเดอร์อีก` or `Stop trying to delete the old files`** is there only while there is such a file. It asks once,
  and says that some may still be in the folder. After the second Enter, nothing is said about them any more.

![The row for files that could not be deleted, in Thai, and its question, in English](images/settings-left-files.png)

![The folder for other computers: the question before it begins, in Thai, and the folder in use, in English](images/settings-sharing.png)

![What helps when this computer has too much to share, in Thai, and when the file of another one is too large, in English](images/settings-too-much.png)

The row of the language is `ภาษา / Language` in both, for somebody who cannot read the one that is on. Until
somebody chooses, the language is the one of the system: Thai on a Thai system, and English on every other. A
change shows at once on every screen, and the song goes on.

#### Phones

`ให้มือถือจองเพลง` or `Songs from phones` lets guests add songs from [their phones](#phone). It is off at every start. The first
time, Enter shows who can use it, and a second Enter turns it on. After that, one Enter does. While it is on, this is above the rows:

- **The code to scan,** dark on white in every theme, and the address to type, with its secret part in `accent`.
- **What to check** when a phone cannot open it, as long as there is none: the same Wi-Fi, the firewall, and a VPN. The app
  cannot see why a phone does not get through.
- **The key for a new code.** Cmd + Shift + P works on every screen. All phones are out at once, and their songs stay. The
  stage says so for 2 seconds, and so does the bottom of the picker.

The row says how many phones are there. One that asked for nothing for two minutes is gone. When the network goes, phones are off,
and the settings say why. They stay off, because the next network may be one with strangers in it.

A song from a phone has the name of its guest in the queue, and goes like any other. While somebody
[puts words on a MIDI file](#words-on-a-midi-file), it waits until that page is closed. When nobody sings and
nothing waits that can be sung, it starts at once. Its stage opens unless somebody was at the computer in the last 10 seconds, is in
the middle of a search, or touches the computer before the song is there. When a song does not open, the next one starts.

When nobody touched the computer and no song was on for 15 minutes, a song from a phone makes no sound by itself: it may be the
middle of the night, and a page can still be open on some phone. It goes into the queue, and the [idle screen](#idle-screen) comes
back, also in the place of the settings, and says who wants to sing what. Enter starts it.

![The settings while phones can join, in Thai and in English](images/settings-phones.png)

Enter on the lyric timing starts its test. The song waits, a drum sounds every second, and a small light at
the top goes on with the lyrics. It never flashes more than twice in a second.

![The settings while the lyric timing is tested](images/settings.png)

![The same in English](images/settings-english.png)

#### Plugins

`ปลั๊กอิน` or `Plugins` says how many are on, and Enter opens their page in the place of the settings. Esc goes back by one step.

- **The list** has two lines for each: its name and whether it is on, and below that what it is, its version, and who made it. What it is can be a look,
  where it draws, both, or the endings that it reads with the number of its songs. Many endings are cut
  short, as in `.lrc .txt +3`. Left and right turn it on and off, and Enter
  opens it. A long name gets smaller until all of it is there. Without any plugin, one line says what they are for.
- **When something of one does not show,** its second line says that instead: `Its stage is off. Boat has that now`, or that only its look
  or only what it draws is on. It names the one that has the stage now, and nobody once that one is off. One that was stopped has `หยุดไว้` or `Stopped` at its end, and below that the reason with the text of the error, until the next song.
- **The last row adds one** from a file. A file can be dropped on the window too, on every screen.
- **Before anything is added,** a page asks. That Qaraoke neither made nor checked the plugin stands at the top, where nothing moves it.
  Below that is what the plugin is, on a line without any word of its own, then its version and maker, what it takes the place of, whether that was from another maker, and what it may use, each in a
  sentence. For a script, it says what it hears, what it can do in the place of the keys, and who loses the stage or the background, or that it stays off as a fifth on top. What no
  version can give yet is marked `ยังไม่มีในรุ่นนี้` or `Not in this version yet`. For a reader, that includes the files next to a song that it gets, and the endings that it takes from another reader. What
  the version before did not want is marked as new. Its own words come last, smaller and in a quiet colour, under
  `ปลั๊กอินบอกเกี่ยวกับตัวเองว่า` or `It says about itself:`. Up and down read on when it is longer than the window. Every question
  starts at its top.
- **Only Enter adds it** and turns it on, when it was not pressed for 0.7 seconds. So neither Space, which pauses a song, nor the Enter
  of the file dialog says yes. Its hint at the bottom is all in `muted` until it counts. Esc, another page or a letter means no.
- **The page of one** has a row for on and off, each of its questions, each thing that it may use, and the last one takes it away.
  A question looks like a row of ours: left and right change a number, a choice or a switch, and Enter writes a text. A yes to
  something it may use can be taken back there, and given again. What no version can give yet says so, and cannot be switched. One with a
  damaged file has only a row to turn it off, while it is on, and the last one.
- **Taking it away** asks once. What was set for it goes, and the songs of a reader stay as files.
- **The bottom** says what is wrong with the selected one: it stopped at too many files, its file is lost, or another one reads the same
  files.

**Cmd + Shift + X** turns all of them off, and on again, on every screen. Each keeps what it has, and shows `พักไว้` or `Paused` until
then. The stage says so in the place of the title, the picker at the bottom, and every other screen in one line at the bottom for 3
seconds. After a run that did not end normally, the app starts like this once, and the picker says so.

![The list, the question before one is added, the page of one, and a file that does not fit, in English and in Thai](images/settings-plugins.png)

![More of it: no plugin yet, a question that just came, an answer, taking one away, another version, all off, the longest texts, the summary, the stage, and the start after a crash](images/settings-plugins-more.png)

![The question before a script is added, the list with one that was stopped and one whose stage is off, the question for a fifth on top, and that one in the list, in English and in Thai](images/settings-scripts.png)

### Report a problem

Cmd + R opens it on every screen and closes it again, and so do its row in the settings and, on macOS, the menu.
Esc goes back to where it was opened. Like the settings, it takes the place of the stage in the first window, and the song goes on.

The top has all that is sent: the address, the subject and the text, with the version, the system, the problem code
when there is one, and how many plugins were on, but not which. Next to it, a QR code opens the same email on a phone. It is dark on white in every theme, because
not every phone reads another one. Below are five rows: an email, the form on GitHub, copy, the known problems, and
where to get help. The app sends nothing itself. The address is always there, for a computer without a mail program.

![The page for a report](images/report.png)

After a run that did not end normally, one line at the bottom of the picker says so, with the key. It is in `text`, not in
`danger`, and goes when somebody types or a song starts. The same crash is told once.

![The line after a run that did not end normally](images/report-line.png)

### A lost speaker

The song waits at its place and goes on by itself with the next speaker. Until then the stage says so at
the top, in the place of the title, and the other screens at the bottom. The stage then names the new
speaker for 2 seconds.

![The stage without a speaker](images/speaker-lost.png)

#### Programs

`ให้โปรแกรมในเครื่องนี้ต่อได้` or `Programs on this computer` lets [a program outside](plugins.md#a-program-outside) hear the songs and act. It is off until somebody turns it on. The
first time, Enter shows what such a program can do, and a second Enter turns it on. After that, one Enter does. It stays on at the next start, because nobody
should have to look after a lamp, and the row says how many programs are in. Two rows are below it while it is on:

- **The address.** Enter copies the code. The code itself is never on the screen, which may be the television.
- **A new code.** It asks first, because every program will need the new one. Then all of them are out at once.

Cmd + Shift + X turns programs off with all plugins, and the row says so. When another program has the port, the row says `เปิดไม่ได้` or `Cannot open`, and below the
rows is what to do.

![The settings while programs can connect, in Thai, and the question before a new code, in English](images/settings-programs.png)

## Phone

What a phone shows after it scans the code. It has the colours of Night and the type of the app, on parts of shadcn/ui, and is
made for one hand and for somebody who has never seen Qaraoke.

- **Two views and no menu:** songs and queue. The search is above both, and typing always leads to the songs. The first 50
  are there before somebody types.
- **One tap on a song adds it.** Its row then has its place, `คิวที่ 3`, in `accent`, and a second tap does nothing for
  as long as the page stays open. A page that was opened again does not know which of the songs in the queue it was. The
  first time, a drawer asks for the name and adds the song after that, or goes away with `ยกเลิก`. The queue has the name and
  a button to change it.
- **No tap is lost.** Somebody can tap on the next song while one is on its way, or while the computer is away. Its row shows
  that it waits, and it is added in its turn. When that does not work, the line above the last one says so.
- **The line at the bottom** says what a guest wants to know most: `เพลงของคุณอยู่คิวที่ 3`, `ใกล้ถึงคิวคุณแล้ว` when one song is
  before theirs, `เพลงต่อไปเป็นของคุณ`, and `ถึงคิวคุณแล้ว`. A screen reader says it when it changes.
- **When something is wrong,** a line above that says what to do, in `danger`. When the computer is away, the page goes on by
  itself once it is back. The line goes away when it is no longer true, such as `มีเพลงรอร้องเต็มแล้ว` once one of the songs
  that waited is on the stage.
- **Thai on a phone in Thai**, and English on every other. The text grows with the one of the phone, and fits at 320 pixels.

![The songs, the drawer for the name, and the queue](images/phone.png)

![The same in English, while the computer is away](images/phone-english.png)

## Web page

[qaraoke.fourbite.dev](https://qaraoke.fourbite.dev), on parts of shadcn/ui. [`site`](../site/README.md) says how it is made.
The first page shows how to use the app as one evening in front of the television, from 19:00 to midnight. It has the
colours of Night and the type of the app in two sizes: very large for what is sung and for the clock, and normal for what
is read.

- **The room stays while the page scrolls.** An uncle in an undershirt sings, a grandmother claps, a girl films with her
  phone, a kid jumps, an aunt dances ramwong, and the cat does not like it. Around them are the Mac on its cable, a fan, a gecko,
  and a calendar that goes from 31 to 1. A phone shows the four on the sofa. The scroll is never held. Each step has a
  clock, one sentence and its keys, next to the television or below it, and leads to its part of the guide.
- **The light is flat:** three shapes with sharp edges on the wall, and the shape of each person a second time, a few
  pixels higher. It is amber, blue or red from step to step. There is no glow, no blur, no shadow, and no purple wall.
- **The first screen** counts in with three dots and fills its two lines once, in under five seconds. Then the room stands
  still until somebody plays the song. Its people and lights then move with the beat, and at midnight once more.
- **A computer gets the download first** and the song second. A phone gets the song first, because the app does not run
  there, and then sends the link to a computer. After the song, the link comes first.
- **The screens are text,** made like the ones above, with made-up songs. Each plays once and stops in its last state. The
  keys at 20:00 work as buttons, and the ones of the keyboard still scroll the page.
- **Only `transform` and `opacity` move,** so that an old phone can follow.
- **Fireworks** are as in the app: 15 seconds, no more than two in a second, and the last ones stay as a still picture.
- **With "reduce motion"** each step is there in its last state and nobody moves. The words of the song still fill.
- **Without JavaScript,** the steps are a list below the room.
- **The questions** stand open below the room, each with its answer. From 768 px on, the answer is beside its question, and
  below that under it.

![The first screen, a step and midnight on a computer, and the same on a phone](images/web-page.png)

## Keys

Keys do not use plain letters, so they work the same with a Thai or an English layout. On Windows and Linux,
Ctrl takes the place of Cmd, also in the texts. The comma is the key that has it in English.

In a break, Enter starts the next song, Space waits or counts on, and Esc goes to the picker and back.

| Key | Picker | Stage |
|---|---|---|
| Letters | Search | Open the picker and search; the song goes on |
| Up, Down | Move in the list | Key up, key down |
| Left, Right | Move in the text | Back, forward 5 seconds |
| Shift + Left, Right | Select text | Slower, faster by 5% |
| Enter | Add to the queue, or sing now when nobody sings or waits, once however long it is held down. In the queue: sing now. Without any songs: sing the demo song. On the idle screen: sing the song that is offered | Start or go on |
| Cmd + Enter | Sing now | |
| Space | A space in the search | Pause, go on, once however long it is held down |
| Tab | Between songs and queue | Guide melody on, off, once however long it is held down, also on the page of the song |
| Cmd + I | | Page of the song, and back |
| Cmd + Right | Next song, or the first of the queue when nobody sings | Next song |
| Cmd + Up, Down | In the queue: move the song | |
| Cmd + Backspace | In the queue: remove the song | |
| Cmd + Backspace on the background picture in the settings | Take the picture away | |
| Cmd + N | In the queue: say who sings the song. Enter takes the name, Esc leaves it | |
| Cmd + Backspace on a name | Delete the name, after one question | |
| Cmd + Shift + N | Singers take turns, or not, once however long it is held down | |
| Cmd + D | The selected song becomes a favourite, and none again, once however long it is held down | The same for the song that is on |
| Cmd + 1, 2, 3, 4, 5, 6 | All songs, favourites, sung lately, sung most, never sung, sung long ago | |
| Cmd + E | Skipped files, and back | |
| Cmd + O | Add a folder | |
| Cmd + U | What is new in this version, in the browser, once however long it is held down | |
| Cmd + T | Try the new year countdown, and end that | The same |
| Esc | Clear the search, then go to the stage | Back to the picker; the song goes on |
| Cmd + Ctrl + F, on Windows and Linux F11 | Full screen | Full screen |
| Cmd + Shift + S | Summary of the night, and back, once however long it is held down. There, Enter saves it as a picture | |
| Cmd + Shift + F | Lyrics on the next display, and back into the first window | The same |
| Cmd + K | Words on a MIDI file, and back, once however long it is held down. [The page](#words-on-a-midi-file) has its own keys | |
| Cmd + , | Settings, once however long it is held down | The same |
| Cmd + Shift + P | While phones can join: all of them are out, and there is a new code, once however long it is held down | The same |
| Cmd + Shift + X | All [plugins](#plugins) off, and on again, once however long it is held down | The same |
| Cmd + R | Report a problem, and back, once however long it is held down | The same |
| Cmd + Q, only on macOS | End the app, without a question | The same |
| Cmd + W, only on macOS | Close the window, which ends the app | The same |
| Cmd + M, only on macOS | Put the window in the Dock | The same |
| Cmd + H, only on macOS | Hide the app; a song goes on | The same |
| Option + Cmd + H, only on macOS | Hide the other apps | The same |

`F1` to `F8` are free for [plugins](plugins.md#what-it-asks-for), on every screen but under the countdown. The app uses none of them, now or later.

These keys work on every screen. The queue is there again after the next start, so nobody is asked before the
app ends. Windows and most Linux desktops have Alt + F4 for this.

macOS has these menus, in the language of the app:

| Menu | Items |
|---|---|
| Qaraoke | `เกี่ยวกับ Qaraoke` `About Qaraoke`, `ตั้งค่า…` `Settings…` Cmd + `,`, `ซ่อน Qaraoke` `Hide Qaraoke` Cmd + H, `ซ่อนแอปอื่น` `Hide Others` Option + Cmd + H, `แสดงทั้งหมด` `Show All`, `ออกจาก Qaraoke` `Quit Qaraoke` Cmd + Q |
| `มุมมอง` `View` | `เต็มจอ` `Full Screen` Cmd + Ctrl + F |
| `หน้าต่าง` `Window` | `ย่อ` `Minimize` Cmd + M, `ปิด` `Close` Cmd + W |
| `วิธีใช้` `Help` | `ปัญหาที่รู้แล้ว` `Known Problems`, `แจ้งปัญหา…` `Report a Problem…` Cmd + R, `ขอความช่วยเหลือ` `Get Help` |

![The first three of these menus on macOS](images/menus.png)

## Title bar

The system draws it, dark on macOS and Windows. GNOME on Wayland leaves it to the app, so there the app has its own: 36 pixels
of `surface` with the name in `muted`, and on the right minimize, maximize and close in `text`. It moves the window, two
clicks make it as large as the display, and the right button opens the menu of the desktop. The edges can be pulled. In full
screen it is not there. All screens are laid out in what is left below it.

## Words

Thai and English, both friendly and short, without exclamation marks. English says it as a friend would, and not
as a computer: `Lost the speaker. The song goes on when there is one`, not `Audio device disconnected`. Titles,
artists, lyrics and the names of speakers and files are never translated.

These are the texts on macOS; a key has its name on the system, the same in both languages.

| Moment | Thai | English |
|---|---|---|
| Empty library | `ยังไม่มีเพลง เพิ่มโฟลเดอร์เพลงของคุณ` | `No songs yet. Add the folder with your songs` |
| Demo song | `ลองร้อง Auld Lang Syne` | `Try singing Auld Lang Syne` |
| Nothing found | `ไม่พบเพลงนี้ ลองพิมพ์ชื่อนักร้องหรือท่อนที่จำได้` | `No such song here. Try the singer or a line you remember` |
| No favourites | `ยังไม่มีเพลงโปรด กด Cmd+D ที่เพลงที่ชอบ` | `No favourites yet. Cmd+D on a song you like` |
| Nothing sung | `ยังไม่มีเพลงที่ร้อง ร้องจบแล้วเพลงจะมาอยู่ที่นี่` | `Nothing sung yet. The songs you sing will be here` |
| Every song was sung | `ร้องครบทุกเพลงแล้ว เพลงใหม่จะมาอยู่ที่นี่` | `You have sung every song. New ones will be here` |
| No song that was sung long ago | `เพลงที่ไม่ได้ร้องเกิน 30 วันจะมาอยู่ที่นี่` | `Songs you have not sung for 30 days will be here` |
| A list whose songs are gone | `เพลงในรายการนี้ไม่ได้อยู่ในคลังแล้ว เพิ่มโฟลเดอร์ของเพลงอีกครั้ง` | `The songs of this list are not here now. Add their folder again` |
| A new favourite, on the stage | `เพิ่มในเพลงโปรดแล้ว` | `Added to the favourites` |
| No favourite any more | `เอาออกจากเพลงโปรดแล้ว` | `No longer a favourite` |
| Before the history is cleared | `ล้างทั้งหมดไหม เพลงโปรดยังอยู่` | `Clear all of it? Favourites stay` |
| How much is in a backup | `เพลงโปรด 12 ร้อง 340 ครั้ง ชื่อคน 5` | `favourites 12, sung 340, names 5` |
| Behind it, after a backup is saved | `เก็บแล้ว` | `Saved` |
| Before a backup is put in | `ใส่ไหม เพลงโปรด 12 ร้อง 340 ครั้ง ชื่อคน 5` | `Add favourites 12, sung 340, names 5?` |
| A backup was put in | `ใส่ครบแล้ว` | `All of it is here now` |
| A backup while somebody sings | `มีคนร้องอยู่ จบเพลงก่อนแล้วค่อยใส่` | `Somebody sings. Bring it back after the song` |
| No backup, or a damaged one | `ไฟล์นี้ไม่ใช่ไฟล์สำรองของ Qaraoke หรือเสียหาย ไม่มีอะไรเปลี่ยน` | `This is no backup of Qaraoke, or it is damaged. Nothing changed` |
| A backup of a newer version | `ไฟล์นี้มาจาก Qaraoke รุ่นใหม่กว่า อัปเดตก่อนแล้วลองอีกครั้ง ไม่มีอะไรเปลี่ยน` | `This is from a newer Qaraoke. Update first, then try again. Nothing changed` |
| No folder for other computers yet | `เลือกโฟลเดอร์ที่ซิงก์อยู่แล้ว` | `Choose a folder that you sync` |
| Before this computer begins to share one | `จะได้เพิ่ม เพลงโปรด 2 ร้อง 34 ครั้ง ชื่อคน 3` | `Comes in: favourites 2, sung 34, names 3` |
| With it, and while a folder is shared | `ชื่อคนและประวัติของเครื่องนี้จะไปอยู่ในโฟลเดอร์ด้วย ใครเปิดโฟลเดอร์ได้ ก็อ่านและลบของพวกนี้ได้` | `Names and history go into the folder too. Whoever can open it can read and delete them` |
| Before the sharing stops | `หยุดไหม ทุกอย่างในเครื่องนี้ยังอยู่` | `Stop? All stays on this computer` |
| The row to delete all of it | `ลบทุกอย่างในโฟลเดอร์` | `Delete everything in the folder` |
| Before that | `ลบไฟล์ของทุกเครื่องไหม ในเครื่องยังอยู่` | `Delete for all? Each computer keeps its own` |
| The row for files that could not be deleted | `ไม่ต้องลองลบไฟล์เก่าในโฟลเดอร์อีก` | `Stop trying to delete the old files` |
| Before that ends | `อาจยังมีไฟล์อยู่ในโฟลเดอร์ เลิกลองไหม` | `Some may still be in the folder. Stop trying?` |
| With both questions | `บริการที่ซิงก์อาจเก็บไฟล์ที่ลบไว้อีกหลายสัปดาห์` | `The service that syncs it may keep deleted files for some weeks` |
| A file of another computer is broken or half there | `ไฟล์ของเครื่องอื่นไม่ครบหรือเสียหาย ไม่มีอะไรหาย จะลองใหม่เมื่อเปิดแอปครั้งหน้า` | `A file of another computer is not whole. Nothing is lost, and the next start tries again` |
| It is from a newer version | `เครื่องอื่นใช้ Qaraoke รุ่นใหม่กว่า อัปเดตเครื่องนี้ก่อน` | `Another computer has a newer Qaraoke. Update this one` |
| It is too large | `ไฟล์ของเครื่องอื่นใหญ่เกินไป เลยไม่ได้อ่าน ถ้าร้องมาเยอะแล้ว สำรองข้อมูลแล้วล้างประวัติในทุกเครื่อง` | `Another computer's file is too large. If much was sung, make a backup and clear the history on each` |
| It is only in the cloud | `ไฟล์ของเครื่องอื่นยังมาไม่ถึง ดูว่าแอปที่ซิงก์ทำงานอยู่ แล้วเปิด Qaraoke ใหม่` | `A file of another computer is not here yet. See if the app that syncs it runs, then open Qaraoke again` |
| The folder is gone, or takes no file | `ใช้โฟลเดอร์นี้ไม่ได้ ดูว่ายังอยู่และเขียนได้ จะลองใหม่เมื่อเปิดแอปครั้งหน้า` | `Cannot use the folder. See if it is there and takes files. The next start tries again` |
| The disk is full | `ยังทำไม่ได้ เพราะบันทึกล่าสุดลงดิสก์ไม่ได้ ดูว่าดิสก์ยังมีที่ว่าง` | `Not now, the last changes are not on the disk. See if it still has room` |
| More than one file can hold | `มากเกินกว่าที่ไฟล์เดียวจะเก็บได้ เลยยังไม่ได้แชร์ สำรองข้อมูลก่อน แล้วล้างประวัติ ซึ่งจะล้างในเครื่องอื่นด้วย` | `Too much to share. Make a backup, then clear the history. This clears it on other computers too` |
| Somebody sings | `มีคนร้องอยู่ จบเพลงก่อนแล้วค่อยเริ่ม` | `Somebody sings. Begin after the song` |
| Everything was deleted on another computer | `เครื่องอื่นลบทุกอย่างในโฟลเดอร์แล้ว ในเครื่องนี้ยังอยู่ครบ ถ้าจะใช้ต่อ เลือกโฟลเดอร์อีกครั้ง` | `Another computer deleted all in the folder. All is still here. Choose the folder again to go on` |
| Not all could be deleted | `ลบไฟล์ในโฟลเดอร์ได้ไม่หมด ลองอีกครั้ง หรือลบไฟล์ที่ชื่อขึ้นต้นด้วย Qaraoke เอง` | `Not all files in the folder could be deleted. Try again, or delete those that begin with Qaraoke` |
| Before a folder is taken out | `เอา Karaoke ออกไหม ไฟล์เพลงยังอยู่` | `Remove Karaoke? The files stay` |
| A folder that cannot be reached | `เข้าไม่ถึง 320 เพลง` | `Away, 320 songs` |
| Looked again, nothing new | `ไม่มีเพลงใหม่` | `No new songs` |
| Scan finished | `เพิ่มแล้ว 320 เพลง ข้าม 4 ไฟล์` | `Added 320 songs, skipped 4 files` |
| First start of 0.3.0, once | `Qaraoke รุ่น 0.3.0 จองเพลงจากมือถือได้ และมีคะแนนให้คนที่ร้องกับไมค์` | `New in Qaraoke 0.3.0: songs from your guests' phones, and a score for who sings with a microphone` |
| First start of a version with only fixes, once | `ตอนนี้เป็น Qaraoke รุ่น 0.3.1 แล้ว` | `This is Qaraoke 0.3.1 now` |
| Song opens | `กำลังเปิด Moon` | `Opening Moon` |
| Output lost | `ลำโพงหลุดการเชื่อมต่อ เพลงจะเล่นต่อเองเมื่อมีลำโพง` | `Lost the speaker. The song goes on when there is one` |
| Another speaker | `ร้องต่อที่ TV` | `Now on TV` |
| No output | `เปิดลำโพงไม่ได้ ตรวจการเชื่อมต่อแล้วกด Cmd+Right` | `Cannot open the speaker. Check its connection, then press Cmd+Right` |
| Sounds of the app missing or damaged | `ไฟล์เสียงเครื่องดนตรีในแอปหายหรือเสียหาย ลง Qaraoke ใหม่แล้วเปิดอีกครั้ง` | `The instruments in the app are missing or damaged. Install Qaraoke again` |
| Bad song | `Moon: เปิดเพลงนี้ไม่ได้ ไฟล์เนื้อเพลงไม่ครบ` | `Moon: This song does not open. A part of the lyrics is missing` |
| No guide melody found | `ไม่พบเสียงนำ กด Cmd+I เพื่อเลือกเอง` | `No guide melody found. Cmd+I to pick one` |
| Wrong encoding | `อ่านเนื้อเพลงแบบนี้ไม่ได้ ใช้แบบเดิมต่อ` | `The lyrics cannot be read this way. They stay as they were` |
| Chosen speaker away | `ลำโพงที่เลือกไว้ ยังไม่ได้เชื่อมต่อ` | `The speaker you chose is not connected` |
| Chosen microphone away | `ไมโครโฟนที่เลือกไว้ ยังไม่ได้เชื่อมต่อ` | `The microphone you chose is not connected` |
| On the rows of the microphones | `ฟังเฉพาะตอนเพลงเล่น และไม่บันทึกเสียง` | `Listens only while a song plays, and never saves the sound` |
| While it listens, on every screen | `ฟังอยู่` | `Listening` |
| The microphone is not allowed, on macOS | `Qaraoke ใช้ไมโครโฟนไม่ได้ เปิดได้ที่ การตั้งค่าของ macOS ในส่วนความเป็นส่วนตัว > ไมโครโฟน` | `Qaraoke may not use the microphone. Allow it in the settings of macOS, under Privacy > Microphone` |
| The same on Windows | `Qaraoke ใช้ไมโครโฟนไม่ได้ เปิดได้ที่ การตั้งค่า > ความเป็นส่วนตัวและความปลอดภัย > ไมโครโฟน` | `Qaraoke may not use the microphone. Allow it in Settings > Privacy & security > Microphone` |
| The system forgot what was allowed | `เลือกไมโครโฟนอีกครั้งเพื่ออนุญาต` | `Choose the microphone again to allow it` |
| No microphone, on the row of the score | `ปิด เลือกไมโครโฟนก่อน` | `Off. Choose a microphone first` |
| A score of 90 or more | `เพราะมาก ร้องถูกแทบทุกโน้ต` | `Wonderful, you hit nearly every note` |
| 70 or more | `เพราะเลย ฟังแล้วอยากร้องตาม` | `Lovely, it makes us want to sing along` |
| 50 or more | `ร้องได้ดี เพลงนี้เข้ากับคุณ` | `Nicely sung, this song suits you` |
| Less than that | `สนุกจัง ขอบคุณที่ร้องให้ฟัง` | `That was fun, thank you for singing` |
| Below every score | `ทดลอง` | `experimental` |
| Below that | `ขึ้นอยู่กับไมโครโฟน เสียงในห้อง และเสียงนำของเพลง` | `It depends on the microphone, the room and the guide melody of the song` |
| Bad SoundFont | `เปิดไฟล์เสียงเครื่องดนตรีนี้ไม่ได้ ใช้ไฟล์เดิมต่อ` | `This instrument file does not open. The one from before stays` |
| Not a picture | `เปิดภาพนี้ไม่ได้ ใช้พื้นหลังเดิมต่อ ลองไฟล์ JPEG, PNG หรือ WebP` | `This picture does not open. The background stays as it was. Try a JPEG, PNG or WebP file` |
| A picture that is too big | `ภาพนี้ใหญ่เกินไป ใช้พื้นหลังเดิมต่อ ลองภาพที่ไม่เกิน 25 ล้านพิกเซล` | `This picture is too big. The background stays as it was. Try one with up to 25 megapixels` |
| A picture that cannot be saved | `บันทึกพื้นหลังไม่ได้ ใช้แบบเดิมต่อ ลองดูว่าดิสก์ยังมีที่ว่าง` | `Cannot save the background. It stays as it was. See if the disk still has room` |
| Before phones can join for the first time | `ทุกคนใน Wi-Fi เดียวกันที่มีโค้ดจองเพลงได้` | `For everyone in this Wi-Fi with the code` |
| Phones can join | `เปิด มีมือถือ 3 เครื่อง` | `On, 3 phones` |
| No phone has come | `มือถือเปิดไม่ได้? ดูว่าใช้ Wi-Fi เดียวกับคอมพิวเตอร์ ไฟร์วอลล์ให้ Qaraoke รับการเชื่อมต่อ และปิด VPN แล้ว` | `A phone cannot open it? See that it has the same Wi-Fi as this computer, that the firewall lets Qaraoke take connections, and that no VPN is on` |
| A new code | `มือถือทุกเครื่องออกแล้ว มีโค้ดใหม่` | `All phones are out. There is a new code` |
| No network for phones | `คอมพิวเตอร์ยังไม่ได้ต่อ Wi-Fi หรือเน็ตบ้าน ต่อแล้วเปิดให้มือถือจองอีกครั้ง` | `This computer is in no home network. Connect it to your Wi-Fi, then turn phones on again` |
| No network that is surely the one at home | `ไม่แน่ใจว่าเน็ตไหนคือเน็ตบ้าน ปิด VPN แล้วต่อ Wi-Fi หรือสายแลนกับคอมพิวเตอร์โดยตรง จากนั้นเปิดอีกครั้ง` | `It is not clear which network is yours. Turn off any VPN, connect this computer itself to Wi-Fi or a cable, then turn phones on again` |
| The system does not let phones in | `เปิดให้มือถือจองไม่ได้ ดูว่าไฟร์วอลล์ให้ Qaraoke รับการเชื่อมต่อ แล้วลองอีกครั้ง` | `Phones cannot join. See that the firewall lets Qaraoke take connections, then try again` |
| The network goes while phones are there | `Wi-Fi หลุดหรือเปลี่ยนไป จึงปิดการจองจากมือถือ ต่อแล้วเปิดอีกครั้ง` | `The Wi-Fi went away or is another one, so phones are off. Connect it, then turn them on again` |
| The switch for programs, the first time | `โปรแกรมที่มีโค้ดจะรู้ชื่อคนร้องและสั่งเพลงได้` | `One with the code hears who sings and can change the songs` |
| Programs are in | `เปิด มี 2 โปรแกรม` | `On, 2 programs` |
| The port for programs is taken | `โปรแกรมต่อไม่ได้ เพราะพอร์ต 5273 ไม่ว่าง ปิดโปรแกรมที่ใช้พอร์ตนี้ แล้วปิดและเปิดสวิตช์อีกครั้ง` | `Programs cannot connect, because port 5273 is taken. Close what uses it, then turn this off and on again` |
| The code for programs is selected | `ใครมีโค้ดนี้ก็สั่งเพลงได้ ใส่เฉพาะในโปรแกรมของคุณ` | `Whoever has this code can change the songs. Put it only into your own programs` |
| A new code for programs, before it is made | `ต้องใส่โค้ดใหม่ในทุกโปรแกรม` | `Every program will need the new code` |
| Test of the lyric timing | `กด Left/Right จนไฟกะพริบพร้อมเสียงกลอง` | `Press Left/Right until the light blinks with the drum` |
| Only one display, in the settings | `จอเดียวกัน เพราะต่ออยู่จอเดียว` | `The same display, there is no other` |
| Next song, on the picker | `เริ่มใน 8 วินาที` | `Starts in 8 seconds` |
| Who sings next | `ถัดไป พี่เอ` | `Next up พี่เอ` |
| Before a name is deleted | `ลบชื่อ พี่เอ ทุกที่ไหม` | `Delete พี่เอ everywhere?` |
| After a run that did not end normally | `ครั้งก่อน Qaraoke ไม่ได้ปิดตามปกติ กด Cmd+R เพื่อแจ้งปัญหา` | `Last time, Qaraoke did not close as usual. Cmd+R to report it` |
| The same with plugins, each time | `ครั้งก่อน Qaraoke ไม่ได้ปิดตามปกติ รอบนี้เลยปิดปลั๊กอินไว้ กด Cmd+Shift+X เพื่อเปิดกลับ` | `Last time, Qaraoke did not close as usual, so plugins are off. Cmd+Shift+X turns them on` |
| No plugin yet | `ปลั๊กอินเพิ่มหน้าตาหรือเวทีใหม่ หรือเปิดเพลงจากไฟล์แบบอื่น` | `A plugin adds a new look or a stage, or opens songs in other kinds of files` |
| Before one is added | `Qaraoke ไม่ได้ทำและไม่ได้ตรวจปลั๊กอินนี้ เพิ่มเฉพาะเมื่อเชื่อใจคนที่ให้มา` | `Qaraoke neither made nor checked this plugin. Add it only when you trust where it is from` |
| Before a script is added | `จะรู้ชื่อเพลง เนื้อเพลง ชื่อคนร้อง คะแนน และคิว ค้นเพลงทั้งหมดได้ และจำสิ่งที่รู้ไว้ได้` | `It hears the title, the words, who sings, the score and the queue. It can search all songs, and remember what it hears` |
| What it does, on the next line | `จะเข้าคิวได้ครั้งละไม่เกิน 3 เพลง หยุดเพลง ข้ามเพลง ไปช่วงอื่นของเพลง เปลี่ยนคีย์ ความเร็ว และเสียงนำ ขึ้นข้อความ และเล่นเสียงได้ แต่ถ้ามีคนกดปุ่ม คนกดชนะเสมอ` | `It can have up to 3 songs in the queue, pause, skip, go to another place in the song, change the key, the speed and the guide melody, say a line and play a sound. Whoever presses a key wins` |
| The same for a fifth on top | `มีปลั๊กอินวาดทับด้านบนครบ 4 ตัวแล้ว เพิ่มได้ แต่ตัวนี้จะปิดอยู่จนกว่าจะปิดตัวอื่น` | `Four plugins draw on top already, so this one stays off until you turn one of them off` |
| A fifth script on top | `มีปลั๊กอินวาดทับด้านบนครบ 4 ตัวแล้ว ตัวนี้เลยปิดอยู่ ปิดตัวอื่นก่อน แล้วค่อยเปิดตัวนี้` | `Four plugins draw on top already, so this one is off. Turn one of them off first` |
| A script that was stopped, in its row | `หยุดไว้จนกว่าจะถึงเพลงหน้า เพราะวาดช้าเกินไป` | `Stopped until the next song: it draws too slowly` |
| All plugins off | `ปิดปลั๊กอินทั้งหมดแล้ว กด Cmd+Shift+X เพื่อเปิดกลับ` | `All plugins are off. Cmd+Shift+X turns them on again` |
| All plugins on again | `เปิดปลั๊กอินกลับแล้ว` | `The plugins are on again` |
| Another version of a plugin | `รุ่น 2 มาแทนรุ่น 1 แล้ว` | `Version 2 took the place of 1` |
| A plugin that takes too much | `หยุดอ่านแล้ว เพราะใช้เวลาหรือหน่วยความจำมากเกินไปหลายไฟล์ติดกัน ปิดแล้วเปิดเพื่อลองใหม่` | `It stopped, because it took too much time or memory for many files in a row. Turn it off and on to try again` |
| A file that is no plugin | `ใช้ปลั๊กอินนี้ไม่ได้ ไฟล์นี้ไม่ใช่ปลั๊กอิน หรือเสียหาย ปลั๊กอินลงท้ายด้วย .qaraoke หรือ .wasm` | `Cannot use this plugin. The file is no plugin, or is damaged. Plugins end in .qaraoke or .wasm` |
| Before the log is deleted | `ลบทั้งหมดไหม รหัสปัญหาจะหายไปด้วย` | `Delete all of it? Problem codes go too` |
| Above a report | `ทั้งหมดที่จะส่ง แอปไม่ส่งเอง คุณเป็นคนส่ง` | `This is all of it. Qaraoke sends nothing, you do` |
| Idle screen | `พิมพ์ชื่อเพลงเพื่อเริ่มร้อง` | `Type the name of a song to start singing` |
| Under a line of a song, on the idle screen | `เพลงอะไรเอ่ย กด Enter เพื่อร้อง` | `Which song is this? Enter to sing it` |
| A song on the idle screen | `กด Enter เพื่อร้อง Moon` | `Enter to sing Moon` |
| A song from a phone after everything rested | `พี่เอ อยากร้อง Moon` | `พี่เอ wants to sing Moon` |
| The same for a song without a singer | `Moon รออยู่ในคิว` | `Moon waits in the queue` |
| Below that | `กด Enter เพื่อเริ่มเพลง` | `Enter to start the song` |
| The key for the summary, on the idle screen | `กด Cmd+Shift+S เพื่อดูสรุปการร้อง` | `Cmd+Shift+S to look back at the night` |
| Above the summary | `ค่ำคืนแห่งเสียงเพลง` | `A night of songs` |
| The summary is saved as a picture | `บันทึกภาพแล้ว` | `The picture is saved` |
| It cannot be saved | `บันทึกภาพไม่ได้ ลองเก็บไว้ที่อื่น หรือดูว่าดิสก์ยังมีที่ว่าง` | `Cannot save the picture. Try another place, or see if the disk still has room` |
| Putting words on a MIDI file, without a file | `เลือกไฟล์ MIDI ของเพลงที่ยังไม่มีเนื้อ` | `Choose the MIDI file of a song without words` |
| The same without words | `คัดลอกเนื้อเพลง แล้วกด Cmd+V ที่นี่` | `Copy the words, then press Cmd+V here` |
| Nothing to paste | `ยังไม่ได้คัดลอกเนื้อเพลง คัดลอกแล้วลองอีกครั้ง` | `There are no words to paste. Copy them and try again` |
| Too much to paste | `ยาวเกินไปสำหรับหนึ่งเพลง คัดลอกมาแค่เนื้อของเพลงนี้` | `That is too long for a song. Copy only the words of this one` |
| Every piece has its time | `ครบทุกคำแล้ว จังหวะที่จับไว้ไม่หายไปไหน` | `Every word has its time, and all of it is kept` |
| The work on it cannot be saved | `บันทึกไม่ได้ ถ้าปิดแอปตอนนี้ งานที่ทำไว้จะหาย ลองดูว่าดิสก์ยังมีที่ว่าง` | `Cannot save. Your work is lost if the app closes now. See if the disk still has room` |
| Another file is in the place of the one with the work | `ไฟล์นี้เป็นเพลงอื่นแล้ว งานของไฟล์เดิมยังอยู่ ถ้าจะทำต่อ ให้เอาไฟล์เดิมกลับมาไว้ที่เดิม` | `This file has other music now. Your work on the old one is kept. Put that file back to go on with it` |
| Words were changed, and some are new | `คำใหม่ยังไม่มีจังหวะ กด Enter แล้วจับจังหวะตรงที่ขีดเส้นใต้` | `The new words have no time yet. Press Enter, and tap the underlined ones` |
| Before a song is saved | `ร้องกันเองที่บ้านได้เลย แต่ถ้าจะแบ่งให้คนอื่น ต้องเป็นเพลงที่คุณแต่งเองหรือมีสิทธิ์แบ่งเท่านั้น` | `Sing it at home as you like, and share only what you wrote or may share` |
| It is saved | `บันทึกแล้ว เพลงนี้อยู่ในรายการเพลงแล้ว` | `Saved. The song is in your list now` |
| It has no title | `ใส่ชื่อเพลงก่อน` | `Give the song a title first` |
| The name of its file is taken | `โฟลเดอร์นี้มีไฟล์เพลงชื่อนี้แล้ว เปลี่ยนชื่อเพลง แล้วบันทึกอีกครั้ง` | `This folder has a file for a song with that name. Change the title, and save again` |
| All of its words are on the first tick | `ทุกคำอยู่ตรงต้นเพลงพอดี กลับไปเลื่อนคำให้ช้าลง แล้วบันทึกอีกครั้ง` | `Every word is at the very start. Go back, move them later, and save again` |
| It cannot be saved | `บันทึกเพลงไม่ได้ ลองเลือกโฟลเดอร์อื่น หรือดูว่าดิสก์ยังมีที่ว่าง` | `Cannot save the song. Try another folder, or see if the disk still has room` |
| Midnight | `สวัสดีปีใหม่` | `Happy New Year` |
| The year at midnight | `2570` | `2027` |
