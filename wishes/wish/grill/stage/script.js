// The words take y - 15 * size to y + 39 * size, here 25.5 to 63.3.
// Bright things stay above or below that band; only dark smoke passes through it.
let width = 178;
let swung = false;

const REST_ANGLE = -70;
const FAR_ANGLE = -22;

function hear(event) {
    if (event.what === "start") {
        width = event.width;
        swung = false;
        return {
            lyrics: { y: 36, size: 0.7, sung: "#ffb224", rest: "#f5f3ff" },
            parts: picture(tail(REST_ANGLE, 0, 0, 1000)),
        };
    }
    if (event.what === "beat") {
        // A flip of its own, so that a bar of three still goes there and back.
        const from = swung ? FAR_ANGLE : REST_ANGLE;
        const to = swung ? REST_ANGLE : FAR_ANGLE;
        swung = !swung;
        return {
            parts: [
                { name: "shop" },
                { name: "table" },
                { name: "smoke" },
                { name: "tail", shapes: tail(from, to - from, event.at, Math.max(50, event.every)) },
                { name: "cat" },
            ],
        };
    }
}

function picture(tailShapes) {
    return [
        { name: "shop", shapes: shop() },
        { name: "table", shapes: table() },
        { name: "smoke", shapes: smoke() },
        { name: "tail", shapes: tailShapes },
        { name: "cat", shapes: cat() },
    ];
}

function shop() {
    const shapes = [
        { rect: [0, 0, width, 100], color: "#140f1f" },
        { rect: [2, 0, 2.5, 92], color: "#2a1c22" },
        { rect: [width - 4.5, 0, 2.5, 92], color: "#2a1c22" },
        { rect: [0, 92, width, 8], color: "#221a26" },
        { rect: [0, 92, width, 0.8], color: "#2c2434" },
    ];

    // The string of lamps sags between the two posts.
    const sag = (x) => 16 + 4 * Math.sin((Math.PI * (x - 3)) / (width - 6));
    const xs = Array.from({ length: 21 }, (_, i) => 3 + ((width - 6) * i) / 20);
    const upper = xs.map((x) => [x, sag(x)]);
    const lower = xs.map((x) => [x, sag(x) + 0.4]).reverse();
    shapes.push({ path: upper.concat(lower), color: "#6a5560" });
    for (let i = 0; i < 11; i++) {
        const x = 10 + ((width - 20) * i) / 10;
        shapes.push({ rect: [x - 0.6, sag(x), 1.2, 1.4], color: "#6a5560" });
        shapes.push({ circle: [x, sag(x) + 2.4, 1.4], color: i % 3 === 1 ? "#ff8e60" : "#ffd27a" });
    }

    shapes.push(
        { rect: [13, 0, 0.5, 4], color: "#6a5560" },
        { rect: [39, 0, 0.5, 4], color: "#6a5560" },
        { rect: [8, 3.5, 36, 10], round: 1.5, color: "#a8342c" },
        { rect: [9, 4.5, 34, 8], round: 1, color: "#7c241f" },
        { text: "หมูกระทะ", at: [26, 8.5], size: 5.5, color: "#ffe2a8" },
    );
    return shapes;
}

function table() {
    const mid = width / 2;
    return [
        // table
        { rect: [mid - 20, 84, 2, 10], color: "#5a3a2a" },
        { rect: [mid + 18, 84, 2, 10], color: "#5a3a2a" },
        { rect: [mid - 24, 83, 48, 2.5], round: 0.8, color: "#8a5a38" },

        // charcoal stove
        { path: [[mid - 11, 76], [mid + 11, 76], [mid + 8, 83], [mid - 8, 83]], color: "#7a4230" },
        { rect: [mid - 4, 78.5, 8, 3.5], round: 1, color: "#2a1414" },
        { circle: [mid - 2, 80.8, 1], color: "#ff7a30" },
        { circle: [mid + 0.4, 80.5, 1.2], color: "#ffb040" },
        { circle: [mid + 2.5, 81, 0.8], color: "#ff7a30" },

        // pan: soup moat and dome
        { rect: [mid - 16, 74, 32, 3.5], round: 1.7, color: "#8c8a96" },
        { rect: [mid - 14.5, 74.4, 29, 1], round: 0.5, color: "#d8b878" },
        { circle: [mid - 12.5, 74.4, 1.3], color: "#6fae5a" },
        { circle: [mid - 10.5, 74.6, 1], color: "#8cc870" },
        { circle: [mid + 12, 74.4, 1.3], color: "#6fae5a" },
        {
            path: [[mid - 10, 75], [mid - 8, 72], [mid - 4.5, 69.8], [mid, 69], [mid + 4.5, 69.8], [mid + 8, 72], [mid + 10, 75]],
            color: "#5c5a68",
        },
        { path: [[mid - 7.5, 73], [mid - 3.5, 71.4], [mid - 2.5, 73], [mid - 6.5, 74.4]], color: "#e8867a" },
        { path: [[mid - 2, 70], [mid + 2.5, 70.2], [mid + 2, 72.2], [mid - 2.5, 71.8]], color: "#c8664e" },
        { path: [[mid + 3, 72], [mid + 7, 73], [mid + 6, 74.5], [mid + 2.5, 73.8]], color: "#e8867a" },
        { circle: [mid, 68.8, 1.2], color: "#f4e6c8" },

        // plate of raw pork, and a bottle of sweet drink
        { rect: [mid - 23, 81.5, 10, 1.5], round: 0.7, color: "#d8d4e0" },
        { circle: [mid - 20.5, 81, 1.6], color: "#e8867a" },
        { circle: [mid - 17.8, 80.6, 1.8], color: "#f09a8c" },
        { circle: [mid - 15.4, 81.1, 1.4], color: "#e8867a" },
        { rect: [mid + 15, 76, 3.6, 7], round: 1, color: "#c83c48" },
        { rect: [mid + 16, 73.5, 1.6, 3], color: "#c83c48" },
        { rect: [mid + 15, 78.5, 3.6, 2], color: "#f4e6c8" },

        // an empty stool on the other side
        { rect: [mid - 38, 86, 1.5, 8], color: "#2f5c8a" },
        { rect: [mid - 29.5, 86, 1.5, 8], color: "#2f5c8a" },
        { rect: [mid - 39, 84.5, 12, 2.5], round: 1, color: "#3f78ac" },
    ];
}

