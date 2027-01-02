// The words sit low (y 72, size 0.65: from 62 to 97), so the wheel has the sky.
// Only the outer tenth at both sides may be bright below 62.
const SKY = "#0e1430";
const FAR = "#1a2044";
const FRAME = "#2c3050";
const WARM = "#ffd27a";
const DIMWARM = "#7a5a35";
const RED = "#d9534f";
const TEAL = "#4fb3a9";
const CREAM = "#e8dcb0";

const HUB_Y = 31;
const RADIUS = 25;
const TURN_TIME = 40000;

let width = 178;

function hear(event) {
    if (event.what === "start") {
        width = event.width;
        return {
            lyrics: { y: 72, size: 0.65, sung: "#ffb224", rest: "#f5f3ff" },
            parts: [
                { name: "sky", shapes: sky() },
                { name: "ground", shapes: ground() },
                { name: "legs", shapes: legs() },
                { name: "wheel", shapes: wheel() },
                { name: "stalls", shapes: stalls() },
                { name: "lamps", shapes: lamps(0) },
            ],
        };
    }
    if (event.what === "beat") {
        return {
            parts: [
                { name: "sky" },
                { name: "ground" },
                { name: "legs" },
                { name: "wheel" },
                { name: "stalls" },
                { name: "lamps", shapes: lamps(event.beat) },
            ],
        };
    }
}

// A straight line as a path of four corners.
function line(x1, y1, x2, y2, thick, color) {
    const length = Math.hypot(x2 - x1, y2 - y1);
    const dx = (y1 - y2) / length * thick / 2;
    const dy = (x2 - x1) / length * thick / 2;
    return {
        path: [[x1 + dx, y1 + dy], [x2 + dx, y2 + dy], [x2 - dx, y2 - dy], [x1 - dx, y1 - dy]],
        color: color,
    };
}

function sky() {
    const shapes = [
        { rect: [0, 0, width, 100], color: SKY },
        { circle: [width - 24, 7, 4], color: CREAM },
        { circle: [width - 22, 6, 3.5], color: SKY },
    ];
    for (let i = 0; i < 14; i++) {
        const x = width * ((i * 0.618) % 1);
        const y = 3 + (i * 17) % 40;
        shapes.push({ circle: [x, y, 0.35], color: "#a9b0d0", alpha: 0.6 });
    }
    return shapes;
}

// A chedi far away.
function chedi(x) {
    return [
        { rect: [x - 11, 82, 22, 7], color: FAR },
        { rect: [x - 8, 76, 16, 6], color: FAR },
        { path: [[x - 7, 76], [x - 4, 64], [x + 4, 64], [x + 7, 76]], color: FAR },
        { rect: [x - 3, 60, 6, 4], color: FAR },
        { path: [[x - 2, 60], [x, 42], [x + 2, 60]], color: FAR },
    ];
}

function ground() {
    return [
        ...chedi(width * 0.2),
        ...chedi(width * 0.8),
        { rect: [0, 88, width, 12], color: "#1c1030" },
        { rect: [0, 88, width, 1], color: "#241a40" },
    ];
}

function legs() {
    const x = width / 2;
    return [
        line(x, HUB_Y, x - 20, 92, 2.4, FRAME),
        line(x, HUB_Y, x + 20, 92, 2.4, FRAME),
        line(x - 12.4, 69, x + 12.4, 69, 1.2, FRAME),
        { rect: [x - 25, 91, 50, 3], round: 1, color: FRAME },
    ];
}

function cabin(x, y, color) {
    return {
        group: [
            // Unseen, it puts the middle of the turn on the rim, so the cabin hangs.
            { circle: [x, y, 6], alpha: 0 },
            { rect: [x - 0.25, y, 0.5, 1.4], color: CREAM },
            { path: [[x - 3.4, y + 1.8], [x, y + 0.4], [x + 3.4, y + 1.8]], color: CREAM },
            { rect: [x - 3, y + 1.6, 6, 3], round: 1, color: color },
            { rect: [x - 2, y + 2.1, 4, 1.1], color: SKY },
        ],
        move: { turn: -360, over: TURN_TIME, again: true },
    };
}

