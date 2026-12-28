import { expect, test } from "vitest"
import { systemOf } from "../src/system"

const webkit = "AppleWebKit/605.1.15 (KHTML, like Gecko)"

test.each([
  ["mac", "Macintosh; Intel Mac OS X 10_15_7", 0],
  ["mac", "Macintosh; Intel Mac OS X 10_15_7", 1],
  // An iPad says that it is a Mac, but no Mac has a touch screen.
  ["phone", "Macintosh; Intel Mac OS X 10_15_7", 5],
  ["phone", "iPhone; CPU iPhone OS 26_1 like Mac OS X", 5],
  ["phone", "iPad; CPU OS 17_0 like Mac OS X", 5],
  ["phone", "Linux; Android 10; K", 5],
  ["windows", "Windows NT 10.0; Win64; x64", 0],
  // A laptop with a touch screen is not a phone.
  ["windows", "Windows NT 10.0; Win64; x64", 10],
  ["linux", "X11; Linux x86_64", 0],
  ["linux", "X11; CrOS x86_64 14541.0.0", 10],
  ["mac", "something new", 0],
] as const)("%s: %s with %i fingers", (system, about, fingers) => {
  expect(systemOf(`Mozilla/5.0 (${about}) ${webkit}`, fingers)).toBe(system)
})

test("the function works without anything around it", () => {
  // It is written into the head of the page as text.
  const alone = new Function(`return ${systemOf.toString()}`)()
  expect(alone("Mozilla/5.0 (Windows NT 10.0)", 0)).toBe("windows")
})
