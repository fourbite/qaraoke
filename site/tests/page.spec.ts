// Runs against the finished pages, so `pnpm build` comes first. RELEASE_FILE=tests/release.json builds them with a
// release that has both files, as the workflow does.
import AxeBuilder from "@axe-core/playwright"
import { devices, expect, test } from "@playwright/test"
import type { Page } from "@playwright/test"
import { readRelease } from "../build/release"
import { questionsFor } from "../src/words"
import release from "./release.json" with { type: "json" }

const pages = ["/", "/en/", "/guide/", "/en/guide/", "/nothing-here"]

const agent = (about: string) =>
  `Mozilla/5.0 (${about}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/150.0.0.0 Safari/537.36`
const mac = agent("Macintosh; Intel Mac OS X 10_15_7")
const windows = agent("Windows NT 10.0; Win64; x64")
const linux = agent("X11; Linux x86_64")
const { defaultBrowserType: _, ...phone } = devices["Pixel 7"]

/** What the finished pages were built with. */
const built = readRelease(release)

const first = "#first"
const midnight = "#midnight"

/** Of the first screen or of midnight, the ones for this system. */
function mainButtons(page: Page, part = first) {
  return page
    .locator(part)
    .locator("[data-for]")
    .locator("a, button")
    .filter({ visible: true })
}

function television(page: Page) {
  return page.locator("[data-screen]")
}

/** Puts a step on the television, as somebody who scrolls does. */
async function scrollTo(page: Page, step: string, along = 0.4) {
  await page.locator(`#${step}`).evaluate((part, by) => {
    const { top, height } = part.getBoundingClientRect()
    window.scrollBy({ top: top + (by - 0.4) * height, behavior: "instant" })
  }, along)
}

function moving(page: Page) {
  return page.evaluate(
    () =>
      document
        .getAnimations()
        .filter(({ playState }) => playState === "running").length
  )
}

const stepNames = [
  "start",
  "songs",
  "find",
  "sing",
  "break",
  "count",
  "midnight",
]

for (const path of pages) {
  test(`${path} is right for a browser and for a screen reader`, async ({
    page,
    context,
    baseURL,
  }) => {
    const asked: Array<string> = []
    const wrong: Array<string> = []
    page.on("request", (request) => asked.push(request.url()))
    page.on("pageerror", (error) => wrong.push(String(error)))
    page.on("console", (message) => {
      // The browser writes down the 404 of the missing page itself.
      const missing = message.text().includes("404")
      if (message.type() === "error" && !missing) wrong.push(message.text())
    })
    await page.goto(path, { waitUntil: "networkidle" })

    const elsewhere = asked.filter(
      (url) => !url.startsWith(`${baseURL}/`) && !url.startsWith("data:")
    )
    expect.soft(elsewhere, "nothing from another server").toEqual([])
    expect.soft(await context.cookies(), "no cookies").toEqual([])
    const kept = await page.evaluate(
      () => localStorage.length + document.cookie.length
    )
    expect.soft(kept, "nothing kept").toBe(0)
    expect.soft(wrong, "no errors").toEqual([])
    await expect.soft(page.locator("h1")).toHaveCount(1)
    const { violations } = await new AxeBuilder({ page }).analyze()
    expect.soft(violations.map(({ id }) => id)).toEqual([])
  })
}

test.describe("the languages", () => {
  test.use({ locale: "en-US" })

  test("nobody is sent to one, and each leads to the other", async ({
    page,
  }) => {
    await page.goto("/")
    await expect(page.locator("html")).toHaveAttribute("lang", "th")
    expect(new URL(page.url()).pathname).toBe("/")
    await page.getByRole("link", { name: "English" }).click()
    await expect(page.locator("html")).toHaveAttribute("lang", "en")
    await page.getByRole("link", { name: "Guide" }).first().click()
    await expect(page).toHaveURL("/en/guide/")
    await page.getByRole("link", { name: "ไทย", exact: true }).click()
    await expect(page).toHaveURL("/guide/")
  })
})

