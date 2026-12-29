import { expect, test } from "vitest"
import {
  fillsScreen,
  fireworkAt,
  fireworks,
  lights,
  nextYear,
  ownSound,
  partCount,
  placeAt,
  secondsLeft,
  stageKeys,
  timeOf,
} from "../src/night"

const height = partCount * 1000

test.each([
  ["before the night", 500, 0],
  ["at the top", 0, 0],
  ["just before the first step", -599, 0],
  ["when the first step is far enough up", -600, 1],
  ["when a step fills the screen", -3000, 3],
  ["at the end", -7000, 7],
  ["after the night", -20_000, 7],
])("%s, the right part is on the television", (_, top, part) => {
  expect(placeAt(top, height).part).toBe(part)
})

test("how much of a part has gone by", () => {
  expect(placeAt(-600, height).along).toBeCloseTo(0)
  expect(placeAt(-1000, height).along).toBeCloseTo(0.4)
  expect(placeAt(-1599, height).along).toBeCloseTo(0.999)
  expect(placeAt(9000, height).along).toBe(0)
  expect(placeAt(-20_000, height).along).toBe(1)
})

test("the countdown shows the last minutes, and then every number from 10 to 1", () => {
  const shown = Array.from({ length: 10_001 }, (_, i) =>
    secondsLeft(i / 10_000)
  )
  expect(shown[0]).toBe(300)
  expect(shown).toEqual([...shown].sort((a, b) => b - a))
  expect([...new Set(shown.filter(fillsScreen))]).toEqual([
    10, 9, 8, 7, 6, 5, 4, 3, 2, 1,
  ])
  expect(shown.filter((seconds) => !fillsScreen(seconds)).at(-1)).toBe(11)
  expect(fillsScreen(secondsLeft(0.34))).toBe(false)
  expect(secondsLeft(0.35)).toBe(10)
})

test("the time is written as in the app", () => {
  expect(timeOf(300)).toBe("5:00")
  expect(timeOf(65)).toBe("1:05")
  expect(timeOf(11)).toBe("0:11")
})

test("the greeting has the year that comes next", () => {
  const evening = new Date(2026, 11, 31, 23, 59)
  expect(nextYear(evening, "th")).toBe(2570)
  expect(nextYear(evening, "en")).toBe(2027)
  expect(nextYear(new Date(2027, 0, 1), "en")).toBe(2028)
})

test("the keys of the stage change the sound, within the limits of the app", () => {
  const { up, down, slower, guide } = stageKeys
  expect(up(ownSound)).toEqual({ key: 1, speed: 100, hasGuide: true })
  expect(down(ownSound)).toEqual({ key: -1, speed: 100, hasGuide: true })
  expect(slower(ownSound)).toEqual({ key: 0, speed: 95, hasGuide: true })
  expect(guide(ownSound).hasGuide).toBe(false)
  expect(guide(guide(ownSound)).hasGuide).toBe(true)
  const often = (press: typeof up) =>
    Array.from({ length: 40 }).reduce<typeof ownSound>(press, ownSound)
  expect(often(up).key).toBe(12)
  expect(often(down).key).toBe(-12)
  expect(often(slower).speed).toBe(50)
})

test("no more than two fireworks start in a second, for 15 seconds", () => {
  expect(1000 / fireworks.every).toBeLessThan(2)
  const length = (fireworks.every * fireworks.count) / 1000
  expect(length).toBeGreaterThan(14)
  expect(length).toBeLessThan(16)
})

test("fireworks take turns with the colours and stay inside of the room", () => {
  const all = Array.from({ length: fireworks.count }, (_, i) => fireworkAt(i))
  expect(all.slice(0, 5).map(({ light }) => light)).toEqual([
    ...lights,
    lights[0],
  ])
  expect(all[1]).toEqual({ x: 60, y: 25, light: "red" })
  expect(all[2]).toEqual({ x: 28, y: 37, light: "blue" })
  for (const { x, y } of all) {
    expect(x).toBeGreaterThanOrEqual(8)
    expect(x).toBeLessThanOrEqual(92)
    expect(y).toBeGreaterThanOrEqual(12)
    expect(y).toBeLessThanOrEqual(46)
  }
  for (const [i, { x }] of all.slice(1).entries()) {
    expect(Math.abs(x - all[i].x)).toBeGreaterThan(20)
  }
})
