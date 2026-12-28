import { fileURLToPath } from "node:url"
import type { Element, Properties, Root } from "hast"
import { VFile } from "vfile"
import { expect, test } from "vitest"
import { guide, linkFrom, sizeOfPng } from "../build/guide"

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

test("the guide becomes a part of the page", () => {
  const element = (
    tagName: string,
    properties: Properties,
    text = ""
  ): Element => ({
    type: "element",
    tagName,
    properties,
    children: [{ type: "text", value: text }],
  })
  const link = element("a", { href: "../../SUPPORT.md" })
  const paragraph = element("p", {})
  paragraph.children = [
    link,
    element("img", { src: "../images/stage.png", alt: "The stage" }),
    element("img", { src: "../images/key.png", alt: "A key" }),
  ]
  const tree: Root = {
    type: "root",
    children: [element("h2", { id: "sing" }, "Sing"), paragraph],
  }
  const path = fileURLToPath(new URL("../../docs/guide/en.md", import.meta.url))
  guide()(tree, new VFile({ path }))

  expect(link.properties.href).toBe(`${github}/SUPPORT.md`)
  const [first, second, contents] = tree.children
  // The bundler finds the picture by this, and ends the build when it is not there.
  expect(first).toMatchObject({
    data: { estree: { body: [{ source: { value: "../images/stage.png" } }] } },
  })
  expect(second).toMatchObject({
    data: { estree: { body: [{ source: { value: "../images/key.png" } }] } },
  })
  expect(JSON.stringify(contents)).toContain('"sing"')
  expect(JSON.stringify(contents)).toContain('"Sing"')
  expect(paragraph.children[1]).toMatchObject({
    name: "img",
    attributes: [
      { name: "src", value: { value: "picture0" } },
      { name: "alt", value: "The stage" },
      { name: "width", value: "960" },
      { name: "height", value: "600" },
      { name: "loading", value: "lazy" },
    ],
  })
  expect(paragraph.children[2]).toMatchObject({
    attributes: [{ value: { value: "picture1" } }, {}, {}, {}, {}],
  })
})

test("a guide with a picture that is not there does not build", () => {
  const image: Element = {
    type: "element",
    tagName: "img",
    properties: { src: "../images/no.png", alt: "" },
    children: [],
  }
  const path = fileURLToPath(new URL("../../docs/guide/en.md", import.meta.url))
  expect(() =>
    guide()({ type: "root", children: [image] }, new VFile({ path }))
  ).toThrow("no.png")
})
