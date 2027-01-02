// What a script for Qaraoke hears and draws, for an editor. The app has no use for this file.
// It is written from the list of words that the app reads by, so change nothing here.

/** The app calls it when something happens. Nothing, or null, changes nothing. */
declare function hear(event: HearEvent): Picture | null | void;

/** An event of a later version can have another `what`. Leave those out. */
type HearEvent = StartEvent | LineEvent | BeatEvent | TuneEvent | PauseEvent | PlayEvent | EndEvent | QueueEvent | FoundEvent | KeyEvent | PhoneEvent | WakeEvent | VoiceEvent | RefusedEvent;

/** A song begins, or its screen got another shape. Draw everything each time. */
interface StartEvent {
    what: "start";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The same on the clock of the app, which goes on during a pause and between two songs. */
    now: number;
    /** How wide the screen is. It is always 100 high, and 177.8 wide on a television. */
    width: number;
    /** The title of the song. */
    title: string;
    /** Who the song is by, or an empty text. */
    artist: string;
    /** How long the song is, in milliseconds. */
    length: number;
    /** So many semitones higher, or lower when it is below 0. */
    key: number;
    /** In percent. 100 is the usual one. */
    speed: number;
    /** Whether the guide melody is on. */
    guide: boolean;
    /** How many songs there were before it since the app was started. */
    number: number;
    /** Who sings, or an empty text. */
    singer: string;
    /** The answers to the questions in plugin.json, by their id. */
    settings: { [id: string]: any };
    /** What an answer gave in remember last, also days ago, or null. */
    remembered: any;
}

/** Another line of the lyrics is on. */
interface LineEvent {
    what: "line";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The same on the clock of the app, which goes on during a pause and between two songs. */
    now: number;
    /** Its number. The first is 0. */
    line: number;
    /** Its words. */
    text: string;
    /** Its pieces, each with when it is sung: [[12000, "la "], [12400, "la"]]. */
    times: [at: number, text: string][];
}

/** A beat of the music. */
interface BeatEvent {
    what: "beat";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The same on the clock of the app, which goes on during a pause and between two songs. */
    now: number;
    /** Its place in the bar. The first is 0, and the next ones are 1, 2 and so on. */
    beat: number;
    /** The number of the bar. The first is 0. */
    bar: number;
    /** How long it is until the next beat, in milliseconds. */
    every: number;
}

/** The song is played in another way now. */
interface TuneEvent {
    what: "tune";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The same on the clock of the app, which goes on during a pause and between two songs. */
    now: number;
    /** So many semitones higher, or lower when it is below 0. */
    key: number;
    /** In percent. 100 is the usual one. */
    speed: number;
    /** Whether the guide melody is on. */
    guide: boolean;
}

/** The song stands still. */
interface PauseEvent {
    what: "pause";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The same on the clock of the app, which goes on during a pause and between two songs. */
    now: number;
}

/** It goes on. */
interface PlayEvent {
    what: "play";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The same on the clock of the app, which goes on during a pause and between two songs. */
    now: number;
}

/** A song has ended. Only for remembering it: the next song begins with an empty picture. */
interface EndEvent {
    what: "end";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The same on the clock of the app, which goes on during a pause and between two songs. */
    now: number;
    /** The score, from 0 to 100, or null when there is none. */
    points: number | null;
    /** The song that it is for, with the number that its start had. */
    number: number;
}

/** Other songs wait, or in another order. It also comes when the script begins. */
interface QueueEvent {
    what: "queue";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The same on the clock of the app, which goes on during a pause and between two songs. */
    now: number;
    /** The first 50, the next one first. Each has an id, a title, an artist, a singer, and own, which is true when this script has put it there. */
    songs: WaitingSong[];
    /** How many there are. */
    count: number;
}

/** The answer to a search. */
interface FoundEvent {
    what: "found";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The same on the clock of the app, which goes on during a pause and between two songs. */
    now: number;
    /** What it was for. */
    search: string;
    /** Up to 20. Each has a song, which is its number for add, a title and an artist. */
    songs: FoundSong[];
}

/** Somebody pressed a key that the script asked for with keys. */
interface KeyEvent {
    what: "key";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The same on the clock of the app, which goes on during a pause and between two songs. */
    now: number;
    /** Its name, such as F1. */
    key: string;
}

/** A guest pressed a button or wrote something. Only with phones in uses, and after a yes to it. Cut the name and the text before you keep them: together they can be too long for a text in a picture. */
interface PhoneEvent {
    what: "phone";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The same on the clock of the app, which goes on during a pause and between two songs. */
    now: number;
    /** The name of the button, or an empty text. */
    button: string;
    /** What the guest wrote, up to 80 characters, or an empty text. */
    text: string;
    /** The name that the guest gave, up to 40 characters. */
    name: string;
}

