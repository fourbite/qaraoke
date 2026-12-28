import { parse } from "node-html-parser"
import { renderToStaticMarkup } from "react-dom/server"
import { describe, expect, test } from "vitest"
import { Download } from "../src/components/download"
import type { Release } from "../src/release"
import type { Language } from "../src/words"

const release: Release = {
  version: "0.1.0",
  mac: { url: "https://github.com/mac.zip", size: 47_600_000 },
  windows: null,
}
const setup = { url: "https://github.com/setup.exe", size: 51_200_000 }

function draw(language: Language, latest: Release | null) {
  const page = parse(
    renderToStaticMarkup(<Download language={language} release={latest} />)
  )
  return (system: string) => {
    const part = page.querySelector(`[data-for=${system}]`)
    return {
      button: part?.querySelector("a, button")?.text,
      href: part?.querySelector("a")?.getAttribute("href"),
      text: part?.text,
      version: part?.querySelector("[data-slot=badge]")?.text,
    }
  }
}

const roadmap = "https://github.com/fourbite/qaraoke/blob/main/docs/roadmap.md"

describe("before the first release", () => {
  test.each([
    ["th", "mac", "รุ่นแรกกำลังจะมา"],
    ["en", "mac", "The first version is on its way"],
    ["th", "windows", "มาในรุ่น 0.2"],
    ["en", "windows", "Comes with 0.2"],
    ["th", "linux", "มาในรุ่น 1.0"],
    ["en", "linux", "Comes with 1.0"],
  ] as const)("%s, %s: the roadmap", (language, system, button) => {
    expect(draw(language, null)(system)).toMatchObject({
      button,
      href: roadmap,
    })
  })

  test("what it needs is there already", () => {
    expect(draw("th", null)("mac").version).toBeUndefined()
    expect(draw("th", null)("mac").text).toContain("ชิป Apple, macOS 12 ขึ้นไป")
    expect(draw("en", null)("mac").text).toContain(
      "Apple silicon, macOS 12 or later"
    )
  })
})

describe("with a release", () => {
  test("a Mac gets the file itself, with its version, size and needs", () => {
    const mac = draw("en", release)("mac")
    expect(mac).toMatchObject({
      button: "Download for Mac",
      href: release.mac.url,
    })
    expect(mac.version).toBe("0.1.0")
    expect(mac.text).toContain("48 MB")
    expect(mac.text).toContain("Apple silicon, macOS 12 or later")
  })

  test("Windows waits until there is a setup", () => {
    expect(draw("en", release)("windows")).toMatchObject({
      button: "Comes with 0.2",
      href: roadmap,
    })
    const both = draw("en", { ...release, windows: setup })("windows")
    expect(both).toMatchObject({
      button: "Download for Windows",
      href: setup.url,
    })
    expect(both.text).toContain("51 MB")
    expect(both.text).toContain("Windows 11")
    expect(both.text).not.toContain("Apple")
  })
})

test("a phone sends the link in either case", () => {
  for (const latest of [null, release]) {
    expect(draw("th", latest)("phone").button).toBe("ส่งลิงก์ไปที่คอมพิวเตอร์")
    expect(draw("en", latest)("phone").button).toBe(
      "Send the link to your computer"
    )
  }
})
