// Runs against the finished pages, so `pnpm build` comes first. RELEASE_FILE=tests/release.json builds them with a
// release that has both files, as the workflow does.
import AxeBuilder from "@axe-core/playwright"
import { devices, expect, test } from "@playwright/test"
import type { Page } from "@playwright/test"

const pages = ["/", "/en/", "/guide/", "/en/guide/", "/nothing-here"]

const agent = (about: string) =>
  `Mozilla/5.0 (${about}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/150.0.0.0 Safari/537.36`
const mac = agent("Macintosh; Intel Mac OS X 10_15_7")
const windows = agent("Windows NT 10.0; Win64; x64")
const linux = agent("X11; Linux x86_64")
const { defaultBrowserType: _, ...phone } = devices["Pixel 7"]

function mainButtons(page: Page) {
  return page.locator("[data-for] >> css=a, button").filter({ visible: true })
}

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

    test("gets its own button, and only that", async ({ page }) => {
      await page.goto("/en/")
      await expect(mainButtons(page)).toHaveCount(1)
      await expect(mainButtons(page)).toHaveText(button)
      await expect(mainButtons(page)).toHaveAttribute("href", target)
    })
  })
}

test.describe("without JavaScript", () => {
  test.use({ userAgent: windows, javaScriptEnabled: false })

  test("the link for the Mac is there", async ({ page }) => {
    await page.goto("/en/")
    await expect(mainButtons(page)).toHaveCount(1)
    await expect(mainButtons(page)).toHaveText("Download for Mac")
  })
})

test.describe("a phone", () => {
  test.use(phone)

  test("opens the share sheet with the address of the page", async ({
    page,
  }) => {
    await page.addInitScript(() => {
      Object.assign(navigator, {
        share: (link: ShareData) => {
          document.title = `shared ${link.url}`
          return Promise.resolve()
        },
      })
    })
    await page.goto("/en/", { waitUntil: "networkidle" })
    await expect(mainButtons(page)).toHaveCount(1)
    await expect(mainButtons(page)).toBeInViewport({ ratio: 1 })
    await mainButtons(page).click()
    await expect(page).toHaveTitle("shared https://qaraoke.fourbite.dev/en/")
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
    // Pictures load when somebody comes near them.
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

test("the keyboard alone is enough", async ({ page }) => {
  await page.goto("/en/", { waitUntil: "networkidle" })
  const focused = page.locator(":focus")
  await page.keyboard.press("Tab")
  await expect(focused).toHaveText("Skip to the content")
  await expect(focused).toBeInViewport({ ratio: 1 })
  await page.keyboard.press("Enter")
  await page.keyboard.press("Tab")
  await expect(focused).toHaveText(/Download|Comes with|first version/)

  await page.getByRole("tab", { name: "Find a song" }).focus()
  await page.keyboard.press("ArrowRight")
  await expect(page.getByRole("tab", { name: "Sing" })).toBeFocused()
  await expect(page.getByRole("img", { name: /^The stage/ })).toBeVisible()

  await page.getByRole("button", { name: "What does it cost?" }).focus()
  await page.keyboard.press("Enter")
  await expect(page.getByText("Nothing. It is open source")).toBeVisible()
  // The answer knows that the release has a setup.
  await page.getByRole("button", { name: /Windows and Linux/ }).press("Enter")
  await expect(page.getByText("It is there for Windows 11")).toBeVisible()
})

test.describe("reduced motion", () => {
  for (const reducedMotion of ["reduce", "no-preference"] as const) {
    test(`${reducedMotion}: what moves on the page`, async ({ page }) => {
      await page.emulateMedia({ reducedMotion })
      await page.goto("/en/", { waitUntil: "networkidle" })
      await page.getByRole("button", { name: "What does it cost?" }).click()
      const moving = await page.evaluate(() => document.getAnimations().length)
      if (reducedMotion === "reduce") expect(moving).toBe(0)
      else expect(moving).toBeGreaterThan(0)
    })
  }
})
