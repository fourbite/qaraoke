// Takes all that the limits give, and moves all of it: large paths with many corners, long texts, and
// layers over the whole screen.
const PATHS = 50, POINTS = 100, TEXTS = 20, LAYERS = 430;

function star(x, y, number) {
    const points = [];
    for (let corner = 0; corner < POINTS; corner++) {
        const turn = (corner * 2 * Math.PI) / POINTS, radius = corner % 2 ? 25 : 8;
        points.push([x + radius * Math.cos(turn), y + radius * Math.sin(turn)]);
    }
    return {
        path: points, color: "#3a3a60", alpha: 0.1,
        move: { by: [30, number % 2 ? 10 : -10], turn: 360, grow: 1.5, over: 4000 + number * 37, again: "back" },
    };
}

function hear(event) {
    if (event.what !== "start") return;
    const { width } = event;
    const paths = [], texts = [], layers = [];
    for (let number = 0; number < PATHS; number++) {
        paths.push(star((number * 61.8) % width, (number * 38.2) % 100, number));
    }
    for (let number = 0; number < TEXTS; number++) {
        texts.push({
            text: "ร้องเพลงกัน".repeat(9), at: [width / 2, number * 5], size: 3, color: "#55557a",
            move: { by: [20, 0], over: 3000 + number * 50, again: "back" },
        });
    }
    for (let number = 0; number < LAYERS; number++) {
        layers.push({ rect: [0, 0, width, 100], color: "#101020", alpha: 0.02 });
    }
    return { parts: [
        { name: "paths", shapes: paths }, { name: "texts", shapes: texts }, { name: "layers", shapes: layers },
    ] };
}