/** The time has come that the script asked for with wake. */
interface WakeEvent {
    what: "wake";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The same on the clock of the app, which goes on during a pause and between two songs. */
    now: number;
}

/** What the microphone hears, ten times in a second. Only with microphone in uses, and after a yes to it. */
interface VoiceEvent {
    what: "voice";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The same on the clock of the app, which goes on during a pause and between two songs. */
    now: number;
    /** How loud it is, from 0 to 1. */
    loud: number;
    /** The note that somebody sings, as in MIDI, or null. 60 is the C in the middle. */
    high: number | null;
}

/** Something that the script wanted to do was not done. */
interface RefusedEvent {
    what: "refused";
    /** When it happens, in milliseconds of the song. */
    at: number;
    /** The same on the clock of the app, which goes on during a pause and between two songs. */
    now: number;
    /** Its name, such as add. */
    do: string;
    /** person: somebody has just done the same. many: it was too much for a minute. full: three songs of the script wait already. gone: it is not there. now: it is no time for that. */
    why: "person" | "many" | "full" | "gone" | "now";
}

/** A song that waits. */
interface WaitingSong {
    /** For move and remove. */
    id: number;
    /** Its title. */
    title: string;
    /** Who the song is by, or an empty text. */
    artist: string;
    /** Who wants to sing it, or an empty text. */
    singer: string;
    /** Whether this script has put it there. Only those can be moved and removed. */
    own: boolean;
}

/** A song that a search has found. */
interface FoundSong {
    /** For add. */
    song: number;
    /** Its title. */
    title: string;
    /** Who the song is by, or an empty text. */
    artist: string;
}

/** What hear gives back. What it leaves out stays as it was. */
interface Picture {
    /** All parts, in the order in which they are drawn, the lowest first. One that is not in the list goes away. */
    parts?: Part[];
    /** Where the lyrics are. Only with place stage, and only in the answer to start and to line. */
    lyrics?: Lyrics;
    /** Up to 8 things to do at the party. */
    do?: Act[];
    /** To hear wake so many milliseconds later, from 100 to a day. Another one takes its place. */
    wake?: number;
    /** To hear these keys, and no others from now on. */
    keys?: ("F1" | "F2" | "F3" | "F4" | "F5" | "F6" | "F7" | "F8")[];
    /** What guests have on their phones from now on. An empty object takes it away. Only with phones in uses, and after a yes to it. */
    phones?: Phones;
    /** To get this back as remembered in every start from now on. Up to 64 KB, and null forgets it. */
    remember?: any;
}

/** What guests have on their phones. */
interface Phones {
    /** Up to 6 different names of up to 12 characters. The event phone says which one somebody pressed. */
    buttons?: string[];
    /** Whether guests can write a text. The event phone has it. */
    write?: boolean;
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

type Act = SearchAct | AddAct | MoveAct | RemoveAct | PauseAct | NextAct | KeyAct | SpeedAct | PlaceAct | GuideAct | SayAct | SoundAct;

/** Looks for songs with this text. The event found has them. */
interface SearchAct {
    /** Looks for songs with this text. The event found has them. */
    search: string;
}

/** Puts a song at the end of the queue, by its song in found. Up to three of a script wait. */
interface AddAct {
    /** Puts a song at the end of the queue, by its song in found. Up to three of a script wait. */
    add: number;
}

/** Moves a song of its own that waits, by its id in queue. */
interface MoveAct {
    /** Moves a song of its own that waits, by its id in queue. */
    move: number;
    /** Only with move, which needs it: the new place. 0 is the next one. */
    to: number;
}

/** Takes a song of its own out of the queue, by its id. */
interface RemoveAct {
    /** Takes a song of its own out of the queue, by its id. */
    remove: number;
}

/** Holds the song, or goes on with false. */
interface PauseAct {
    /** Holds the song, or goes on with false. */
    pause: boolean;
}

/** Leaves the song for the next one. Only true. */
interface NextAct {
    /** Leaves the song for the next one. Only true. */
    next: boolean;
}

/** In which key the song is, in semitones from its own. */
interface KeyAct {
    /** In which key the song is, in semitones from its own. */
    key: number;
}

/** How fast it is, in percent. */
interface SpeedAct {
    /** How fast it is, in percent. */
    speed: number;
}

/** Goes to this place in the song, in milliseconds. */
interface PlaceAct {
    /** Goes to this place in the song, in milliseconds. */
    place: number;
}

/** Turns the guide melody on or off. */
interface GuideAct {
    /** Turns the guide melody on or off. */
    guide: boolean;
}

/** Says one line of up to 60 letters at the top of the stage, for six seconds. */
interface SayAct {
    /** Says one line of up to 60 letters at the top of the stage, for six seconds. */
    say: string;
}

/** Plays a .wav file of the package. */
interface SoundAct {
    /** Plays a .wav file of the package. */
    sound: string;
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
