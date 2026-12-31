# The same favourites on two computers

ใครมีคอมสองเครื่อง จะให้เพลงโปรด ประวัติ และการตั้งค่าเหมือนกันทั้งสองเครื่องได้ แบบที่เสนอคือใช้โฟลเดอร์ที่ซิงก์กันอยู่แล้ว เช่น iCloud Drive หรือ
Dropbox ไม่ต้องมีบัญชีของเราและไม่ต้องมีเซิร์ฟเวอร์ ไม่เปิดใช้ก็ร้องได้เหมือนเดิมทุกอย่าง

**This is a proposal for [#82](https://github.com/fourbite/qaraoke/issues/82). Nothing of it is in the app, and no code is
written before it is agreed on.** It compares a folder that people sync by themselves with a server and a sign-in.

## What we propose

**Build the folder. Do not build the server now.** The folder does what most people with two computers need. It costs nothing,
and we never hold the names of people or what they sang. The server would use the same files, so nothing of the folder is
thrown away if people ask for a server later.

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

The [backup](architecture.md#backup) is there already, and is enough to move to a new computer. It does not keep two computers
the same: somebody has to carry the file each time, and what was taken away on one computer comes back from the other.

## What is kept the same

| Goes along | Stays on its computer |
|---|---|
| Favourites | Songs, also the ones made here |
| The history, with names and scores | The folders of the library |
| The names of singers | The queue |
| The settings of each song | The speaker, the volume, the lyric timing of a speaker, the microphone |
| Language, theme, countdown, the song to guess, the score, the moving background | Plugins, the picture behind the stage, updates |

A song is known by what is in its files, as in a backup. What belongs to a song that is not on this computer waits until it comes.
Songs never go along, in either way of doing it: we do not want to hold or pass on files that may belong to somebody else.

## Coming together

This part is the same for the folder and the server.

**Each computer writes one file, its own, and only reads the others.** So two computers never write the same file, and a service
has no conflict to solve. The file has everything that this computer knows, also what it learned from the others. It is made like a
backup: JSON, with lines for people at its start and a format number, but packed with gzip.

`Kept::put_together` puts two backups together today. It only adds, so a favourite that was taken away would come back from the other
computer. The files need a little more than a backup for that:

- **A counter in place of a clock.** Clocks of computers are wrong. Each change gets a number that is one higher than every number
  this computer has seen. So a change that was made after seeing another one always wins over it.
- **Changed on both while they were apart:** a favourite stays a favourite. For a setting, the higher number wins, and with the same
  number the computer whose id comes later, so that both computers choose the same. The other value is lost.
- **Each entry of the history has the id of its computer and a number.** Two computers can never mean different things by one
  entry. Entries from before are the same when the song and the second are, as in a backup.
- **Clearing the history** writes down up to which number of each computer it was cleared. What was sung on the other computer and not
  seen here yet stays.
- **A name has a random id.** When it is deleted, only the id is kept as deleted, never the name. A name that was typed on both
  computers has two ids, and both go.

"Without losing anything" means: every favourite, every entry of the history and every name of both computers is there, unless
somebody took it away. Only when one setting was changed on both can one of two values stay.

**The first time** nothing was taken away yet, so both computers have everything of both. The app says first how much will come in, as
before a backup.

**When it happens:** at the start of the app, when no song is on, and at its end, always in the background. During a song nothing is
taken in. A file that is broken, half there or larger than a backup may be is left alone and tried again later. One of a newer version
is left alone too, and the settings say to update. Nothing is ever waited for before somebody can sing.

## A folder

In the settings, under the backup, a person chooses a folder. On the other computer they choose the same one. That is all.

- **In it** is one file for each computer, such as `Qaraoke 7f3a91c2.sync`, and nothing else of ours. The app never lists or touches
  other files there.
- **It is written under another name first** and then gets its own, so a service does not send half of it.
- **A service may keep a file only in the cloud** until somebody opens it. Opening it can take long, or never end without a
  network. So a thread of its own reads the folder, as for the folders with songs.
- **A computer whose data was copied to another one** has the same id there. Each start writes a random mark into the file. A
  computer that finds a mark it did not write takes a new id.
- **When the folder is not there,** the app goes on, says so in the settings only, and tries again at the next start.
- **A USB stick** works as well, and so does a folder on a network drive.

iCloud Drive comes with macOS and OneDrive with Windows, and each has a program for the other system. Dropbox and Syncthing run on macOS, Windows and
Linux. Syncthing needs no account and no server. We test with one that has an account and with Syncthing, and
name no other as tested.

## A server

This is what it would be, so that the two can be compared. It would come only after another decision.

**It keeps the same files, sealed.** The first computer makes a random key and shows it as a code. A person types it on the second
computer once. The key never goes to the server. When it is lost, nothing else is: every computer still has everything, and the first
one makes a new key and sends its file again.

- **Signing in** opens [Fourbite ID](https://id.fourbite.dev) in the browser, and comes back to an address that only this computer can
  reach (OpenID Connect with PKCE, so the app has no secret inside). The app asks for `openid` and `offline_access` only, and not for the
  name or the email address. What it gets is kept in the keychain of the system.
- **Our part** is a Cloudflare Worker with four requests (list, read, write, delete) and an R2 bucket. A person has at most 10
  files of 5 MB. It checks the token of Fourbite ID and uses its `sub` as the name of the folder.
- **Signed out,** which is how the app starts, no connection is opened. A test holds that: an app that never signed in and is used in
  every way must not ask for a single one.

### What it costs

We do not know how many people there will be: the first version is not out. These numbers count 1,000 people as now, each with two
computers and 8 evenings a month, and 10 looks an evening. A look lists the files, reads one and writes one. That is more than the app would do.

| A month | 1,000 people | 10,000 people |
|---|---|---|
| Requests to the Worker | 480,000. Free up to 100,000 a day, and 8 evenings on the same days make 60,000 | 4.8 million: the paid plan, $5, which has 10 million |
| Lists and writes in R2 | 320,000. Free up to 1 million | 3.2 million: 3 million to pay when rounded up, $13.50 |
| Reads in R2 | 160,000. Free up to 10 million | 1.6 million, free |
| Stored | 0.2 GB. Free up to 10 GB | 2 GB, free |
| **Together** | **$0** | **$18.50** |

The prices are those of [Workers](https://developers.cloudflare.com/workers/platform/pricing/) and
[R2](https://developers.cloudflare.com/r2/pricing/) on 31 December 2026. A file is counted with 100 KB. With made-up data, a year of 10
songs a day came to 76 KB packed, and five years to 344 KB. With 344 KB, 10,000 people store 7 GB, which is still free.

Not in the table: Fourbite ID sends an email for a sign-in, and how many it may send a day has to be enough for two of each new
person. And the largest cost is not money. Somebody has to answer when it is down, when a person cannot sign in, and when a person asks what we
have of them.

### Who can read it

| Who | Folder | Server |
|---|---|---|
| We | Nothing, and we do not know that it is used | Which account has how many files, how large they are and when they changed, and the address on the network. Not what is in them |
| The service or host | What is in the files, unless the service seals them, as Syncthing does on the way and iCloud with Advanced Data Protection | The same as we |
| Somebody with the account of the person | Everything in the folder | Not without the code |
| Somebody at one of the computers | Everything, as today: the database there is not sealed | The same |

The names in the history are of guests who never agreed to anything. With the folder that stays between the person and a service that they chose. With the
server it is our duty too: the personal data law of Thailand (PDPA) then asks us for a notice about what we keep, for
deletion when somebody asks, and for a report within 72 hours when data gets out. Whether sealed files change any of that is a question for
somebody who knows the law, before a server is built.

### How it is deleted

- **Folder:** `Stop` in the settings takes the file of this computer out of the folder. The other computers keep what they have.
  A service may keep deleted files for some weeks, and the settings say so.
- **Server:** `Delete what is on the server` deletes all files at once. R2 keeps no older versions, and we make no copy. Deleting the account at
  Fourbite ID has to do the same, so Fourbite ID has to tell the Worker. **Without that there is no server.** Files that nobody touched for 13 months
  go by themselves.
- **In both,** the app goes on with what is on the computer, and nothing is taken away there.
- **A name or an entry that is deleted** is gone from the file of this computer at once. In the file of another computer it stays until the app is
  opened there.

### How the whole thing is turned off

- **Folder:** there is nothing of ours to turn off. A person stops it in the settings. If we take it out of the app, the files stay where they are,
  and every computer has everything.
- **Server:** for one person, signing out. For everybody, one switch in the Worker makes it answer that it has ended. The app then says so once, forgets the
  sign-in, and never asks again. We say it 90 days before in the app and on Releases, then delete the bucket, the Worker and the
  entry of the app at Fourbite ID. Versions that are never updated find no server, and go on as if signed out.

## What the issue asks for

| Done when | With the folder |
|---|---|
| Signed out, nothing changes and no connection is opened | There is no sign-in. Without a folder nothing changes, and the app opens no connection in either case, so N-7 stays as it is |
| Two computers that were apart come together without losing anything | [Coming together](#coming-together). Tests go through every order of a few changes on three computers, and all have to end the same |
| Deleting the account deletes the data, and the app goes on | There is no account. `Stop` deletes the file, and the app goes on with everything |

## To agree on

1. **The folder first, and no server now.** We propose yes. It means that 0.4 has no sign-in with Fourbite ID.
2. **When a server is worth it.** We propose to look again after 1.0, when people ask for it who cannot use a folder.
3. **Names go along.** We propose yes, because the history and the scores mean little without them. The settings say it before the folder is
   chosen.

After that, the texts and the look of the row go into [Design](design.md), the requirements into the [SRS](SRS.md), and the choice into
[Decisions](decisions.md), together with the code.
