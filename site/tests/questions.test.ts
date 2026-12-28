import { expect, test } from "vitest"
import type { Release } from "../src/release"
import { questionsFor, words } from "../src/words"

const file = { url: "https://github.com/file", size: 1 }
const first: Release = { version: "0.1.0", mac: file, windows: null }
const second: Release = { version: "0.2.0", mac: file, windows: file }

test.each([
  ["th", "GitHub", "ปิดได้"],
  ["en", "GitHub", "turn that off"],
] as const)(
  "in %s, the network is also for updates from 0.2 on",
  (language, asked, off) => {
    const { title } = words[language].questions.network
    const answer = (release: Release | null) =>
      questionsFor(language, release).find((one) => one.title === title)?.text
    expect(answer(second)).toContain(asked)
    expect(answer(second)).toContain(off)
    expect(answer(first)).toBe(words[language].questions.network.text)
    expect(answer(null)).toBe(answer(first))
  }
)

test("Windows is there from 0.2 on", () => {
  const { systems, systemsWithWindows } = words.en.questions
  const answers = (release: Release) =>
    questionsFor("en", release).map((one) => one.text)
  expect(answers(first)).toContain(systems.text)
  expect(answers(second)).toContain(systemsWithWindows)
})
