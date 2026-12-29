import { readFileSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { expect, test } from "vitest"

const repository = fileURLToPath(new URL("../..", import.meta.url))

function read(path: string) {
  return readFileSync(join(repository, path), "utf8")
}

/** The pictures of a guide that may show something newer than the released version, without words that say so. */
function tooEarly(guide: string, later: RegExp) {
  return guide.split(/^## /m).flatMap((section) =>
    [...section.matchAll(/!\[[^\]]*\]\(([^)]+)\)/g)]
      .filter(({ 1: source }) => !source.startsWith("../images/released/"))
      .filter(({ index }) => !later.test(section.slice(0, index)))
      .map(([, source]) => source)
  )
}

test.each([
  ["th", /ตั้งแต่รุ่น \d/],
  ["en", /From \d+\.\d+ on/],
])("the guide in %s shows the released version first", (language, later) => {
  expect(tooEarly(read(`docs/guide/${language}.md`), later)).toEqual([])
})

test("the first page draws the app itself, and has no pictures of it", () => {
  expect(read("site/src/components/home.tsx")).not.toMatch(/\.png/)
})
