// As much as is allowed: 500 pieces of paper that fall. They fall by themselves, so one answer is enough. The measurement
// also turns new colours with every beat on.
const PIECES = 500, ON_BEATS = false;
let width = 178;
const COLORS = ["#ffb224", "#ff6369", "#5cc8ff", "#b58cff"];

function hear(event) {
    if (event.what === "start") width = event.width;
    if (event.what !== "start" && !(ON_BEATS && event.what === "beat")) return;
    const shapes = [];
    for (let number = 0; number < PIECES; number++) {
        const x = (number * 61.8) % width, over = 4000 + (number % 7) * 600;
        const y = -((number * 37) % 100);
        shapes.push({
            path: [[x, y], [x + 1, y + 0.4], [x + 0.7, y + 1.4], [x - 0.3, y + 1]],
            color: COLORS[(number + (event.beat || 0)) % COLORS.length], alpha: 0.8,
            move: { by: [(number % 5) * 3 - 6, 200], from: 0, over, again: true },
        });
    }
    return { shapes };
}
