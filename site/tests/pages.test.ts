import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { afterEach, beforeEach, expect, test } from "vitest"
import { problemsOf } from "../build/pages"

let folder: string
let site: string

function write(files: Record<string, string>) {
  for (const [name, text] of Object.entries(files)) {
    const path = join(folder, name)
    mkdirSync(dirname(path), { recursive: true })
    writeFileSync(path, text)
  }
}

const github = "https://github.com/fourbite/qaraoke/blob/main"
const online = "https://qaraoke.fourbite.dev"

function page(language: string, body: string, head = "") {
  return `<html lang="${language}"><head>
    <meta property="og:title" content="Title">
    <meta property="og:description" content="Sentence">
    <meta property="og:image" content="${online}/share-${language}.png">
    ${head}</head><body>${body}</body></html>`
}

beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), "pages-"))
  site = join(folder, "site")
  write({
    "docs/help.md":
      "# Help\n\n## Where `to` go, now?\n\n## Again\n\n## Again\n",
    "docs/guide/th.md": "# ก\n\n![ก](../images/a.png)\n\n## ข\n",
    "docs/guide/en.md": "# A\n\n![A](../images/a.png)\n\n## B\n",
    "site/share-th.png": "",
    "site/share-en.png": "",
    "site/a.css": "a { color: red }",
    "site/index.html": page("th", '<a href="/en/">English</a>'),
    "site/en/index.html": page("en", '<h1 id="top">A</h1><a href="/">ไทย</a>'),
  })
})

afterEach(() => rmSync(folder, { recursive: true }))

function problems() {
  return problemsOf(site, folder)
}

test("a site that is right has no problems", () => {
  write({
    "site/more/index.html": page(
      "en",
      `<a href="#here" id="here">a</a><a href="/en/#top">b</a><img src="/share-en.png" alt="">
       <a href="${github}/docs/help.md">c</a><a href="${github}/docs/help.md#where-to-go-now">d</a>
       <a href="${github}/docs/help.md#again-1">e</a><a href="https://discord.gg/x">f</a>
       <a href="mailto:a@b.c">g</a>`,
      '<link rel="stylesheet" href="/a.css">'
    ),
  })
  expect(problems()).toEqual([])
})

test.each([
  ["a page that is not there", '<a href="/no/">a</a>', "/no/"],
  ["an anchor that is not there", '<a href="/en/#no">a</a>', "/en/#no"],
  ["an anchor of its own that is not there", '<a href="#no">a</a>', "#no"],
  ["a picture that is not there", '<img src="/no.png" alt="">', "/no.png"],
  [
    "a document that is not there",
    `<a href="${github}/docs/no.md">a</a>`,
    `${github}/docs/no.md`,
  ],
  [
    "a heading that is not there",
    `<a href="${github}/docs/help.md#no">a</a>`,
    `${github}/docs/help.md#no`,
  ],
  [
    "a picture from another server",
    '<img src="https://example.com/a.png" alt="">',
    "https://example.com/a.png",
  ],
  [
    "a script from another server",
    '<script src="//example.com/a.js"></script>',
    "//example.com/a.js",
  ],
])("%s", (_, body, address) => {
  write({ "site/bad/index.html": page("en", body) })
  const found = problems()
  expect(found).toHaveLength(1)
  expect(found[0]).toContain("bad/index.html")
  expect(found[0]).toContain(address)
})

test("a style from another server", () => {
  const link = '<link rel="stylesheet" href="https://example.com/a.css">'
  write({ "site/bad/index.html": page("en", "", link) })
  expect(problems()).toEqual([expect.stringContaining("example.com/a.css")])
})

test("a font that a style loads from another server", () => {
  write({ "site/a.css": '@font-face { src: url("https://example.com/f") }' })
  expect(problems()).toEqual([expect.stringContaining("https://example.com/f")])
})

test("a shared link without a picture in the language of the page", () => {
  const thai = page("th", "")
  write({ "site/bad/index.html": thai.replace("share-th", "share-en") })
  expect(problems()).toEqual([expect.stringContaining("og:image")])
})

test("a shared link without a title", () => {
  write({
    "site/bad/index.html": page("en", "").replace('"Title"', '""'),
  })
  expect(problems()).toEqual([expect.stringContaining("og:title")])
})

test.each([
  ["heading", "# A\n\n![A](../images/a.png)\n"],
  ["picture", "# A\n\n## B\n"],
])("a %s that only one guide has", (_, english) => {
  write({ "docs/guide/en.md": english })
  expect(problems()).toEqual([expect.stringContaining("docs/guide")])
})

test("a folder without pages is a problem too", () => {
  rmSync(site, { recursive: true })
  mkdirSync(site)
  expect(problems()).toEqual([expect.stringContaining("no pages")])
})
