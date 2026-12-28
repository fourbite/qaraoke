import { expect, test } from "vitest"
import { linkFrom, sizeOfPng } from "../build/guide"

const thai = "docs/guide/th.md"
const github = "https://github.com/fourbite/qaraoke/blob/main"

test.each([
  ["en.md", "/en/guide/"],
  ["en.md#sing", "/en/guide/#sing"],
  ["../guide/th.md", "/guide/"],
  ["../known-problems.md", `${github}/docs/known-problems.md`],
  ["../known-problems.md#a", `${github}/docs/known-problems.md#a`],
  ["../../SUPPORT.md", `${github}/SUPPORT.md`],
  ["#sing", "#sing"],
  ["https://discord.gg/x", "https://discord.gg/x"],
  ["mailto:qaraoke@fourbite.dev", "mailto:qaraoke@fourbite.dev"],
])("%s leads to %s", (href, target) => {
  expect(linkFrom(thai, href)).toBe(target)
})

test("the size of a picture comes from its file", () => {
  const png = new Uint8Array(24)
  const view = new DataView(png.buffer)
  view.setUint32(0, 0x89504e47)
  view.setUint32(16, 960)
  view.setUint32(20, 600)
  expect(sizeOfPng(png)).toEqual({ width: 960, height: 600 })
  view.setUint32(0, 0xffd8ffe0)
  expect(() => sizeOfPng(png)).toThrow("Not a PNG")
})
