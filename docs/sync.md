# The same favourites on two computers

ใครมีคอมสองเครื่อง จะให้เพลงโปรด ประวัติ และการตั้งค่าเหมือนกันทั้งสองเครื่องได้ แบบที่เสนอคือใช้โฟลเดอร์ที่ซิงก์กันอยู่แล้ว เช่น iCloud Drive หรือ
Dropbox ไม่ต้องมีบัญชีของเราและไม่ต้องมีเซิร์ฟเวอร์ ไม่เปิดใช้ก็ร้องได้เหมือนเดิมทุกอย่าง

**The folder is in the app from 0.4 on.** This page was the proposal for [#82](https://github.com/fourbite/qaraoke/issues/82),
and was agreed on there: the folder, no server and no sign-in, and names go along. It compares both, and says how the folder
works. [Formats](formats.md#the-file-for-other-computers) has the file itself.

## What was agreed on

**Build the folder. Do not build the server now.** The folder does what most people with two computers need. It costs
nothing, and we never hold the names of people or what they sang. The server would use the same files, so nothing of the
folder is thrown away if people ask for a server later.

| | A folder that syncs already | A server of ours, with Fourbite ID |
|---|---|---|
| What a person needs | A service for files on both computers, such as iCloud Drive, OneDrive, Dropbox or Syncthing | An email address |
| Setting it up | Choose the same folder on each computer | Sign in on each computer, and type a code from the first one |
| Where the data is | On the computers, and at the service that the person chose | On the computers, and at Cloudflare in our account |
| Who can read it | The person, everybody they share the folder with, and usually the service | The person. We see [a little](#who-can-read-it) |
| Costs us a month | $0, also with ten times the people | About $0 for 1,000 people and $18.50 for 10,000, and the work of running it |
| Connections of the app | None. The service makes its own | To two addresses, only when signed in |
| How it is deleted | A person deletes the files | A person deletes the account, and we have to make sure that all of it goes |
| When we stop | Nothing breaks | Everybody who uses it has to be told first |
| Weak point | Two computers with no service in common need one first | We look after the data of other people for as long as it runs |

The [backup](architecture.md#backup) is there already, and is enough to move to a new computer. It does not keep two
computers the same: somebody has to carry the file each time, and what was taken away on one computer comes back from the
other.

## What is kept the same

| Goes along | Stays on its computer |
|---|---|
| Favourites | Songs, also the ones made here |
| The history, with names and scores | The folders of the library |
| The names of singers | The queue |
| The settings of each song | The speaker, the volume, the lyric timing of a speaker, the microphone |
| Not yet: language, theme, countdown, the song to guess, whether there is a score, the moving background | Plugins, the picture behind the stage, updates |

A song is known by what is in its files, as in a backup. What belongs to a song that is not on this computer waits until it
comes. The list of settings is not quite that of a backup, which has the volume too. Songs never go along, in either way of
doing it: we do not want to hold or pass on files that may belong to somebody else.

## Coming together

This part is the same for the folder and the server.

**Each computer writes one file, its own, and only reads the others.** So two computers never write the same file, and a
service has no conflict to solve. The file has everything that this computer knows, also what it learned from the others. It
is made like a backup: JSON, with lines for people at its start and a format number, but packed with gzip.

`Kept::put_together` puts two backups together today. It only adds, so a favourite that was taken away would come back from
the other computer. The files need a little more than a backup for that:

- **Numbers in place of a clock.** Clocks of computers are wrong. What changed on a computer between two looks at the folder is
  one *write*, and each new favourite is one of its own. It has the id of the computer, a number that is one higher than every number that this computer has seen, and
  a random mark. Each file has the list of all writes that it has seen. So it is known whether a change was made after
  another one was seen, or while the two were apart.
- **Taking a favourite away** takes away only what was seen by then. When it was marked on the other computer while they were
  apart, it stays a favourite.
- **A setting** goes by the highest number, and with the same number by the computer whose id comes later. So a change that
  was made after seeing the other one always wins, and any number of computers in any order choose the same. When it was
  changed on two while they were apart, one of the two values is lost. Settings from before a computer had a folder have the
  number 0, so one that comes along late does not undo newer ones. That is so too when the song is read only later, as after
  an update or on a drive that was away. Settings that come out of a backup have it as well.
- **A setting of a song that was edited** moves along to the new file, and keeps the write that it had. Nobody chose it anew. So
  it gives way to what somebody chose after seeing it, whichever computer gets the edited file first. For this, each computer
  remembers for which song its settings were shared. What somebody chooses is not shared yet, and gets a new write.
- **A file that only got another name** looks the same at its path as one that was edited. So each computer remembers which song was
  at which path at the last look. When the song of before is at a new path now, or the one that is there now was here already under
  another name, nobody edited anything: each song has the settings that are shared for it, and no hint is noted. So songs can swap
  their names or get new numbers. Who makes a copy of the old file beside an edited one finds the settings at the old one. A copy
  that was there before says nothing, and both have the settings then. A file that another song replaces, with the song of before
  gone, cannot be told from an edit when the other song is new here.
- **An edit and a new name in one step** leave the key and the entry waiting at the old song. Nobody saw the edited song at the
  name from before, so nothing says that the two belong together.
- **A file that is there and cannot be read,** such as one that is only in the cloud, can have the song of before by now. It is known by
  the size and the time of its files, which stay when they only get another name. What belongs to the song waits for it then, and
  does not go to the one that got its name. Any other file that cannot be read holds up nothing, or one broken file would keep
  every edit from the others. So each computer remembers which files it could not read at the last look, and for which of them a
  song waits. All others are old copies, or songs that only have the same size and time, also when they could be read by then. A
  service that gives the files another time hides the song, and that looks like an edit. So does a song that came since the last
  look, and one that got the name of a file with the same size and time.
- **A backup, and the end of the sharing,** do first what the next look would do, without the others. So both have everything at its
  song, also when files swapped their names a moment before. They cannot wait for a scan or for a drive that is away: what
  looks like an edit by then counts as one, so that an edited song never loses what it has. Who stops and begins again before the
  scan is over can find an entry of an edited song at another one. And when two files swapped their names, a song can have the key
  of the other one after that.
- **While a scan goes on,** nobody can say which songs are gone: the next file may have one under another name. So nothing is taken
  for an edit until every folder was scanned once since the start and no file in them is still written to. The same goes for files on
  a drive that is away. What is new elsewhere comes in at once. What is open stays as it is until the first look after that, also
  when the app closes before.
- **A backup that is brought back** before the next look puts each shared setting at its song first, by the same rules. So what it has
  for a song is not lost when that one just got the name of another. It cannot wait for a scan or for a drive either. When the
  files get other names again before the look, every key shows at the wrong song until then, also after an empty backup. The look puts
  the shared ones at their songs again, also when the names only went back. What the backup brought stays at the name.
- **A setting that was not shared yet** belongs to the path. When the files swap their names before the next look, it stays at the name.
- **A favourite** goes with its song when files only get other names, and an edited song stays one, by the same rules as a setting. But
  the edited one gets another write: a computer that knew the old write, and not the edited song, would count as having taken it
  away. That write is made from the old one and the edited song, so it is the same on every computer. Who takes the mark away from the
  edited song takes it away for everybody who makes the same edit later, but not for somebody with a mark of their own that was not seen yet. A mark is written down for the others at the moment when somebody makes it, and the library remembers for which song it
  was. So a name that changes before the next look does no harm, also for songs that came since the last one. The
  favourites of a backup are written down when it is brought back. Three things between two looks still end in another way:
  - A marked song is deleted, and one that came since the last look gets its name. That looks like an edit, so it becomes a favourite.
  - Files get other names, a favourite is taken away, and its file gets the old name back. Then it is a favourite again.
  - An edited song that has a copy of the old file beside it, which was not there at the last look, is no favourite any more. The
    copy is. So is the old file when somebody makes a copy of it, marks the copy and edits that.

  And one that takes longer: a favourite is edited twice on one computer, with a look in between, and is taken away. Another
  computer that gets only the last file makes it a favourite again.

  Without a shared folder there is no last look to compare with, and a favourite stays at the name of the file.
- **An entry of the history** is known by its song and second, as in a backup, and also has its write. Entries from before have
  none and go by song and second alone. The song is what was in its files before somebody edited them, or when the entry was
  first shared. So it stays the same entry on every computer, and a backup says by which song it is known.
- **Where to show an entry of an edited song** is a hint beside it: what the computers saw in the file later, each with a
  number that says which came last. It is only added to, so two computers that edited a song in two ways do not take turns. A
  computer that has only the edited file shows the entry there, also when it joins after the edit. When the file comes later,
  the entry waits for the last edit. Who then gets the file from before the edit sees the entry there after the next look, and
  not at the edited one any more. So the order in which files come changes nothing. The hint goes when the entry goes. New
  hints are noted, and taken from others, only while the file of this computer is at most half full with them. When an edit
  that is known was at the path at the last look, that one tells whether the file was edited again or only moved. So an entry
  stays with an edited song whose file gets another name, also when a song that nobody knew gets the name of before. And when
  another song was saved over a file by mistake and the right one came back, a later edit of that one is noted. Without room
  for the hints of another computer, the rest of its file comes in alone, so they never keep a favourite or an entry from
  anybody.
- **Clearing the history** works like taking a favourite away. For the entries without a write, it writes down a short number
  made from the song and the second. What was sung on the other computer and not seen here yet stays.
- **A name has a random id,** and the history has the id and not the name. When a name is deleted, only its id is kept as
  deleted. A name that was typed on both computers has two ids, and all that were seen go. One that was typed on another
  computer and not seen here yet comes in with it, and has to be deleted again.
- **A song that was never read** has no SHA-256 yet and is known only by its path. What belongs to it goes along once it was
  read.

"Without losing anything" means: every favourite, every entry of the history and every name of both computers is there,
unless somebody took it away. Only when one setting was changed on both can one of two values stay.

**The first time** nothing is taken away, so both computers have everything of both. That is so also for an old entry of the
history that was cleared on the others before this computer came along: it is there again on all of them. The app says first
how much will come in, as before a backup.

**What was taken away**, and a new favourite, is written down at the moment when somebody does it. The app never finds out by comparing: a song whose
file was edited, or whose drive is gone, would look the same.

**When it happens:** at the start of the app and at its end. Files are read, checked and put together in the background.
Putting a backup in closes the library for a moment today. That is not good enough here: the finished change has to go in
through the storage thread, while the library is open and no song is on. Nobody waits for any of it before they sing.

**A file is untrusted,** as a backup is. The limit for its size counts after it is unpacked, so a small file cannot ask for
all memory. A number is never higher than there are writes, and what a file takes away has to be in its list of writes. A
file that is broken, half there or too large is left alone and tried again later. One of a newer version is left alone too,
and the settings say to update. The files come in one after the other, and [none may fill all the
room](formats.md#limits), so one of them stops neither the others nor this computer.

**When a file is full,** nothing is shared any more, and all stays on each computer. At home that takes 50 years, in a bar with 100
songs a day [5 to 6](formats.md#limits). The settings say what helps: a backup, and then clearing the history. That clears what the
other computers have shared too, at their next look.

## A folder

In the settings, under the backup, a person chooses a folder. On the other computer they choose the same one. That is all.

- **In it** is one file for each computer, such as `Qaraoke 7f3a91c2.sync`, and a small [notice](#how-it-is-deleted) after
  everything was deleted, such as `Qaraoke deleted 0b52e6aa.sync`. The app goes by these names and never opens, changes or
  deletes another file there. The number always has a letter in it, so that a date in the name of somebody's own file is not
  taken for one.
- **The case of a name does not matter.** macOS and Windows take `QARAOKE 7F3A91C2.SYNC` for the same file, and macOS also takes
  a few other signs for a letter, such as `ſ`. When somebody put such a name there first, our file gets it. So it is read and
  deleted under every one of them. Where the two are two files, ours is the one that is read.
- **The files that were good before are read first,** in the order in which they became good. Only 50 are read, and all have to
  share the room, so made-up files could crowd out the others. The library remembers up to 50
  numbers, and none goes for a newer one, also when its file is broken, only in the cloud or not there at all. So 50 numbers of
  files that are gone leave no place for a new one, until somebody stops and chooses the folder again.
- **Not everybody is safe from being crowded out.** A computer that is new in the folder is not until the others have read its file
  once. A file that became good earlier can still grow and take the room of a later one. And packed files of more than 1.2 MB, which
  take many years of singing, get their room in any order while they are read.
- **It is written under another name first,** with `.part` at its end, and then gets its own, so a service does not send half
  of it.
- **A service may keep a file only in the cloud** until somebody opens it. Opening it can take long, or never end without a
  network. So each file is read on a thread of its own, and after 30 seconds the app goes on without the ones that are not
  there. They come in at another start.
- **A folder may never answer,** as on a drive whose network is gone. Its list and its files have the same 30 seconds together, and
  so has each change: writing, stopping and deleting. After that the app says so, and another folder can be chosen. Nothing can end
  such a change, so it is still done when the folder answers later, and until then nothing else is changed in that folder. So
  a deletion that the app gave up on can still end the sharing of somebody who chose the folder again meanwhile. When
  the app ends before, only the own file is tried again, at a later start.
- **A copied or restored computer** goes on with an id and numbers that were used already. The random mark tells its writes
  from the others with the same number, so nothing is taken for something that is known. When a computer sees a write with
  its id that it did not make, it takes a new id, so that two do not write one file. It deletes the file that it had, after
  all of it is in the new one. Should the other computer still use that one, it writes it again.
- **A service may set a file aside** when two computers wrote it, such as `Qaraoke 7f3a91c2 (conflicted copy).sync`. Such files are
  not read. They have names in them too, so they are deleted together with the file that they were made from.
- **When the folder is not there,** the app goes on, says so in the settings only, and tries again at the next start.
- **A USB stick** works as well, and so does a folder on a network drive.

iCloud Drive comes with macOS and OneDrive with Windows, and each has a program for the other system. Dropbox and Syncthing
run on macOS, Windows and Linux. Syncthing needs no account and no server. We name none as tested until somebody has done it by
hand.

## A server

This is what it would be, so that the two can be compared. It would come only after another decision.

**It keeps the same files, sealed.** The first computer makes a random key and shows it as a code. A person types it on the
second computer once. The key never goes to the server. When it is lost, nothing else is: every computer still has
everything, and the first one makes a new key and sends its file again.

- **Signing in** opens [Fourbite ID](https://id.fourbite.dev) in the browser, and comes back to an address that only this
  computer can reach (OpenID Connect with PKCE, so the app has no secret inside). The app asks for `openid` and
  `offline_access` only, and not for the name or the email address. What it gets is kept in the keychain of the system.
- **Our part** is a Cloudflare Worker with four requests (list, read, write, delete) and an R2 bucket. A person has at most
  10 files of 5 MB. It checks the token of Fourbite ID and uses its `sub` as the name of the folder.
- **Signed out,** which is how the app starts, no connection is opened. A test holds that: an app that never signed in and is
  used in every way must not ask for a single one.

### What it costs

We do not know how many people there will be: the first version is not out. These numbers count 1,000 people as now, each
with two computers and 8 evenings a month, and 10 looks an evening. A look lists the files, reads one and writes one. That is
more than the app would do.

| A month | 1,000 people | 10,000 people |
|---|---|---|
| Requests to the Worker | 480,000. Free up to 100,000 a day, and 8 evenings on the same days make 60,000 | 4.8 million: the paid plan, $5, which has 10 million |
| Lists and writes in R2 | 320,000. Free up to 1 million | 3.2 million: 3 million to pay when rounded up, $13.50 |
| Reads in R2 | 160,000. Free up to 10 million | 1.6 million, free |
| Stored | 0.2 GB. Free up to 10 GB | 2 GB, free |
| **Together** | **$0** | **$18.50** |

The prices are those of [Workers](https://developers.cloudflare.com/workers/platform/pricing/) and
[R2](https://developers.cloudflare.com/r2/pricing/) on 31 December 2026. A file is counted with 100 KB. With made-up data, a
year of 10 songs a day came to 76 KB packed, and five years to 344 KB. With 344 KB, 10,000 people store 7 GB, which is still
free.

Not in the table: Fourbite ID sends an email for a sign-in, and how many it may send a day has to be enough for two of each
new person. And the largest cost is not money. Somebody has to answer when it is down, when a person cannot sign in, and when
a person asks what we have of them.

### Who can read it

| Who | Folder | Server |
|---|---|---|
| We | Nothing, and we do not know that it is used | Which account has how many files, how large they are and when they changed, and the address on the network. Not what is in them |
| The service or host | What is in the files, unless the service seals them, as Syncthing does on the way and iCloud with Advanced Data Protection | The same as we |
| Somebody with the account of the person, or who the folder is shared with | Everything in the folder. Who can also write there [can delete it on every computer](#who-can-delete-it) | Not without the code. Who has the account can delete what is there |
| Somebody at one of the computers | Everything, as today: the database there is not sealed | The same |

The names in the history are of guests who never agreed to anything. With the folder that stays between the person and a
service that they chose. With the server it is our duty too: the personal data law of Thailand (PDPA) then asks us for a
notice about what we keep, for deletion when somebody asks, and for a report within 72 hours when data gets out. Whether
sealed files change any of that is a question for somebody who knows the law, before a server is built.

### Who can delete it

Every computer takes in what the others took away. So somebody who can write in the folder can make a file that takes away
favourites, names and the history on every computer that reads it. A checksum does not help, because they can make that
too. The settings and the guide say so: use a folder of your own, and [keep a backup](architecture.md#backup) first. What
such a file cannot do is stop the sharing for good, or touch anything else on the computer.

### How it is deleted

- **Folder:** `Stop` in the settings takes the file of this computer away. That is not all of the data, because the files of
  the others have it too. `Delete everything in the folder` takes away all files of Qaraoke there, also those of a computer
  that is sold or broken, and leaves a notice with a random id and nothing about anybody. Each other computer that sees a new
  notice deletes its own file, which its service may have sent late, and stops until somebody chooses the folder there once
  more. When the own file cannot be deleted, the app says so and tries again at each start until it is gone. The notice stays
  then, so that a third computer still sees it. The service may keep deleted files for some weeks, and the settings say so.
- **When the file counts as gone:** only when something of ours is in the folder, be it that file, the one of another computer or
  a notice. A folder without any can be the empty place of a drive that is away, and the file with the names is still on that
  drive. Somebody who knows better, or whose folder never comes back, ends it with `Stop trying to delete the old files` in the
  settings. The app then forgets the file, which may still be there.
- **Server:** `Delete what is on the server` deletes all files at once and signs the other computers out of it. R2 keeps no
  older versions, and we make no copy. Deleting the account at Fourbite ID has to do the same, so Fourbite ID has to tell the
  Worker. **Without that there is no server.** Files that nobody touched for 13 months go by themselves.
- **In both,** the app goes on with what is on the computer, and nothing is taken away there.
- **A name that is deleted, or a history that is cleared,** is gone from the file of this computer at the next end of the
  app. In the file of another computer it stays until the app is opened there. When that computer is gone for good, `Delete
  everything` is the way.

### How the whole thing is turned off

- **Folder:** there is nothing of ours to turn off. A person stops it in the settings. If we take it out of the app, the
  files stay where they are, and every computer has everything.
- **Server:** for one person, signing out. For everybody, one switch in the Worker makes it answer that it has ended. The app
  then says so once, forgets the sign-in, and never asks again. We say it 90 days before in the app and on Releases, then
  delete the bucket, the Worker and the entry of the app at Fourbite ID. Versions that are never updated find no server, and
  go on as if signed out.

## What the issue asks for

| Done when | With the folder |
|---|---|
| Signed out, nothing changes and no connection is opened | There is no sign-in. Without a folder nothing changes, and the app opens no connection in either case, so N-7 stays as it is |
| Two computers that were apart come together without losing anything | [Coming together](#coming-together). The tests go through every order of a few changes on three computers, also with a copied one and with entries from before, and through random runs in which songs are edited, renamed and replaced, backups are made and brought back, and one computer joins late. All have to end the same, and nothing may be gone that nobody took away |
| Deleting the account deletes the data, and the app goes on | There is no account. `Delete everything in the folder` deletes the data of all computers there, and each app goes on with what is on its computer |

## Agreed on

1. **The folder first, and no server now.** 0.4 has no sign-in with Fourbite ID.
2. **When a server is worth it.** We look again after 1.0, when people ask for it who cannot use a folder.
3. **Names go along,** because the history and the scores mean little without them. The settings say it before anything is
   written.
