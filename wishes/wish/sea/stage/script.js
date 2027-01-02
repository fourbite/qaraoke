// The words take 34.5 to 72.3. The sunset stays above them and everything bright
// that moves stays below them; only dark sea is behind them.
const HORIZON = 32;

function hear(event) {
    if (event.what !== "start") {
        return;
    }
    const width = event.width;
    return {
        lyrics: { y: 45, size: 0.7, sung: "#ffc46b", rest: "#f5f3ff" },
        parts: [
            { name: "sky", shapes: sky(width) },
            { name: "sea", shapes: sea(width) },
            { name: "boats", shapes: boats(width) },
            { name: "shore", shapes: shore(width) },
        ],
    };
}

function sky(width) {
    const sun = width * 0.68;
    return [
        { rect: [0, 0, width, 11], color: "#1c1436" },
        { rect: [0, 11, width, 8], color: "#2e1a42" },
        { rect: [0, 19, width, 7], color: "#52243f" },
        { rect: [0, 26, width, 6], color: "#7d3342" },
        { path: halfDisc(sun, HORIZON, 13), color: "#ffb55c" },
        // clouds drifting across the sun with the wind
        cloud(sun - 22, 23, 24, 9000),
        cloud(sun + 2, 27.5, 18, 12000),
        island(width * 0.08, 1),
        island(width * 0.27, 0.55),
    ];
}

function halfDisc(x, y, radius) {
    return Array.from({ length: 25 }, (_, i) => {
        const angle = Math.PI + (Math.PI * i) / 24;
        return [x + radius * Math.cos(angle), y + radius * Math.sin(angle)];
    });
}

function cloud(x, y, length, over) {
    return {
        rect: [x, y, length, 1.4],
        round: 0.7,
        color: "#6a2b41",
        move: { by: [6, 0], over: over, again: "back" },
    };
}

function island(x, s) {
    const points = [[-16, 0], [-9, -6], [-4, -7], [1, -12], [6, -8], [11, -5], [17, 0]];
    return { path: points.map((p) => [x + p[0] * s, HORIZON + p[1] * s]), color: "#2a1830" };
}

function sea(width) {
    const shapes = [{ rect: [0, HORIZON, width, 100 - HORIZON], color: "#1a1b39" }];
    for (let i = 0; i < 24; i++) {
        shapes.push({
            rect: [((i * 41) % 100) / 100 * (width - 12), 36 + i * 1.6, 7 + (i % 3) * 3, 0.6],
            color: "#262a4a",
        });
    }
    // the sun on the water, below the words
    const sun = width * 0.68;
    for (let i = 0; i < 9; i++) {
        const length = 20 - i * 1.5 + (i % 2) * 3;
        shapes.push({
            rect: [sun - length / 2, 74 + i * 2.3, length, 0.8],
            round: 0.4,
            color: i % 2 === 0 ? "#b96a4a" : "#8a4a4a",
            move: { by: [i % 2 === 0 ? 2.5 : -2.5, 0], over: 2200 + i * 170, from: -i * 500, again: "back" },
        });
    }
    return shapes;
}

// A longtail boat with its bow at x on the waterline y. s is its size, and
// heading is 1 when it goes to the left and -1 when it goes to the right.
function longtail(x, y, s, heading) {
    const at = (dx, dy) => [x + dx * s * heading, y + dy * s];
    const path = (points, color) => ({ path: points.map((p) => at(p[0], p[1])), color: color });
    const box = (dx, dy, w, h, color) => {
        const [left, top] = at(heading === 1 ? dx : dx + w, dy);
        return { rect: [left, top, w * s, h * s], color: color };
    };
    const [headX, headY] = at(36.5, -11);
    const [sprayX, sprayY] = at(57, -0.5);
    return [
        box(17, -12, 1, 9, "#4a2c2c"),
        box(30, -12, 1, 9, "#4a2c2c"),
        box(14, -14, 20, 2.2, "#3f7f86"),
        { circle: [headX, headY, 1.8 * s], color: "#c98a6a" },
        box(35, -9.5, 3.2, 6, "#5a4a78"),
        box(39, -9, 5, 3.4, "#6d6580"),
        path([[43, -8], [44, -8.6], [56.5, 0], [55.5, 0.6]], "#8b8398"),
        path([[0, -13], [5, -7], [11, -4], [34, -4], [43, -6.5], [38, 0.5], [11, 0.5], [4, -5]], "#8a4d30"),
        box(10, -2.4, 29, 0.9, "#d08a4e"),
        box(0.5, -11.6, 3.4, 1.4, "#ff6f61"),
        box(1.6, -10, 3.4, 1.4, "#ffd27a"),
        box(2.8, -8.4, 3.4, 1.4, "#5cc8ff"),
        { circle: [sprayX, sprayY, 1.4 * s], color: "#9c93b8", move: { grow: 1.6, alpha: 0.3, over: 500, again: "back" } },
        box(59, 0, 7, 0.7, "#6d6a92"),
        box(68, 0.6, 5, 0.6, "#4b4a70"),
    ];
}

function passing(x, y, s, heading, width, over, from) {
    return {
        group: [{ group: longtail(x, y, s, heading), move: { by: [0, 0.6], over: 1300, again: "back" } }],
        move: { by: [-heading * (width + 90), 0], over: over, from: from, again: true },
    };
}

function boats(width) {
    return [
        passing(-6, 81, 0.55, -1, width, 46000, -30000),
        passing(width + 6, 91.5, 1, 1, width, 30000, -11000),
    ];
}

function shore(width) {
    return [
        {
            path: [[0, 94], [width * 0.18, 93], [width * 0.45, 97], [width, 96], [width, 100], [0, 100]],
            color: "#4d3446",
        },
        // a plastic stool with a cat watching the boats
        { path: [[5, 88], [7, 88], [5.5, 96], [3.5, 96]], color: "#a83b45" },
        { path: [[12, 88], [14, 88], [15.5, 96], [13.5, 96]], color: "#a83b45" },
        { rect: [3.5, 86, 12, 2.4], round: 1, color: "#d9505a" },
        {
            group: [
                { circle: [6, 84, 5], alpha: 0 },
                { path: [[6, 85], [1.5, 83], [0.8, 79], [2.2, 79], [2.8, 82], [6.5, 83.5]], color: "#d99a5b" },
            ],
            move: { turn: 10, over: 1800, again: "back" },
        },
        { circle: [8.5, 82.8, 3.4], color: "#d99a5b" },
        { circle: [10.5, 79, 2.4], color: "#d99a5b" },
        { path: [[8.4, 78], [8.8, 74.8], [10.4, 76.9]], color: "#d99a5b" },
        { path: [[10.8, 76.9], [12.4, 74.8], [12.7, 78]], color: "#d99a5b" },
    ];
}
