// The points of two teams. Whoever sings next belongs to the other team, and 1 or 2 cheers for one.
let width = 178;
const teams = [
    { name: "ส้ม", color: "#ffb224", points: 0, sung: 0, before: 0 },
    { name: "ฟ้า", color: "#5cc8ff", points: 0, sung: 0, before: 0 },
];
let turn = 0;
let singer = "";
let changed = 0;
let cheer = null;

function side(team, number) {
    const x = number ? width - 13 : 1;
    const mean = team.sung ? team.points / team.sung : 0;
    // A shape cannot grow, so the bar comes up from behind the name.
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

function hands() {
    if (!cheer) return [];
    const x = cheer.team ? width - 7 : 7;
    return [0, 1, 2, 3, 4].map((number) => ({
        circle: [x + (number - 2) * 2, 50, 1], color: teams[cheer.team].color,
        move: { by: [(number - 2) * 3, -30], alpha: 0, from: cheer.at, over: 1200 },
    }));
}

function hear(event) {
    switch (event.what) {
    case "start":
        width = event.width;
        event.settings.teams.forEach((name, number) => { teams[number].name = name; });
        break;
    case "next":
        turn = event.number % 2;
        singer = event.singer;
        break;
    case "points":
        for (const team of teams) team.before = team.sung ? team.points / team.sung : 0;
        teams[turn].points += event.points;
        teams[turn].sung += 1;
        changed = event.at;
        break;
    case "key":
        cheer = { team: event.key === "2" ? 1 : 0, at: event.at };
        break;
    default:
        return;
    }
    const name = singer ? [{ text: singer, at: [width / 2, 6], size: 5, color: teams[turn].color }] : [];
    return { shapes: [...side(teams[0], 0), ...side(teams[1], 1), ...hands(), ...name] };
}
