// The points of two teams. Whoever sings next belongs to the other team.
let width = 178;
const teams = [
    { name: "ส้ม", color: "#ffb224", points: 0, sung: 0, before: 0 },
    { name: "ฟ้า", color: "#5cc8ff", points: 0, sung: 0, before: 0 },
];
let turn = 0;
let singer = "";
let changed = 0;

function side(team, number) {
    const x = number ? width - 13 : 1;
    const mean = team.sung ? team.points / team.sung : 0;
    const height = 0.23 * mean, before = 0.23 * team.before;
    return [
        { rect: [x, 2, 12, 9], round: 1.5, color: turn === number ? team.color : "#26263a" },
        { text: team.name, at: [x + 6, 6.5], size: 4.5, color: turn === number ? "#0b0b12" : "#f5f3ff" },
        { rect: [x, 13, 12, 32], round: 1, color: "#171722", alpha: 0.9 },
        {
            rect: [x + 1, 44 - before, 10, height], color: team.color,
            move: { by: [0, before - height], from: changed, over: 600 },
        },
        { text: String(Math.round(mean)), at: [x + 6, 17], size: 5, color: "#f5f3ff" },
    ];
}

function hear(event) {
    switch (event.what) {
    case "start":
        width = event.width;
        break;
    case "next":
        turn = event.number % 2;
        singer = event.singer;
        changed = 0;
        for (const team of teams) team.before = team.sung ? team.points / team.sung : 0;
        break;
    case "points":
        teams[turn].points += event.points;
        teams[turn].sung += 1;
        break;
    default:
        return;
    }
    const name = singer ? [{ text: singer, at: [width / 2, 6], size: 5, color: teams[turn].color }] : [];
    return { parts: [{ name: "teams", shapes: [...side(teams[0], 0), ...side(teams[1], 1), ...name] }] };
}