for (const [system, userAgent, button, target] of [
  ["a Mac", mac, "Download for Mac", /macos-arm64\.zip$/],
  ["Windows", windows, "Download for Windows", /windows-x64-setup\.exe$/],
  ["Linux", linux, "Comes with 1.0", /roadmap\.md$/],
] as const) {
  test.describe(system, () => {
    test.use({ userAgent })

    test("gets its own button first, and a song second", async ({ page }) => {
      await page.goto("/en/")
      const buttons = mainButtons(page)
      await expect(buttons).toHaveText([button, "Sing a few lines here"])
      await expect(buttons.first()).toHaveAttribute("href", target)
      await expect(buttons.first()).toBeInViewport({ ratio: 1 })
      await expect(mainButtons(page, midnight)).toHaveText([button])
      const key = system === "a Mac" ? "Cmd" : "Ctrl"
      const keys = page.locator("#songs kbd kbd").filter({ visible: true })
      await expect(keys).toHaveText([key, "O"], { useInnerText: true })
    })
  })
}

for (const [name, hasScript] of [
  ["without JavaScript", false],
  ["when the script does not come", true],
] as const) {
  test.describe(name, () => {
    test.use({ userAgent: windows, javaScriptEnabled: hasScript })

    test("the link for the Mac is there, and the steps are a list", async ({
      page,
    }) => {
      await page.route("**/*.js", (route) => route.abort())
      await page.goto("/en/")
      await expect(mainButtons(page)).toHaveText(["Download for Mac"])
      const steps = page.locator("ol > li").filter({ has: page.locator("h2") })
      await expect(steps).toHaveCount(7)
      let above = 0
      for (const step of await steps.all()) {
        const heading = step.getByRole("heading", { level: 2 })
        await expect(heading).toBeVisible()
        await expect(step.locator(".view")).toHaveCSS("opacity", "1")
        const box = await step.boundingBox()
        const text = await heading.boundingBox()
        // One below the other, with nothing over it and no empty screens in between.
        expect(box!.y).toBeGreaterThanOrEqual(above)
        expect(text!.y).toBeGreaterThanOrEqual(box!.y)
        expect(box!.height).toBeLessThan(500)
        above = box!.y + box!.height
      }
    })
  })
}

for (const hasScript of [true, false]) {
  const how = hasScript ? "with" : "without"
  test.describe(`the questions ${how} JavaScript`, () => {
    test.use({ javaScriptEnabled: hasScript })

    test("stand open, and nothing of them is cut off", async ({ page }) => {
      for (const [language, path] of [
        ["th", "/"],
        ["en", "/en/"],
      ] as const) {
        await page.goto(path, { waitUntil: "networkidle" })
        const part = page.locator("section[aria-labelledby=questions]")
        const items = part.getByRole("listitem")
        const expected = questionsFor(language, built)
        await expect(items).toHaveCount(expected.length)
        for (const [index, { title, text }] of expected.entries()) {
          const item = items.nth(index)
          const heading = item.getByRole("heading", { level: 3 })
          await expect.soft(heading).toHaveText(title)
          await expect.soft(item.getByText(text, { exact: true })).toBeVisible()
        }
        for (const width of [320, 390, 1280]) {
          await page.setViewportSize({ width, height: 800 })
          const problems = await part.evaluate((section) => [
            ...(document.documentElement.scrollWidth > innerWidth
              ? ["the page is too wide"]
              : []),
            ...[...section.querySelectorAll("*")]
              .filter(
                (it) =>
                  it.scrollHeight > it.clientHeight + 1 ||
                  it.scrollWidth > it.clientWidth + 1
              )
              // The browser gives no size to what stands in a line.
              .filter((it) => getComputedStyle(it).display !== "inline")
              .map((it) => `${it.textContent} is cut off`),
          ])
          expect.soft(problems, `${path} at ${width}`).toEqual([])
        }
      }
    })
  })
}

