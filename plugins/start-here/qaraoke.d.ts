// What a script for Qaraoke hears and draws, for an editor. The app has no use for this file.
// It is written from the list of words that the app reads by, so change nothing here.

/** The app calls it when something happens. Nothing, or null, changes nothing. */
declare function hear(event: HearEvent): Picture | null | void;

/** An event of a later version can have another `what`. Leave those out. */
type HearEvent = StartEvent | LineEvent | BeatEvent | PointsEvent;

/** A song begins, or its screen got another shape. Draw everything each time. */
interface StartEvent {
    what: "start";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** How wide the screen is. It is always 100 high, and 177.8 wide on a television. */
    width: number;
    /** The title of the song. */
    title: string;
    /** How many songs there were before it since the app was started. */
    number: number;
    /** Who sings, or an empty text. */
    singer: string;
    /** The answers to the questions in plugin.json, by their id. */
    settings: { [id: string]: any };
}

/** Another line of the lyrics is on. */
interface LineEvent {
    what: "line";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** Its number. The first is 0. */
    line: number;
    /** Its words. */
    text: string;
}

/** A beat of the music. */
interface BeatEvent {
    what: "beat";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** Its place in the bar. The first is 0, and the next ones are 1, 2 and so on. */
    beat: number;
    /** The number of the bar. The first is 0. */
    bar: number;
    /** How long it is until the next beat, in milliseconds. */
    every: number;
}

/** A song has ended with a score. Only for remembering it: the next song begins with an empty picture. */
interface PointsEvent {
    what: "points";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The score, from 0 to 100. */
    points: number;
    /** The song that it is for, with the number that its start had. */
    number: number;
}

/** What hear gives back. What it leaves out stays as it was. */
interface Picture {
    /** All parts, in the order in which they are drawn, the lowest first. One that is not in the list goes away. */
    parts?: Part[];
    /** Where the lyrics are. Only with place stage, and only in the answer to start and to line. */
    lyrics?: Lyrics;
}

/** Where the app draws the words of the song, and in which colors. */
interface Lyrics {
    /** The middle of the line that is sung. From 30 to 85, and 50 without it. */
    y?: number;
    /** For one unit of the usual size. From 0.5 to 1, and 1 without it. */
    size?: number;
    /** The part that is sung already. */
    sung?: Color;
    /** The part that comes. */
    rest?: Color;
}

/** Shapes that are drawn again together. */
interface Part {
    /** Another one for each part. */
    name: string;
    /** The lowest first. Without it, the part keeps the shapes that it has, which costs nothing. */
    shapes?: Shape[];
}

/** Where a shape goes, and for how long. The app moves it, without another answer. */
interface Move {
    /** So far to the right and down. */
    by?: [x: number, y: number];
    /** So many degrees with the clock, around its middle. From -10000 to 10000, and 0 without it. */
    turn?: number;
    /** So many times as large, from its middle. From 0 to 20, and 1 without it. */
    grow?: number;
    /** Its alpha goes to this part of what it is. From 0 to 1, and 1 without it. */
    alpha?: number;
    /** When it begins, in milliseconds of the song, such as event.at. From -100000000 to 100000000, and 0 without it. */
    from?: number;
    /** How long one way takes, in milliseconds. From 50 to 10000000, and 1000 without it. */
    over?: number;
    /** true goes on again and again from the start, and "back" goes there and back. */
    again?: boolean | "back";
}

type Shape = RectShape | CircleShape | PathShape | TextShape | ImageShape | GroupShape;

/** What every shape can have as well. */
interface EveryShape {
    /** White without it. An image and a group have none. */
    color?: Color;
    /** How much of it covers what is below it. From 0 to 1, and 1 without it. */
    alpha?: number;
    /** How it moves by itself. */
    move?: Move;
}

/** A rectangle. */
interface RectShape extends EveryShape {
    /** The corner at the top left, and its size. */
    rect: [x: number, y: number, width: number, height: number];
    /** The radius of its corners, up to half of the shorter side. From 0 to 10000, and 0 without it. */
    round?: number;
}

/** A circle. */
interface CircleShape extends EveryShape {
    /** Its middle and its radius. */
    circle: [x: number, y: number, radius: number];
}

/** A filled shape with corners. */
interface PathShape extends EveryShape {
    /** 3 to 100 points. Its sides may touch, but not cross. */
    path: [x: number, y: number][];
}

/** One line of text. It never turns. */
interface TextShape extends EveryShape {
    /** Up to 100 letters, without picture letters such as the face of a cat. */
    text: string;
    /** Its middle. */
    at: [x: number, y: number];
    /** Its height. From 1 to 20, and 6 without it. */
    size?: number;
}

/** A picture of the package. It never turns. */
interface ImageShape extends EveryShape {
    /** The name of the file: a JPEG, PNG or WebP. */
    image: string;
    /** The corner at the top left, and its size. */
    at: [x: number, y: number, width: number, height: number];
}

/** Shapes that move together. */
interface GroupShape extends EveryShape {
    /** The lowest first. Groups are up to four deep. */
    group: Shape[];
}

/** Like "#ffb224". */
type Color = `#${string}`;
