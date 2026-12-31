// A stage on a truck, as at a fair. It drives through the night, and its speakers go with the beat. Only the lamps, the rings
// on the speakers and the people are new with each beat. The rest stays, and moves by itself.
let width = 178;
let title = "";
let beat = { at: 0, every: 500, beat: 0, bar: 0 };
// How long a beat was when the truck was drawn.
let every = 0;

const NIGHT = "#0e1430", HILL = "#16204a", ROAD = "#1b1b26", LINE = "#6b6a80";
const BODY = "#8a2f4d", EDGE = "#b8893b", PANEL = "#0b0b12", BOX = "#26263a", CONE = "#3d3d58";

// Things that pass by. One round is exactly the space between two of them, so nobody sees where it starts again.
function passing(space, over, make) {
    const group = [];
    for (let x = 0; x < width + 2 * space; x += space) group.push(...make(x));
    return { group, move: { by: [-space, 0], over, again: true } };
}

function wheel(x) {
    const spokes = [0, 45, 90, 135].map((turn) => ({
        rect: [x - 3.6, 79.6, 7.2, 0.8], color: "#8b8aa3", move: { turn, over: 50 },
    }));
    return [
        { circle: [x, 80, 5.5], color: "#05070f" },
        { circle: [x, 80, 4], color: CONE },
        { group: spokes, move: { turn: -360, over: 1800, again: true } },
        { circle: [x, 80, 1.2], color: EDGE },
    ];
}

const speaker = (x) => [
    { rect: [x, 26, 20, 46], round: 1, color: BOX },
    ...[38, 58].flatMap((y) => [
        { circle: [x + 10, y, 8.5], color: CONE },
        { circle: [x + 10, y, 5], color: BOX },
    ]),
];

const night = () => [
    { rect: [0, 0, width, 80], color: NIGHT },
    { circle: [width - 22, 13, 6], color: "#e8dcb0" },
    passing(62, 24000, (x) => [
        { path: [[x, 72], [x + 18, 50], [x + 40, 72]], color: HILL },
        { path: [[x + 25, 72], [x + 45, 58], [x + 62, 72]], color: HILL },
    ]),
    passing(50, 5000, (x) => [
        { rect: [x, 30, 1, 48], color: "#0a0f24" },
        { rect: [x - 4, 33, 9, 0.8], color: "#0a0f24" },
    ]),
    { rect: [0, 76, width, 24], color: ROAD },
    passing(24, 900, (x) => [{ rect: [x, 87, 12, 1], color: LINE }]),
];

function truck() {
    const left = 14, right = width - 14;
    return [{
        group: [
            { rect: [left - 4, 72, right - left + 8, 7], round: 1, color: BODY },
            { rect: [left - 4, 71, right - left + 8, 1.2], color: EDGE },
            { rect: [left + 20, 24, right - left - 40, 48], color: PANEL },
            { rect: [left + 20, 20, right - left - 40, 2], color: BODY },
            ...speaker(left),
            ...speaker(right - 20),
            { text: title, at: [width / 2, 75.5], size: 3.6, color: "#f7e6c4" },
            ...wheel(left + 14),
            ...wheel(right - 14),
        ],
        move: { by: [0, -0.8], from: beat.at, over: every / 2, again: "back" },
    }];
}

function lights() {
    const shapes = [];
    for (let x = 36, number = 0; x <= width - 36; x += 6, number++) {
        const on = (number + beat.beat) % 3 === 0;
        shapes.push({ circle: [x, 23, 0.9], color: on ? "#ffd27a" : "#7a5a35" });
    }
    // The rings are there with the beat, and gone before the next one.
    for (const x of [24, width - 24]) {
        for (const y of [38, 58]) {
            shapes.push({
                circle: [x, y, 5], color: EDGE, alpha: 0.7,
                move: { alpha: 0, grow: 1.6, from: beat.at, over: beat.every * 0.8 },
            });
        }
    }
    return shapes;
}

function dancer(x, number) {
    const up = (number + beat.beat) % 2 ? 3 : 0;
    return {
        group: [
            { path: [[x - 3, 100], [x - 2, 91], [x + 2, 91], [x + 3, 100]], color: "#05070f" },
            { circle: [x, 88.5, 2.2], color: "#05070f" },
            { path: [[x - 2, 92], [x - 5, 85 - up], [x - 4, 85 - up], [x - 1, 91]], color: "#05070f" },
            { path: [[x + 2, 92], [x + 5, 85 - up], [x + 4, 85 - up], [x + 1, 91]], color: "#05070f" },
        ],
        move: { by: [0, -1.5], from: beat.at, over: beat.every / 2, again: "back" },
    };
}

function people() {
    const shapes = [];
    for (let x = 6, number = 0; x < width; x += 13, number++) shapes.push(dancer(x, number));
    return shapes;
}

function hear(event) {
    const starts = event.what === "start";
    if (starts) {
        width = event.width;
        title = event.title;
    } else if (event.what === "beat") {
        beat = event;
    } else {
        return;
    }
    const drives = !starts && beat.every === every;
    every = beat.every;
    return {
        lyrics: { y: 42, size: 0.62, sung: "#ffb224", rest: "#f5f3ff" },
        parts: [
            starts ? { name: "night", shapes: night() } : { name: "night" },
            drives ? { name: "truck" } : { name: "truck", shapes: truck() },
            { name: "lights", shapes: lights() },
            { name: "people", shapes: people() },
        ],
    };
}