function wheel() {
    const x = width / 2;
    const point = (turn, radius) => [
        x + radius * Math.cos(turn * Math.PI * 2),
        HUB_Y + radius * Math.sin(turn * Math.PI * 2),
    ];
    const shapes = [{ circle: [x, HUB_Y, RADIUS + 6], alpha: 0 }];
    for (let i = 0; i < 8; i++) {
        const [px, py] = point(i / 8, RADIUS);
        shapes.push(line(x, HUB_Y, px, py, 0.7, "#5a6090"));
    }
    for (let i = 0; i < 24; i++) {
        const [ax, ay] = point(i / 24, RADIUS);
        const [bx, by] = point((i + 1) / 24, RADIUS);
        shapes.push(line(ax, ay, bx, by, 1.1, "#8088b8"));
        const [cx, cy] = point((i + 0.5) / 24, RADIUS * 0.99);
        shapes.push({ circle: [cx, cy, 0.7], color: WARM });
    }
    const colors = [RED, TEAL, WARM, CREAM];
    for (let i = 0; i < 8; i++) {
        const [px, py] = point(i / 8, RADIUS);
        shapes.push(cabin(px, py, colors[i % colors.length]));
    }
    shapes.push({ circle: [x, HUB_Y, 3], color: RED });
    shapes.push({ circle: [x, HUB_Y, 1.2], color: WARM });
    return [{ group: shapes, move: { turn: 360, over: TURN_TIME, again: true } }];
}

// A stall with a striped roof, kept inside the outer tenth.
function stall(left, wide, color) {
    const shapes = [
        { rect: [left + 1, 74, 1, 16], color: DIMWARM },
        { rect: [left + wide - 2, 74, 1, 16], color: DIMWARM },
        { rect: [left + 1, 82, wide - 2, 8], color: color },
        { rect: [left + 1, 82, wide - 2, 1.2], color: CREAM },
        { circle: [left + wide / 2, 77, 1.3], color: WARM },
    ];
    const stripe = wide / 5;
    for (let i = 0; i < 5; i++) {
        const x = left + i * stripe;
        const shade = i % 2 === 0 ? color : CREAM;
        shapes.push({ path: [[x, 74], [left + wide * 0.2 + i * stripe * 0.6, 68], [left + wide * 0.2 + (i + 1) * stripe * 0.6, 68], [x + stripe, 74]], color: shade });
        shapes.push({ circle: [x + stripe / 2, 74, stripe / 2], color: shade });
    }
    return shapes;
}

function stalls() {
    const wide = width / 10 - 1.5;
    return [...stall(0.5, wide, RED), ...stall(width - wide - 0.5, wide, TEAL)];
}

// Two strings of lamps, each between two poles. One lamp in three is bright.
function lamps(beat) {
    const shapes = [];
    const ends = [[2, width / 2 - 36], [width / 2 + 36, width - 2]];
    for (const [from, to] of ends) {
        const height = (part) => 14 + 24 * part * (1 - part);
        shapes.push({ rect: [from - 0.5, 14, 1, 76], color: FRAME });
        shapes.push({ rect: [to - 0.5, 14, 1, 76], color: FRAME });
        for (let i = 0; i < 8; i++) {
            const a = i / 8;
            const b = (i + 1) / 8;
            shapes.push(line(from + (to - from) * a, height(a), from + (to - from) * b, height(b), 0.4, "#5a6090"));
        }
        for (let i = 1; i < 8; i++) {
            const part = i / 8;
            shapes.push({
                circle: [from + (to - from) * part, height(part) + 1.3, 1.1],
                color: (i + beat) % 3 === 0 ? WARM : DIMWARM,
            });
        }
    }
    return shapes;
}