function smoke() {
    const mid = width / 2;
    const shapes = [];
    // Pale puffs stay under the words.
    for (let i = 0; i < 5; i++) {
        shapes.push({
            circle: [mid - 6 + i * 3, 70, 1.6],
            color: "#a8a2b8",
            alpha: 0.6,
            move: { by: [i % 2 === 0 ? -2 : 2, -3], grow: 1.7, alpha: 0, from: -i * 520, over: 2600, again: true },
        });
    }
    // Higher smoke rises behind the words, so it is no brighter than the page allows there.
    for (let i = 0; i < 7; i++) {
        shapes.push({
            circle: [mid - 7 + ((i * 5) % 14), 65, 3],
            color: "#2c3050",
            alpha: 0.85,
            move: { by: [((i * 7) % 13) - 6, -30], grow: 2, alpha: 0, from: -i * 1300, over: 9100, again: true },
        });
    }
    return shapes;
}

function catX() {
    return width / 2 + 34;
}

// The tail is drawn pointing at `angle` and turns `turn` degrees around its root.
function tail(angle, turn, from, over) {
    const rootX = catX() + 4;
    const rootY = 83;
    const radians = (angle * Math.PI) / 180;
    const cos = Math.cos(radians);
    const sin = Math.sin(radians);
    const place = (u, v) => [rootX + u * cos - v * sin, rootY + u * sin + v * cos];
    const outline = [[0, -1.5], [5, -1.8], [9, -2.8], [12, -4], [12.6, -2], [9.5, -0.4], [5, 1.2], [0, 1.5]];
    const tip = place(12.3, -3);
    return [
        {
            group: [
                { circle: [rootX, rootY, 14], alpha: 0 },
                { path: outline.map(([u, v]) => place(u, v)), color: "#d9823a" },
                { circle: [tip[0], tip[1], 1.2], color: "#f4e6c8" },
            ],
            move: { turn: turn, from: from, over: over },
        },
    ];
}

function cat() {
    const x = catX();
    const fur = "#e8964a";
    const stripe = "#b8662a";
    const pale = "#f4e6c8";
    return [
        // red plastic stool
        { path: [[x - 6, 86], [x - 4, 86], [x - 5.5, 94], [x - 7.5, 94]], color: "#a8342c" },
        { path: [[x + 4, 86], [x + 6, 86], [x + 7.5, 94], [x + 5.5, 94]], color: "#a8342c" },
        { rect: [x - 8, 84.5, 16, 2.5], round: 1, color: "#c8443a" },

        // body, leaning toward the pork
        { path: [[x - 5, 84.5], [x - 5.5, 78], [x - 3.5, 73], [x + 1, 73], [x + 5, 78], [x + 6.5, 84.5]], color: fur },
        { circle: [x + 2.5, 81, 3.6], color: fur },
        { path: [[x - 4.5, 74.5], [x - 1.5, 74.5], [x - 2, 81], [x - 4.5, 81]], color: pale },
        { rect: [x - 5.5, 79, 2.2, 6], round: 1.1, color: pale },
        { rect: [x - 2.5, 79, 2.2, 6], round: 1.1, color: pale },
        { path: [[x + 2, 75], [x + 4.5, 77.5], [x + 1.5, 77]], color: stripe },
        { path: [[x + 3.5, 78.5], [x + 5.8, 81], [x + 2.5, 80]], color: stripe },

        // head
        { path: [[x - 7.2, 69], [x - 6.5, 64.5], [x - 3, 67]], color: fur },
        { path: [[x - 2, 67], [x + 1.5, 64.5], [x + 2.2, 69]], color: fur },
        { circle: [x - 2.5, 70.8, 4.8], color: fur },
        { path: [[x - 3.5, 66.2], [x - 1.5, 66.2], [x - 2.5, 68.4]], color: stripe },
        { circle: [x - 4.6, 70, 1], color: "#1c1420" },
        { circle: [x - 0.8, 70, 1], color: "#1c1420" },
        { circle: [x - 4.9, 69.7, 0.35], color: "#ffffff" },
        { circle: [x - 1.1, 69.7, 0.35], color: "#ffffff" },
        { circle: [x - 3.5, 72.8, 1.4], color: pale },
        { circle: [x - 1.7, 72.8, 1.4], color: pale },
        { path: [[x - 3.2, 71.5], [x - 2, 71.5], [x - 2.6, 72.3]], color: "#c8506a" },
        { rect: [x - 9.5, 71.8, 4, 0.25], color: pale },
        { rect: [x - 9.3, 73.2, 4, 0.25], color: pale },
        { rect: [x + 0.5, 71.8, 4, 0.25], color: pale },
        { rect: [x + 0.3, 73.2, 4, 0.25], color: pale },
    ];
}
