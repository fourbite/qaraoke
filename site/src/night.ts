import type { Language } from "./words.ts"

/** The parts of the guide that the steps lead to, as its headings are called there. */
export const guideParts = {
  start: { th: "เปิดครั้งแรก", en: "the-first-start" },
  songs: { th: "ใส่เพลงของคุณ", en: "add-your-songs" },
  find: { th: "หาเพลงและต่อคิว", en: "find-a-song-and-queue-the-next" },
  sing: { th: "ร้อง", en: "sing" },
  party: { th: "จัดปาร์ตี้", en: "at-a-party" },
} satisfies Record<string, Record<Language, string>>

/** The colours of the light in the room, by their names in `night.css`. */
export const roomLights = ["amber", "red", "blue"] as const
/** Fireworks have one more, as in the app. */
export const lights = [...roomLights, "violet"] as const
export type Light = (typeof lights)[number]

type Step = {
  name: "start" | "songs" | "find" | "sing" | "break" | "count" | "midnight"
  clock: string
  light: (typeof roomLights)[number]
  guide: keyof typeof guideParts
}

export const steps: ReadonlyArray<Step> = [
  { name: "start", clock: "19:00", light: "amber", guide: "start" },
  { name: "songs", clock: "19:05", light: "blue", guide: "songs" },
  { name: "find", clock: "19:10", light: "red", guide: "find" },
  { name: "sing", clock: "20:00", light: "amber", guide: "sing" },
  { name: "break", clock: "22:00", light: "blue", guide: "party" },
  { name: "count", clock: "23:55", light: "amber", guide: "party" },
  { name: "midnight", clock: "00:00", light: "red", guide: "party" },
]

export type StepName = Step["name"]

/** The first screen, and then the steps. */
export const partCount = steps.length + 1

/** A part comes up when its upper edge has passed this much of the screen, from the bottom. */
const EARLY = 0.4

/**
 * Which part is on the television, and how much of it has gone by, from 0 to 1. `top` is where the night begins on the
 * screen and `height` how long all of it is, both in pixels.
 */
export function placeAt(top: number, height: number) {
  const parts = (-top / height) * partCount + EARLY
  const part = Math.min(partCount - 1, Math.max(0, Math.floor(parts)))
  return { part, along: Math.min(1, Math.max(0, parts - part)) }
}

const CORNER = 0.35
const LAST_SECONDS = 10

/** The seconds until midnight: the last five minutes in the corner go by quickly, and then 10 to 1. */
export function secondsLeft(along: number) {
  if (along < CORNER) {
    return Math.round(300 - (along / CORNER) * (299 - LAST_SECONDS))
  }
  const number = Math.floor(((along - CORNER) / (1 - CORNER)) * LAST_SECONDS)
  return Math.max(1, LAST_SECONDS - number)
}

export function fillsScreen(seconds: number) {
  return seconds <= LAST_SECONDS
}

/** As the app writes it: `4:05`. */
export function timeOf(seconds: number) {
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`
}

/** The year that the next midnight of 31 December brings, in the calendar of the language. */
export function nextYear(today: Date, language: Language) {
  const year = today.getFullYear() + 1
  return language === "th" ? year + 543 : year
}

export type Sound = { key: number; speed: number; hasGuide: boolean }
export const ownSound: Sound = { key: 0, speed: 100, hasGuide: true }

/** What the keys of the stage do, with the limits of the app. */
export const stageKeys = {
  up: (sound: Sound) => ({ ...sound, key: Math.min(12, sound.key + 1) }),
  down: (sound: Sound) => ({ ...sound, key: Math.max(-12, sound.key - 1) }),
  slower: (sound: Sound) => ({
    ...sound,
    speed: Math.max(50, sound.speed - 5),
  }),
  guide: (sound: Sound) => ({ ...sound, hasGuide: !sound.hasGuide }),
}

export type StageKey = keyof typeof stageKeys

/** Quick flashes are dangerous to some people, so no more than two start in a second. As long as in the app. */
export const fireworks = { every: 620, count: 24, atOnce: 4 }

/** Where a firework is, in percent of the room. Each is far from the one before. */
export function fireworkAt(index: number) {
  const golden = (index * 0.618034) % 1
  return {
    x: Math.round(8 + golden * 84),
    y: Math.round(12 + ((index * 0.37) % 1) * 34),
    light: lights[index % lights.length],
  }
}
