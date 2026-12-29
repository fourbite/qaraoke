import { expect, test } from "vitest"
import { dotsAt, filledAt, lineAt, startOf, textOf } from "../src/song/lyric"
import type { Line } from "../src/song/lyric"
import { songs } from "../src/song/song"

const line: Line = [
  [2, "Auld "],
  [3, "lang "],
  [5, "syne"],
]
const edges = [0, 40, 70, 100]

test.each([
  [0, 0],
  [2, 0],
  [2.5, 20],
  [3, 40],
  // What is held fills slowly.
  [4, 55],
  [5, 70],
  [5.55, 100],
  [60, 100],
])("at %d seconds, %d of the line is sung", (time, filled) => {
  expect(filledAt(line, edges, time)).toBeCloseTo(filled)
})

test("the next line moves up a second before, or in the middle of a short gap", () => {
  const lines: Array<Line> = [line, [[5.75, "a"]], [[10, "b"]]]
  expect(lineAt(lines, 0)).toBe(0)
  expect(lineAt(lines, 5.64)).toBe(0)
  expect(lineAt(lines, 5.66)).toBe(1)
  expect(lineAt(lines, 8.99)).toBe(1)
  expect(lineAt(lines, 9)).toBe(2)
  expect(lineAt(lines, 60)).toBe(2)
})

test("three dots count in, and one goes out with each beat", () => {
  const dots = [0, 0.4, 0.5, 0.9, 1, 1.4, 1.5, 2, 9].map((time) =>
    dotsAt(2, 0.5, time)
  )
  expect(dots).toEqual([3, 3, 2, 2, 1, 1, 0, 0, 0])
  expect(dotsAt(9, 0.5, 0)).toBe(3)
})

test.each(["th", "en"] as const)("the song in %s", (language) => {
  const { lines, beat } = songs[language]
  expect(lines).toHaveLength(4)
  const starts = lines.flat().map(([start]) => start)
  expect(starts).toEqual([...starts].sort((a, b) => a - b))
  // All three dots are there at the first moment.
  expect(dotsAt(startOf(lines[0]), beat, 0)).toBe(3)
  for (const one of lines) {
    // A mark alone would change its colour apart from its letter.
    for (const [, text] of one) expect(text).not.toMatch(/^\p{M}/u)
    expect(textOf(one).trim()).not.toBe("")
  }
})
