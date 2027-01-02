// @ts-check
/// <reference path="./qaraoke.d.ts" />

// A night on the river, with a little of everything that a script can draw. Change a number, save, and look at the stage.
//
// The screen is 100 high and `width` wide, and 0, 0 is the corner at the top left. All times are milliseconds of the song.

const SKY = "#0e1430", MOON = "#e8dcb0", HILL = "#16204a", WATER = "#12284a", WAVE = "#2a4a78";
const WOOD = "#6b3f2a", LAMP = "#ffd27a", LAMP_OFF = "#7a5a35", LANTERN = "#e07a3a";

// What the script remembers from one event to the next.
let width = 178;
let settings = { sign: "", lamps: 12, floats: true };
let best = 0;
/** @type {Shape[]} */
let lanterns = [];

/** The parts that stay for the whole song. They are drawn once, and the app moves them.
 * @returns {Shape[]} */
function night() {
    return [
        { rect: [0, 0, width, 100], color: SKY },
        { circle: [width - 9, 12, 6], color: MOON },
        { path: [[0, 74], [30, 52], [62, 74]], color: HILL },
        { path: [[width - 80, 74], [width - 40, 46], [width, 74]], color: HILL },
        { rect: [0, 74, width, 26], color: WATER },
        // The string of the lamps.
        { rect: [0, 23, width, 0.3], color: LAMP_OFF },
    ];
}

/** Waves that go by without an end: one round is exactly the space between two of them.
 * @returns {Shape[]} */
function waves() {
    /** @type {Shape[]} */
    const group = [];
    for (let x = 0; x < width + 24; x += 24) {
        group.push({ rect: [x, 80, 12, 0.6], color: WAVE }, { rect: [x + 10, 93, 9, 0.6], color: WAVE });
    }
    return [{ group, move: { by: [-24, 0], over: 9000, again: true } }];
}

/** A picture of the package. It goes up and down with the water.
 * @returns {Shape[]} */
function floats() {
    if (!settings.floats) return [];
    return [0.2, 0.5, 0.8].map((place, number) => ({
        image: "krathong.png",
        at: [width * place - 6, 79 + number % 2 * 4, 12, 10],
        move: { by: [0, 1.2], over: 1800 + number * 300, again: "back" },
    }));
}

/** It comes down when the title of the song is gone, which the app shows at the top for 5 seconds.
 * @returns {Shape[]} */
function sign() {
    const middle = width / 2;
    /** @type {Shape[]} */
    const group = [
        { rect: [middle - 24, -40, 0.6, 24], color: LAMP_OFF },
        { rect: [middle + 24, -40, 0.6, 24], color: LAMP_OFF },
        { rect: [middle - 34, -18, 68, 14], round: 2, color: WOOD },
        { text: settings.sign, at: [middle, best > 0 ? -13 : -11], size: 6, color: "#f7e6c4" },
    ];
    if (best > 0) group.push({ text: "สูงสุด " + best, at: [middle, -7], size: 3.6, color: LAMP });
    return [{ group, move: { by: [0, 22], from: 5500, over: 1200 } }];
}

/** Only these are new with every beat. Every third lamp is bright, so the stage never flashes.
 * @param {number} beat
 * @returns {Shape[]} */
function lamps(beat) {
    return Array.from({ length: settings.lamps }, (_, number) => ({
        circle: [width * (number + 0.5) / settings.lamps, 24, 1],
        color: (number + beat) % 3 === 0 ? LAMP : LAMP_OFF,
    }));
}

/** A lantern goes up with each line. It begins at the time of the event, so a late answer makes nothing jump.
 * @param {LineEvent} event
 * @returns {Shape} */
function lantern(event) {
    const x = width * (event.line % 2 ? 0.94 : 0.06);
    return {
        group: [
            { path: [[x - 3, 70], [x + 3, 70], [x + 2, 77], [x - 2, 77]], color: LANTERN },
            { circle: [x, 75, 1], color: LAMP },
        ],
        move: { by: [event.line % 3 * 3 - 3, -60], grow: 0.5, alpha: 0, from: event.at, over: 9000 },
    };
}

/** The app calls this when something happens, and draws what it gives back.
 * @param {HearEvent} event
 * @returns {Picture | void} */
function hear(event) {
    if (event.what === "end") {
        // There are no points when nobody sang into a microphone. The app keeps what is in remember, also for another day.
        best = Math.max(best, event.points ?? 0);
        return { remember: best };
    } else if (event.what === "start") {
        width = event.width;
        best = event.remembered ?? best;
        settings = { ...settings, ...event.settings };
        lanterns = [];
        return {
            // Where the app puts the words of the song, and in which colours.
            lyrics: { y: 42, size: 0.8, sung: "#ffb224", rest: "#f5f3ff" },
            parts: [
                { name: "night", shapes: night() },
                { name: "lanterns", shapes: [] },
                { name: "waves", shapes: waves() },
                { name: "floats", shapes: floats() },
                { name: "sign", shapes: sign() },
                { name: "lamps", shapes: lamps(0) },
            ],
        };
    } else if (event.what === "line") {
        lanterns = [...lanterns, lantern(event)].slice(-4);
        return { parts: with_new("lanterns", lanterns) };
    } else if (event.what === "beat") {
        return { parts: with_new("lamps", lamps(event.beat)) };
    }
}

/** All parts, of which only one is new. A part without shapes stays as it is, and one that is not in the list goes away.
 * @param {string} name
 * @param {Shape[]} shapes
 * @returns {Part[]} */
function with_new(name, shapes) {
    const all = ["night", "lanterns", "waves", "floats", "sign", "lamps"];
    return all.map((part) => (part === name ? { name, shapes } : { name: part }));
}
