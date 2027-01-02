# Phones on the home network

`qaraoke-remote` is a small server that lets phones in the same room ask for songs. It is the first part of Qaraoke
that listens on a network, so this page says who could do harm with it and what stops them. It is off at every start of
the app. [The settings](design.md#phones) turn it on, and say the first time who can use it.

## What a phone can do

Search, see the queue, add a song with a name, and take back a song of its own that still waits. From 0.5 on, it can also press a button or
write a line for [a plugin](plugins.md#on-the-phones-of-guests), while one is on that may have that. There is no code for anything else.

Everything is under `http://<address>:<port>/<code>/`. That address itself gives the [page](../phone/README.md), as one
packed file with the font, the styles and the script inside. It is the same for everybody, knows nothing of the party, and
the app is not asked for it. What the page asks then has the header `Qaraoke-Phone`, with 32 hex digits
that the page makes up once with `crypto.getRandomValues` and keeps on the phone, next to the name of the guest.

| Request | Answer |
|---|---|
| `GET api/songs?search=<text>` | `{"songs": [{"song": 0, "title": "…", "artist": null}]}`, at most 50 |
| `GET api/queue` | `{"on": null, "waiting": [{"id": 0, "title": "…", "artist": null, "singer": null, "mine": true}]}`. `on` is the song on the stage |
| `POST api/queue` with `{"song": 0, "singer": "…"}` | The queue as it is then |
| `DELETE api/queue/<id>` | The queue as it is then |
| `POST api/messages` with `{"to": 3, "button": "…", "name": "…"}` or `{"to": 3, "text": "…", "name": "…"}` | `{}` once the plugin has it |

While a plugin has something for guests, each answer with the queue has `panels` too:
`[{"id": 3, "name": {"th": "…", "en": "…"}, "buttons": ["…"], "write": true}]`. `id` is what `to` takes. It is another one each time the plugin is turned on. Without such a
plugin, no answer has a word of this, and every message is refused.

When something is refused, the answer is `{"error": "…"}`:

| Status | Error | Why |
|---|---|---|
| 400 | `broken` | Something that the page never sends, such as a name with more than 40 characters |
| 404 | `not found` | The song is gone, the place is not one of this phone that waits, or the plugin, its button or its line is not there any more. Also the answer to everybody without the code |
| 409 | `songs` | Too many songs wait already |
| 429 | `often` | Too many requests. A moment later it works again |
| 429 | `wait` | Too many messages. `seconds` says when the next one can go |
| 503 | `phones` | Too many phones |
| 503 | `busy` | The app did not answer in 3 seconds, or the plugin has too much to hear already |

`cargo run -p qaraoke-remote --example party` starts it with made-up songs, and with `-- --alone` only for this computer.
With `-- --plugin`, it has the buttons and the line of two plugins.

## Who could do harm

| Who | What they could try | What stops them |
|---|---|---|
| Somebody on the internet | Reach the server through the router | It listens only on the address of this computer in the home network. Who is not in the same network, by its mask, does not get a single byte. On Windows only an adapter that the system calls hardware, for Wi-Fi or a cable, counts as the home network, and on macOS a VPN says that it leads to one other computer. When no network is surely the one at home, nothing starts. [What is left](#what-it-does-not-stop) |
| Somebody in the same Wi-Fi without the code | Look around, or guess the code | Whatever is wrong with a request, the answer is the same `not found`. The code is new each time the server starts, and whenever somebody asks for a new one. It has 8 letters out of 32: at 10,000 tries a second, half of all codes take almost two years |
| Another website, open in a browser at home | Send requests from there, also with a name that leads to our address | `Host` has to be our address and not a name. `Origin` and `Sec-Fetch-Site`, when they are there, have to be of our page, and a change needs an `Origin`. No answer allows another website to read it. Only the page itself opens from anywhere, because people send the link in a chat |
| Another website that has the code | Put the page into its own, and lead somebody to tap on it | The page opens only as a window of its own: `Sec-Fetch-Dest`, when it is there, has to be `document`, and `frame-ancestors` forbids the rest |
| A song or a name with code in it | Run in the page of other guests | The page shows texts only as texts. It runs no script but its own, which it names by its hash, and it can only reach its own server |
| A guest who wants more | Read files or settings, remove songs of others | A song is a number that the server made up, and a path never comes in or goes out. Taking back needs the key of the phone that added the song, and no answer has a key |
| A guest who disturbs | Fill the queue, or ask without an end | The limits below. A name has no signs that turn the text around it, take no place or look empty. After 15 minutes without a touch and a song, no phone starts a sound by itself. A name is offered at the computer only after a song was sung with it, so nobody fills that list. Cmd + Shift + P sends all phones away at once, and the songs can be removed like all others |
| A guest who writes something ugly, or writes without an end | Get it onto the screen, or fill that | A plugin may have this only after a yes for it, and its question says so. One message in 5 seconds from each phone, and 60 a minute from all. A text has one line of up to 80 characters, without the signs that turn the text around it or take no place. Cmd + Shift + X turns all plugins off at once. From then on every message is refused, and the buttons are gone from each phone within 5 seconds, also when the network is slow: the page takes them away by itself 4.5 seconds after it began to ask for the last queue that came. Cmd + Shift + P sends the guests away too |
| A guest who wants to stop a plugin | Send what its script cannot take | A wrong or late answer to a message does not count for stopping a script. 16 messages wait for one at most, so the song keeps its place |
| A plugin that wants to fool guests | Look like the page itself, or run something on their phones | It gives names of buttons of up to 12 plain characters, and nothing else. The page draws them as texts, below the name of the plugin. A plugin gets no address, no key, and nothing from a guest who sent nothing |
| A broken or hostile request | Crash the app, or take its memory or time | Everything has a limit before it is read. The threads of the server never touch the library or the sound. A test sends random and damaged requests in each run of the CI |

## Limits

| What | Limit |
|---|---|
| Songs that wait | 3 of each phone, 60 of all phones. A new code starts to count again: a phone can add three more, and cannot take back the ones from before. Only the computer can |
| Phones | 30. One that asks nothing for two minutes makes room |
| Requests of a phone | 5 units a second, and 40 at once after a pause. The queue costs 1, a message 2, a search 4, adding or taking back 10 |
| Requests of all phones | 40 units a second, and 200 at once |
| Messages to plugins | One in 5 seconds of each phone, 60 in any minute of all phones. Only what a plugin got counts. A new code starts to count again |
| Connections | 8 of each address, 128 in all |
| Time | 5 seconds for a request, and 5 for the answer. The page itself waits 6 seconds for one |
| Size | 8 KB and 64 headers before the body, 1 KB of body |
| Texts | 100 characters to search for, of which the first 8 words count, 40 for a name, and 80 for a message |

A phone is its address in these limits, because it could make up a new key for each request. Behind some routers and
repeaters, several phones have one address and share its limits. Their songs stay apart, because these go by the key.

The page asks for the queue every 3 seconds while somebody sees it, and for songs 0.3 seconds after the last letter. When
it hears `often`, it waits a second or two and tries again, at most four times. Nothing else is sent twice by itself, and a message not even then.

The limit for all is there for the lyrics: the app answers on the thread that draws them, one request at a time. A search
goes through all songs, so it runs on another one, also one at a time.

## What it does not stop

- **Somebody who can read the Wi-Fi** sees the code, the names and the keys. There is no encryption, because a browser
  would warn everybody about the certificate of a computer at home. What they get is what a guest can do.
- **Everybody who has the code** is a guest, also when a guest gave it to them. Cmd + Shift + P
  makes a new one, and nobody with the old one gets through any more.
- **A name is not checked.** A guest can sign as somebody else, as with paper and pen.
- **Nobody reads a message before the plugin shows it.** What guests write can be on the screen until somebody presses Cmd + Shift + X.
- **Somebody in the same Wi-Fi with many addresses** can use up the connections or, with the code, the places for
  phones. Then no phone gets through, and singing goes on.
- **A program on macOS that imitates a cable.** Most VPNs there use a tunnel, which the app knows. A few programs, such as
  ZeroTier, make an adapter that looks like any other. The app takes it only when it has the way out or the system names it
  first. The address in the settings shows which network it is.
- **A real adapter that leads elsewhere,** such as a router that is in a VPN itself. Its network is the home network for the app.
- **Another network with the same addresses.** The app looks every 3 seconds whether the computer still has its address,
  and turns the server off when not. It does not come back by itself. A computer that wakes up in another network and
  gets the same address there does not notice. The code still keeps everybody in it out.

## What it keeps

The server keeps nothing. The code, the keys, and whose songs are whose are forgotten when the server stops, and with a new code. The
songs stay in the queue, with their names, also after a restart. Once a song counts as sung, it is in the history with its name, and
the name is offered at the computer from then on, as if it had been typed there. A song that was only added or taken back leaves no
name behind.

The server keeps no message either, and none is in the log or the history. A plugin can remember what guests sent, with their names, as it can with all that it hears: up to 64 KB, on this
computer, until the plugin is removed or somebody deletes that name.

On Windows, a computer whose only network goes through a switch for virtual machines (`vEthernet`) cannot let phones in: the
system does not call that one hardware. The settings say that it is not clear which network is the one at home.

A phone keeps its key and the name of its guest, in the storage of its browser for this address and port.
