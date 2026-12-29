// A stage on a truck, as at a fair. It drives through the night, and its speakers go with the beat.
let width = 178;
let title = "";
let beat = { at: 0, every: 500, beat: 0, bar: 0 };

const NIGHT = "#0e1430", HILL = "#16204a", ROAD = "#1b1b26", LINE = "#6b6a80";
const BODY = "#8a2f4d", EDGE = "#b8893b", PANEL = "#0b0b12", BOX = "#26263a", CONE = "#3d3d58";

// Things that pass by. One round is exactly the space between two of them, so nobody sees where it starts again.
function passing(space, over, make) {
    const group = [];
    for (let x = 0; x < width + 2 * space; x += space) group.push(...make(x));
    return { group, move: { by: [-space, 0], from: 0, over, again: true } };
}

function speakers(x) {
    const shapes = [{ rect: [x, 26, 20, 46], round: 1, color: BOX }];
    for (const y of [38, 58]) {
        shapes.push({ circle: [x + 10, y, 8.5], color: CONE });
        shapes.push({ circle: [x + 10, y, 5], color: BOX });
        // The ring is there with the beat, and gone before the next one.
        shapes.push({
            circle: [x + 10, y, 6.5], color: EDGE, alpha: 0.7,
            move: { alpha: 0, from: beat.at, over: beat.every * 0.8 },
        });
    }
    return shapes;
}

function lamps(left, right) {
    const shapes = [];
    for (let x = left, number = 0; x <= right; x += 6, number++) {
        const on = (number + beat.beat) % 3 === 0;
        shapes.push({ circle: [x, 23.5, 0.9], color: on ? "#ffd27a" : "#7a5a35" });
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

function draw() {
    const left = 14, right = width - 14;
    const people = [];
    for (let x = 6, number = 0; x < width; x += 13, number++) people.push(dancer(x, number));
    return {
        lyrics: { y: 45, size: 0.62, sung: "#ffb224", rest: "#f5f3ff" },
        shapes: [
            { rect: [0, 0, width, 80], color: NIGHT },
            { circle: [width - 22, 13, 6], color: "#e8dcb0" },
            passing(60, 24000, (x) => [
                { path: [[x, 72], [x + 18, 50], [x + 40, 72]], color: HILL },
                { path: [[x + 25, 72], [x + 45, 58], [x + 62, 72]], color: HILL },
            ]),
            passing(50, 5000, (x) => [
                { rect: [x, 30, 1, 48], color: "#0a0f24" },
                { rect: [x - 4, 33, 9, 0.8], color: "#0a0f24" },
            ]),
            { rect: [0, 76, width, 24], color: ROAD },
            passing(24, 900, (x) => [{ rect: [x, 87, 12, 1], color: LINE }]),
            {
                group: [
                    { rect: [left - 4, 72, right - left + 8, 7], round: 1, color: BODY },
                    { rect: [left - 4, 71, right - left + 8, 1.2], color: EDGE },
                    { rect: [left + 20, 24, right - left - 40, 48], color: PANEL },
                    { rect: [left + 20, 20, right - left - 40, 2], color: BODY },
                    ...speakers(left),
                    ...speakers(right - 20),
                    ...lamps(left + 22, right - 22),
                    { text: title, at: [width / 2, 75.5], size: 3.6, color: "#f7e6c4" },
                    { image: "wheel.png", at: [left + 14, 74, 11, 11] },
                    { image: "wheel.png", at: [right - 25, 74, 11, 11] },
                ],
                move: { by: [0, -0.8], from: beat.at, over: beat.every / 2, again: "back" },
            },
            ...people,
        ],
    };
}

function hear(event) {
    if (event.what === "start") {
        width = event.width;
        title = event.title;
    } else if (event.what === "beat") {
        beat = event;
    } else {
        return;
    }
    return draw();
}