test.describe("a phone", () => {
  test.use(phone)

  test("sings first, and then sends the link", async ({ page }) => {
    await page.addInitScript(() => {
      Object.assign(navigator, {
        share: (link: ShareData) => {
          document.title = `shared ${link.url}`
          return Promise.resolve()
        },
      })
    })
    await page.goto("/en/", { waitUntil: "networkidle" })
    const sing = "Sing a few lines here"
    const send = "Send the link to your computer"
    await expect(mainButtons(page)).toHaveText([sing, send])
    for (const button of await mainButtons(page).all()) {
      await expect(button).toBeInViewport({ ratio: 1 })
    }
    await mainButtons(page).last().click()
    await expect(page).toHaveTitle("shared https://qaraoke.fourbite.dev/en/")
    await expect(mainButtons(page, midnight)).toHaveText([send])

    // The song has ended.
    await mainButtons(page).first().click()
    await expect(mainButtons(page)).toHaveText(["Stop", send])
    await page.waitForFunction(
      () => document.querySelector("audio")!.duration > 0
    )
    await page.evaluate(() => {
      const sound = document.querySelector("audio")!
      sound.currentTime = sound.duration - 0.3
    })
    await expect(mainButtons(page)).toHaveText([send, sing])
  })

  test("copies the link where there is no share sheet and no clipboard", async ({
    page,
  }) => {
    await page.addInitScript(() => {
      Object.defineProperty(navigator, "share", { value: undefined })
      Object.defineProperty(navigator, "clipboard", { value: undefined })
      document.addEventListener("copy", () => {
        document.title = String(document.getSelection())
      })
    })
    await page.goto("/en/", { waitUntil: "networkidle" })
    await mainButtons(page).last().click()
    await expect(page.getByText("Link copied").first()).toBeVisible()
    await expect(page).toHaveTitle("https://qaraoke.fourbite.dev/en/")
  })

  test("loads less than 500 KB and is as wide as its screen", async ({
    page,
  }) => {
    let size = 0
    page.on("requestfinished", async (request) => {
      const { responseBodySize, responseHeadersSize } = await request.sizes()
      size += responseBodySize + responseHeadersSize
    })
    await page.goto("/", { waitUntil: "networkidle" })
    for (const step of stepNames) await scrollTo(page, step)
    await page.locator("footer").scrollIntoViewIfNeeded()
    await page.waitForLoadState("networkidle")
    expect(size).toBeGreaterThan(100_000)
    expect(size).toBeLessThan(500_000)
    for (const path of pages) {
      await page.goto(path)
      const wider = await page.evaluate(
        () => document.documentElement.scrollWidth - window.innerWidth
      )
      expect.soft(wider, path).toBeLessThanOrEqual(0)
    }
  })
})

test.describe("the song", () => {
  test("loads after the button and not before, and moves the room", async ({
    page,
  }) => {
    const asked: Array<string> = []
    page.on("request", (request) => asked.push(request.url()))
    const isSound = (url: string) => url.endsWith(".m4a")
    await page.goto("/", { waitUntil: "networkidle" })
    expect(asked.filter(isSound)).toEqual([])
    await expect.poll(() => moving(page), { timeout: 6000 }).toBe(0)

    const arrived = page.waitForResponse((answer) => isSound(answer.url()))
    await page.getByRole("button", { name: "ลองร้องตรงนี้เลย" }).click()
    const { length } = await (await arrived).body()
    expect(length).toBeLessThan(300_000)
    await expect(television(page)).toContainText("สามัคคีชุมนุม")
    await expect(television(page)).toContainText("อันความกลมเกลียว")
    expect(await moving(page)).toBeGreaterThan(5)

    const filled = () =>
      page.evaluate(() => {
        const [box, line] = ["[data-filled]", "[data-line]"].map((name) =>
          document.querySelector(name)!.getBoundingClientRect()
        )
        return (box.right - line.left) / line.width
      })
    expect(await filled()).toBeLessThan(0.05)
    const seek = (to: number) =>
      page.evaluate((second) => {
        document.querySelector("audio")!.currentTime = second
      }, to)
    await seek(4.5)
    await expect.poll(filled).toBeGreaterThan(0.3)
    await seek(8)
    await expect(television(page)).toContainText("กันเป็นใจเดียว")

    await page.getByRole("button", { name: "หยุด" }).click()
    await expect(television(page)).toContainText("คาราโอเกะที่บ้าน")
    expect(
      await page.evaluate(() => document.querySelector("audio")!.paused)
    ).toBe(true)
    await expect.poll(() => moving(page)).toBe(0)
  })

  test("goes on without a sound, and ends when somebody scrolls on", async ({
    page,
  }) => {
    await page.route("**/*.m4a", (route) => route.abort())
    await page.goto("/en/", { waitUntil: "networkidle" })
    await page.getByRole("button", { name: "Sing a few lines here" }).click()
    await expect(television(page)).toContainText("For auld lang syne, my jo,")
    // Nobody waits here: the second line comes by itself.
    await expect(television(page)).toContainText("We'll tak' a cup", {
      timeout: 12_000,
    })
    await scrollTo(page, "start")
    await expect(television(page)).toContainText("No songs yet")
    await scrollTo(page, "first")
    await expect(television(page)).toContainText("Karaoke at home")
  })
})

