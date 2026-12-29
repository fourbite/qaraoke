import { expect, test } from "vitest"
import type { Place, Queue } from "@/server"
import { placeOf, turn } from "@/turn"
import { languageOf, words } from "@/words"

/** `x` is a song of this phone and `-` one of somebody else. The first sign is the stage, where ` ` is nobody. */
function queueOf(signs: string): Queue {
  const places = Array.from(signs, (sign, id): Place | null =>
    sign === " "
      ? null
      : { id, title: "", artist: null, singer: null, mine: sign === "x" }
  )
  return { on: places[0], waiting: places.slice(1) as Array<Place> }
}

test("a guest hears when their song is", () => {
  for (const [signs, th, en] of [
    [" ", undefined, undefined],
    ["---", undefined, undefined],
    ["x--x", "ถึงคิวคุณแล้ว", "It is your turn"],
    [" x", "เพลงต่อไปเป็นของคุณ", "You are next"],
    ["-x", "ใกล้ถึงคิวคุณแล้ว", "Almost your turn"],
    [" -x", "ใกล้ถึงคิวคุณแล้ว", "Almost your turn"],
    ["--x", "เพลงของคุณอยู่คิวที่ 2", "Your song is no. 2 in the queue"],
    [" --xx", "เพลงของคุณอยู่คิวที่ 3", "Your song is no. 3 in the queue"],
  ] as const) {
    expect(turn(queueOf(signs), words.th), signs).toBe(th)
    expect(turn(queueOf(signs), words.en), signs).toBe(en)
  }
})

test("a song has its place, also on the stage", () => {
  const queue = queueOf("---")
  expect([0, 1, 2, 3].map((id) => placeOf(queue, id))).toEqual([
    0,
    1,
    2,
    undefined,
  ])
})

test("the page speaks Thai on a Thai phone and English on every other", () => {
  for (const phone of ["th", "th-TH", "TH"])
    expect(languageOf(phone)).toBe("th")
  for (const phone of ["en-US", "de", "thx", ""]) {
    expect(languageOf(phone)).toBe("en")
  }
})
