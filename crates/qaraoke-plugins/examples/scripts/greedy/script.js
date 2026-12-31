// Takes all that the limits give, and moves most of it: 500 shapes with 5,000 points and 2,000 letters. Six of these
// together use up what a frame may cover, so all of them are drawn.
const PATHS = 50, POINTS = 100, TEXTS = 20, TILES = 430;

function star(x, y, number) {
    const points = [];
    for (let corner = 0; corner < POINTS; corner++) {
        const turn = (corner * 2 * Math.PI) / POINTS, radius = corner % 2 ? 1 : 0.4;
        points.push([x + radius * Math.cos(turn), y + radius * Math.sin(turn)]);
    }
    return {
        path: points, color: "#3a3a60", alpha: 0.5,
        move: { by: [30, number % 2 ? 10 : -10], turn: 360, grow: 1.2, over: 4000 + number * 37, again: "back" },
    };
}

function hear(event) {
    if (event.what !== "start") return;
    const { width } = event;
    const paths = [], texts = [], tiles = [];
    for (let number = 0; number < PATHS; number++) {
        paths.push(star((number * 61.8) % width, (number * 38.2) % 100, number));
    }
    for (let number = 0; number < TEXTS; number++) {
        texts.push({
            text: "ร้องเพลงกัน".repeat(9), at: [width / 2, 2 + number * 5], size: 1, color: "#55557a",
            move: { by: [20, 0], over: 3000 + number * 50, again: "back" },
        });
    }
    for (let number = 0; number < TILES; number++) {
        tiles.push({
            rect: [(number * 61.8) % (width - 7), (number * 23.6) % 93, 7, 7], color: "#202040", alpha: 0.3, round: 2,
            move: { by: [0, 3], over: 2000 + number * 10, again: "back" },
        });
    }
    return { parts: [
        { name: "paths", shapes: paths }, { name: "texts", shapes: texts }, { name: "tiles", shapes: tiles },
    ] };
}
