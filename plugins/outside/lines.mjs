// Prints each line when it is sung. Needs Node 22 or later:
//   QARAOKE_CODE=<the code from the settings> node lines.mjs
const code = process.env.QARAOKE_CODE ?? "";
let song = { at: 0, heard: 0, speed: 100, moves: false, number: null };
let next = null;

// The place in the song now, in milliseconds. Only some events say it, and the time since then goes as fast as the song.
function place() {
    const since = song.moves ? performance.now() - song.heard : 0;
    return song.at + (since * song.speed) / 100;
}

function hear(event) {
    // It comes up to three seconds before its first word.
    if (event.what === "line") next = event;
    if (!["start", "beat", "tune", "play", "pause", "end"].includes(event.what)) return;
    // A start can come again in the middle of a song.
    const isNew = event.what === "start" && event.number !== song.number;
    const moves = { play: true, beat: true, pause: false, end: false }[event.what] ?? (isNew || song.moves);
    const { speed, number } = { ...song, ...event };
    song = { at: event.at, heard: performance.now(), speed, moves, number };
    if (isNew) console.log(`\n${event.title}  ${event.artist}`);
    if (isNew || event.what === "end") next = null;
}

setInterval(() => {
    if (next && place() >= next.at) {
        console.log(next.text);
        next = null;
    }
}, 20);

function connect() {
    const socket = new WebSocket("ws://127.0.0.1:5273", ["qaraoke.v1", code]);
    socket.onmessage = (message) => hear(JSON.parse(message.data));
    socket.onclose = (end) => {
        if (end.reason) console.error(end.reason);
        // The app is not there yet, or has another code now.
        setTimeout(connect, 3000);
    };
}
connect();