const lastStates: Array<[string, Array<string | RegExp>, string]> = [
  ["start", ["Enter", "Try singing Auld Lang Syne"], "the-first-start"],
  ["songs", ["Added 320 songs"], "add-your-songs"],
  [
    "find",
    [/^moon/, /3\s*Moon on the Balcony/],
    "find-a-song-and-queue-the-next",
  ],
  ["sing", ["Rice is ready"], "sing"],
  ["break", ["Next song", /1\s*Enter/], "at-a-party"],
  ["count", ["1"], "at-a-party"],
  ["midnight", ["Happy New Year", "2028"], "at-a-party"],
]

for (const size of [
  { width: 1440, height: 900 },
  { width: 390, height: 844 },
]) {
  test(`every step in its last state at ${size.width}`, async ({ page }) => {
    await page.setViewportSize(size)
    await page.emulateMedia({ reducedMotion: "reduce" })
    await page.clock.setFixedTime(new Date(2027, 0, 1, 12))
    const wrong: Array<string> = []
    page.on("pageerror", (error) => wrong.push(String(error)))
    page.on("console", (message) => {
      if (message.type() === "error") wrong.push(message.text())
    })
    await page.goto("/en/", { waitUntil: "networkidle" })
    const headings = page.locator("main").getByRole("heading")
    expect(await headings.first().evaluate((it) => it.tagName)).toBe("H1")
    for (const [name, texts, anchor] of lastStates) {
      await scrollTo(page, name, name === "count" ? 0.99 : 0.4)
      for (const text of texts) {
        await expect.soft(television(page), name).toContainText(text)
      }
      const step = page.locator(`#${name}`)
      await expect.soft(step.getByRole("heading")).toBeInViewport({ ratio: 1 })
      await expect
        .soft(step.getByRole("link", { name: /guide/i }))
        .toHaveAttribute("href", `/en/guide/#${anchor}`)
      expect.soft(await moving(page), name).toBe(0)
      const { violations } = await new AxeBuilder({ page }).analyze()
      expect
        .soft(
          violations.map(({ id }) => id),
          name
        )
        .toEqual([])
    }
    await expect(page.locator("[data-firework]")).toHaveCount(4)
    expect(wrong).toEqual([])
  })
}

test("the television follows the steps, and stands still after each", async ({
  page,
}) => {
  await page.goto("/en/", { waitUntil: "networkidle" })
  await scrollTo(page, "find")
  await expect(television(page)).toContainText(/3\s*Moon on the Balcony/)
  await expect.poll(() => moving(page)).toBe(0)

  await scrollTo(page, "sing")
  for (const [key, answer] of [
    ["Higher", "Key +1"],
    ["Lower", "Key 0"],
    ["Lower", "Key -1"],
    ["Slower", "Speed 95%"],
    ["Guide melody", "Guide melody off"],
  ]) {
    await page
      .locator("#sing")
      .getByRole("button", { name: key, exact: true })
      .click()
    await expect(television(page)).toContainText(answer)
    // The television is a drawing, so a screen reader hears it here.
    await expect(page.locator("#sing").getByRole("status")).toHaveText(answer)
  }

  await scrollTo(page, "count", 0.2)
  await expect(television(page)).toContainText(/^[1-4]:\d\d/)
  for (const [along, number] of [
    [0.36, "10"],
    [0.7, "5"],
    [0.99, "1"],
  ] as const) {
    await scrollTo(page, "count", along)
    await expect(television(page)).toHaveText(number)
  }
})

