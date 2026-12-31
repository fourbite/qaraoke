// As much as is allowed: 500 pieces of paper that fall. They fall by themselves, so one answer is enough.
const PIECES = 500;
const COLORS = ["#ffb224", "#ff6369", "#5cc8ff", "#b58cff"];

function hear(event) {
    if (event.what !== "start") return;
    const shapes = [];
    for (let number = 0; number < PIECES; number++) {
        const x = (number * 61.8) % event.width, over = 4000 + (number % 7) * 600;
        const y = -((number * 37) % 100);
        shapes.push({
            path: [[x, y], [x + 1, y + 0.4], [x + 0.7, y + 1.4], [x - 0.3, y + 1]],
            color: COLORS[number % COLORS.length], alpha: 0.8,
            move: { by: [(number % 5) * 3 - 6, 200], turn: 720, over, again: true },
        });
    }
    return { parts: [{ name: "paper", shapes }] };
}
