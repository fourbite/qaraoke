// The points of two teams. The songs belong to them in turn, by their number.
let width = 178;
const teams = [
    { name: "ส้ม", color: "#ffb224", points: 0, sung: 0, before: 0, mean: 0 },
    { name: "ฟ้า", color: "#5cc8ff", points: 0, sung: 0, before: 0, mean: 0 },
];
let song = -1;
let singer = "";

function side(team, number) {
    const x = number ? width - 13 : 1;
    const height = 0.23 * team.mean, before = 0.23 * team.before;
    const turn = song % 2;
    return [
        { rect: [x, 2, 12, 9], round: 1.5, color: turn === number ? team.color : "#26263a" },
        { text: team.name, at: [x + 6, 6.5], size: 4.5, color: turn === number ? "#0b0b12" : "#f5f3ff" },
        { rect: [x, 13, 12, 32], round: 1, color: "#171722", alpha: 0.9 },
        {
            rect: [x + 1, 44 - before, 10, height], color: team.color,
            move: { by: [0, before - height], from: 0, over: 600 },
        },
        { text: String(Math.round(team.mean)), at: [x + 6, 17], size: 5, color: "#f5f3ff" },
    ];
}

function hear(event) {
    if (event.what === "end") {
        // Nobody sang into a microphone.
        if (event.points === null) return;
        // The song may be one whose start was never heard, so its own number says which team it is.
        const team = teams[event.number % 2];
        team.points += event.points;
        team.sung += 1;
        // What is drawn now is not seen any more. The next song shows it.
        return;
    }
    if (event.what !== "start") return;
    width = event.width;
    singer = event.singer;
    // The start of the same song comes again, for example when the window gets another shape.
    if (event.number !== song) {
        song = event.number;
        for (const team of teams) {
            team.before = team.mean;
            team.mean = team.sung ? team.points / team.sung : 0;
        }
    }
    const name = singer ? [{ text: singer, at: [width / 2, 6], size: 5, color: teams[song % 2].color }] : [];
    return { parts: [{ name: "teams", shapes: [...side(teams[0], 0), ...side(teams[1], 1), ...name] }] };
}