test("nothing changes its place when the script arrives", async ({ page }) => {
  await page.addInitScript(() => {
    Object.assign(window, { shifted: 0 })
    new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) {
        const { value } = entry as PerformanceEntry & { value: number }
        ;(window as unknown as { shifted: number }).shifted += value
      }
    }).observe({ type: "layout-shift", buffered: true })
  })
  for (const path of ["/", "/en/"]) {
    await page.goto(path, { waitUntil: "networkidle" })
    const shifted = await page.evaluate(
      () => (window as unknown as { shifted: number }).shifted
    )
    expect(shifted, path).toBeLessThan(0.05)
  }
})

test("the light is flat: nothing in the room has a blur or a shadow", async ({
  page,
}) => {
  await page.goto("/en/", { waitUntil: "networkidle" })
  for (const step of ["first", ...stepNames]) {
    await scrollTo(page, step)
    const soft = await page.evaluate(
      () =>
        [...document.querySelectorAll("[data-room], [data-room] *")]
          .map((it) => getComputedStyle(it))
          .filter(
            ({ filter, boxShadow, textShadow }) =>
              filter !== "none" || boxShadow !== "none" || textShadow !== "none"
          ).length
    )
    expect(soft, step).toBe(0)
  }
})

test("only transform and opacity move", async ({ page }) => {
  await page.goto("/en/")
  const moved = async () =>
    page.evaluate(() =>
      document.getAnimations().flatMap((animation) => {
        const { target } = animation.effect as KeyframeEffect
        // The parts of shadcn/ui come with their own.
        if (!target?.closest("[data-room]")) return []
        return (animation.effect as KeyframeEffect)
          .getKeyframes()
          .flatMap((frame) => Object.keys(frame))
      })
    )
  const seen = new Set(await moved())
  await page.waitForLoadState("networkidle")
  await page.getByRole("button", { name: "Sing a few lines here" }).click()
  await expect.poll(() => moving(page)).toBeGreaterThan(5)
  for (const name of await moved()) seen.add(name)
  for (const step of stepNames) {
    await scrollTo(page, step)
    await page.waitForTimeout(100)
    for (const name of await moved()) seen.add(name)
  }
  for (const name of ["offset", "computedOffset", "easing", "composite"]) {
    seen.delete(name)
  }
  expect([...seen].sort()).toEqual(["opacity", "transform"])
})

test("fireworks never start more than twice in a second", async ({ page }) => {
  await page.goto("/en/", { waitUntil: "networkidle" })
  await page.evaluate(() => {
    const starts: Array<number> = []
    Object.assign(window, { starts })
    new MutationObserver((changes) => {
      for (const { addedNodes } of changes) {
        for (const node of addedNodes) {
          if (!(node instanceof Element)) continue
          if (node.matches("[data-firework]")) starts.push(performance.now())
        }
      }
    }).observe(document.body, { childList: true, subtree: true })
  })
  // Somebody who goes back and forth does not get more of them.
  for (let i = 0; i < 4; i++) {
    await scrollTo(page, "midnight")
    await page.waitForTimeout(250)
    await scrollTo(page, "count")
    await page.waitForTimeout(100)
  }
  await scrollTo(page, "midnight")
  await page.waitForTimeout(2000)
  const starts = await page.evaluate(
    () => (window as unknown as { starts: Array<number> }).starts
  )
  expect(starts.length).toBeGreaterThan(3)
  for (let i = 2; i < starts.length; i++) {
    expect(starts[i] - starts[i - 2]).toBeGreaterThan(1000)
  }
})

for (const [width, height] of [
  [320, 568],
  [390, 664],
  [568, 320],
  [844, 340],
  [820, 1180],
  [1024, 768],
  [1280, 640],
  [1440, 900],
  [2560, 1440],
]) {
  test(`everything has its place at ${width} x ${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height })
    await page.emulateMedia({ reducedMotion: "reduce" })
    for (const path of ["/", "/en/"]) {
      await page.goto(path, { waitUntil: "networkidle" })
      for (const step of ["first", ...stepNames]) {
        await scrollTo(page, step)
        await expect(page.locator(`#${step}[data-on=true]`)).toHaveCount(1)
        const problems = await page.evaluate((id) => {
          const wide = document.documentElement.scrollWidth - innerWidth
          const box = (element: Element) => element.getBoundingClientRect()
          const screen = box(document.querySelector("[data-television]")!)
          const words = [
            ...document.querySelectorAll(
              `#${id} :is(h2, p, a, button, [data-slot=kbd])`
            ),
          ].filter((it) => !it.closest(".sr-only") && box(it).width > 0)
          // Nobody who stands is cut in half, and neither is the fan.
          const around = [
            ...document.querySelectorAll("[data-room] .around > *"),
          ].filter((it) => box(it).width > 0)
          const isSide = !["first", "midnight"].includes(id)
          return [
            wide > 0 && `the page is ${wide} pixels too wide`,
            ...around.map(
              (it, index) =>
                (box(it).left < 0 || box(it).right > innerWidth) &&
                `drawing ${index} is cut off`
            ),
            ...words.flatMap((it) => {
              const { left, right, top, bottom } = box(it)
              const name = it.textContent
              return [
                (left < 0 ||
                  right > innerWidth + 0.5 ||
                  top < 0 ||
                  bottom > innerHeight + 0.5) &&
                  `${name} is cut off`,
                isSide &&
                  left < screen.right &&
                  right > screen.left &&
                  top < screen.bottom &&
                  bottom > screen.top &&
                  `${name} is over the television`,
              ]
            }),
            ...[...document.querySelectorAll("[data-screen] [data-fits]")]
              .filter((text) =>
                [...document.querySelectorAll("[data-room] .who")].some(
                  (who) =>
                    !isSide &&
                    box(who).left < box(text).right &&
                    box(who).right > box(text).left &&
                    box(who).top < box(text).bottom - 4 &&
                    box(who).width > 0
                )
              )
              .map((it) => `somebody stands in front of ${it.textContent}`),
            ...[...document.querySelectorAll("[data-screen] [data-fits]")].map(
              (it) => {
                const { left, right } = box(it)
                return (
                  (left < screen.left || right > screen.right) &&
                  `${it.textContent} is too wide for the television`
                )
              }
            ),
          ].filter(Boolean)
        }, step)
        expect.soft(problems, `${path} ${step}`).toEqual([])
      }
    }
  })
}

test("the keyboard alone is enough", async ({ page }) => {
  await page.goto("/en/", { waitUntil: "networkidle" })
  const focused = page.locator(":focus")
  await page.keyboard.press("Tab")
  await expect(focused).toHaveText("Skip to the content")
  await expect(focused).toBeInViewport({ ratio: 1 })
  await page.keyboard.press("Enter")
  await page.keyboard.press("Tab")
  await expect(focused).toHaveText(/Download|Comes with|first version/)
  await page.keyboard.press("Tab")
  await expect(focused).toHaveText("Sing a few lines here")

  // What has the focus is never one of the steps that nobody sees.
  for (let i = 0; i < 12; i++) {
    await page.keyboard.press("Tab")
    const isOnTop = () =>
      focused.evaluate((it) => {
        const { left, top, width, height } = it.getBoundingClientRect()
        const there = document.elementFromPoint(
          left + width / 2,
          top + height / 2
        )
        return it.contains(there)
      })
    await expect.poll(isOnTop).toBe(true)
  }
})

test("a title that does not move with reduced motion, and a song that still fills", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" })
  await page.goto("/en/", { waitUntil: "networkidle" })
  expect(await moving(page)).toBe(0)
  await page.getByRole("button", { name: "Sing a few lines here" }).click()
  await page.evaluate(() => {
    document.querySelector("audio")!.currentTime = 5
  })
  await expect
    .poll(() =>
      page
        .locator("[data-filled]")
        .first()
        .evaluate((it) => new DOMMatrix(getComputedStyle(it).transform).e)
    )
    .toBeGreaterThan(-400)
  expect(await moving(page)).toBe(0)
})
