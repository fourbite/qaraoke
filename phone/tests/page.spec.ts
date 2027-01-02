import AxeBuilder from "@axe-core/playwright"
import { expect } from "@playwright/test"
import type { Page } from "@playwright/test"
import { test } from "./server"

const search = (page: Page) => page.getByRole("searchbox")
/** Its name goes on with the artist and what a tap does. */
const song = (page: Page, number: number) =>
  page.getByRole("button", { name: new RegExp(`^เพลงที่ ${number}(?!\\d)`) })
const status = (page: Page) => page.getByRole("status").last()

/** For a page with a clock of the test. In steps, so that an answer can come in between. */
async function tenSeconds(page: Page) {
  for (let second = 0; second < 10; second++) await page.clock.runFor(1000)
}

/** As long as a name can be, without a place to break it. */
const longName = "ชื่อที่ยาวมากและไม่มีช่องว่างเลยสักที่เดียว".slice(0, 40)

async function open(page: Page, address: string, name?: string) {
  if (name) {
    await page.addInitScript((it) => {
      localStorage.setItem("qaraoke-name", it)
    }, name)
  }
  await page.goto(address)
  await expect(song(page, 1)).toBeVisible()
}

test("a guest who has never seen it finds and adds a song", async ({
  page,
  party,
  context,
}) => {
  const asked: Array<string> = []
  const wrong: Array<string> = []
  page.on("request", (request) => asked.push(request.url()))
  page.on("pageerror", (error) => wrong.push(String(error)))
  page.on("console", (message) => {
    if (message.type() !== "log") wrong.push(message.text())
  })
  await open(page, party.address)
  await expect(page.locator("html")).toHaveAttribute("lang", "en")

  await test.step("the search is the first thing", async () => {
    const first = page.locator("input, button, a").first()
    await expect(first).toHaveRole("searchbox")
    await search(page).pressSequentially("ที่ 12")
    await expect(song(page, 1)).toHaveCount(0)
    await expect(song(page, 12)).toBeVisible()
  })

  await test.step("the name is asked once", async () => {
    await song(page, 12).tap()
    await expect(page.getByRole("textbox", { name: "Name" })).toBeFocused()
    const { violations } = await new AxeBuilder({ page }).analyze()
    expect.soft(violations.map(({ id }) => id)).toEqual([])
    await page.getByRole("textbox", { name: "Name" }).fill(" พี่เอ ")
    await page.keyboard.press("Enter")
    await expect(song(page, 12)).toHaveAccessibleName(/On stage$/)
    await expect(status(page)).toHaveText("It is your turn")
    await song(page, 120).tap()
    await expect(song(page, 120)).toHaveAccessibleName(/No\. 1$/)
    await expect(page.getByRole("dialog")).toHaveCount(0)
  })

  await test.step("the page opened again knows the name", async () => {
    await page.reload()
    await song(page, 5).tap()
    await expect(song(page, 5)).toHaveAccessibleName(/No\. 2$/)
    await page.getByRole("tab", { name: "Queue 2" }).tap()
    await expect(page.getByText("You sing as พี่เอ")).toBeVisible()
    await expect(page.getByRole("listitem")).toHaveCount(3)
  })

  // Only one page, and what it asks.
  const { origin } = new URL(party.address)
  expect(asked.filter((url) => !/^(data|blob):/.test(url))).toEqual(
    expect.arrayContaining([party.address])
  )
  for (const url of asked) expect(url).toMatch(new RegExp(`^(${origin}|data:)`))
  expect(await context.cookies()).toEqual([])
  expect(wrong).toEqual([])
})

test("two phones: the place, almost, next, and taking back", async ({
  page: first,
  party,
  browser,
}) => {
  const other = await browser.newContext({ locale: "th-TH" })
  const second = await other.newPage()
  await open(first, party.address, "Aek")
  await open(second, party.address, "บี")
  for (const [number, name] of [
    [1, /On stage$/],
    [2, /No\. 1$/],
  ] as const) {
    await song(first, number).tap()
    await expect(song(first, number)).toHaveAccessibleName(name)
  }
  await song(second, 3).click()
  await expect(status(second)).toHaveText("เพลงของคุณอยู่คิวที่ 2")
  // A second tap does not add it again.
  await song(second, 3).click({ force: true })
  await expect(song(second, 3)).toHaveAccessibleName(/คิวที่ 2$/)
  party.endSong()
  await expect(status(second)).toHaveText("ใกล้ถึงคิวคุณแล้ว")

  await second.getByRole("tab", { name: "คิว 1" }).click()
  await expect(second.getByRole("listitem")).toHaveCount(2)
  const remove = second.getByRole("button", { name: /^เอาออก เพลง/ })
  await expect(remove).toHaveCount(1)
  await remove.click()
  await expect(second.getByRole("listitem")).toHaveCount(1)
  await expect(second.getByRole("tabpanel")).toBeFocused()
  await expect(status(second)).toHaveText("")

  await second.getByRole("button", { name: "เปลี่ยน" }).click()
  await second.getByRole("textbox", { name: "ชื่อ" }).fill("ซี")
  await second.getByRole("button", { name: "ใช้ชื่อนี้" }).click()
  await expect(second.getByText("ร้องในชื่อ ซี")).toBeVisible()
  await other.close()
})

test("a phone has three songs, and hears why not more", async ({
  page,
  party,
}) => {
  await open(page, party.address, "Aek")
  for (const [number, name] of [
    [1, /On stage$/],
    [2, /No\. 1$/],
    [3, /No\. 2$/],
    [4, /No\. 3$/],
  ] as const) {
    await song(page, number).tap()
    // The fourth is too much at once for the server, so the page waits a while and asks again.
    await expect(song(page, number)).toHaveAccessibleName(name, {
      timeout: 20_000,
    })
  }
  await song(page, 5).tap()
  const alert = page.getByRole("alert")
  await expect(alert).toHaveText(/Enough songs/, { timeout: 20_000 })
  await page.waitForResponse(
    (answer) => answer.request().method() === "GET" && answer.ok()
  )
  await expect(alert).toHaveText(/Enough songs/)
  // It is over as soon as one of them is on the stage.
  party.endSong()
  await expect(status(page)).toHaveText("It is your turn")
  await expect(song(page, 2)).toHaveAccessibleName(/On stage$/)
  await expect(alert).toHaveCount(0)
})

test("two songs tapped one right after the other are both added", async ({
  page,
  party,
}) => {
  await open(page, party.address, "Aek")
  // Both before the first answer.
  await page.evaluate(() => {
    const rows = document.querySelectorAll<HTMLElement>(
      "[role=listitem] button"
    )
    rows[0].click()
    rows[1].click()
  })
  await expect(song(page, 1)).toHaveAccessibleName(/On stage$/)
  await expect(song(page, 2)).toHaveAccessibleName(/No\. 1$/)
})

test("the drawer for the name can be left, and gives the focus back", async ({
  page,
  party,
}) => {
  const added: Array<string> = []
  page.on("request", (request) => {
    if (request.method() === "POST") added.push(request.url())
  })
  await open(page, party.address)
  const dialog = page.getByRole("dialog")
  const name = page.getByRole("textbox", { name: "Name" })
  const cancel = page.getByRole("button", { name: "Cancel" })

  await test.step("without a song and without a name", async () => {
    await song(page, 4).tap()
    await name.fill("Aek")
    await cancel.tap()
    await expect(dialog).toHaveCount(0)
    await expect(song(page, 4)).toBeFocused()
    await expect(song(page, 4)).toHaveAccessibleName(/Add to the queue$/)
    expect(added).toEqual([])
    await song(page, 4).tap()
    await expect(name).toHaveValue("")
  })

  await test.step("on the song that was added", async () => {
    await name.fill("Aek")
    await page.keyboard.press("Enter")
    await expect(dialog).toHaveCount(0)
    await expect(song(page, 4)).toHaveAccessibleName(/On stage$/)
    await expect(song(page, 4)).toBeFocused()
  })

  await test.step("on the button that changes the name", async () => {
    await page.getByRole("tab", { name: "Queue" }).tap()
    const change = page.getByRole("button", { name: "Change" })
    await change.tap()
    await name.fill("Bee")
    await cancel.tap()
    await expect(dialog).toHaveCount(0)
    await expect(change).toBeFocused()
    await expect(page.getByText("You sing as Aek")).toBeVisible()
  })
})

test("a first song waits for the computer, and nothing shows below the line", async ({
  page,
  party,
}) => {
  await page.clock.install()
  await open(page, party.address)
  await song(page, 6).tap()
  party.sleep()
  await tenSeconds(page)
  const alert = page.getByRole("alert")
  // The rest of the page is hidden from a screen reader while the drawer is open.
  await expect(page.getByText(/Cannot reach/)).toBeVisible()
  await page.getByRole("textbox", { name: "Name" }).fill("Aek")
  await page.keyboard.press("Enter")
  await expect(alert).toHaveText(/Cannot reach/)
  await expect(song(page, 6)).toHaveAccessibleName(/Adding$/)
  party.wake()
  await expect(async () => {
    await page.clock.runFor(1000)
    await expect(song(page, 6)).toHaveAccessibleName(/On stage$/, {
      timeout: 100,
    })
  }).toPass()
  await expect(alert).toHaveCount(0)
  await page.getByRole("tab", { name: "Queue" }).tap()
  await expect(page.getByRole("listitem")).toHaveCount(1)
  await page.getByRole("tab", { name: "Songs" }).tap()

  const line = await page.locator("footer").evaluate((footer) => ({
    toTheEdge: footer.getBoundingClientRect().bottom - window.innerHeight,
    colour: getComputedStyle(footer).backgroundColor,
    page: getComputedStyle(document.documentElement).backgroundColor,
  }))
  expect(line.toTheEdge).toBeCloseTo(0)
  expect(line.colour).toBe(line.page)
})

test("the computer sleeps, wakes up and goes away", async ({ page, party }) => {
  await page.clock.install()
  await open(page, party.address, "Aek")
  party.sleep()
  await search(page).fill("ที่ 200")
  await tenSeconds(page)
  await expect(page.getByRole("alert")).toHaveText(/Cannot reach/)
  party.wake()
  await expect(async () => {
    await page.clock.runFor(1000)
    await expect(page.getByRole("listitem")).toHaveCount(1, { timeout: 100 })
  }).toPass()
  await expect(song(page, 200)).toBeVisible()
  await expect(page.getByRole("alert")).toHaveCount(0)
  party.close()
  await tenSeconds(page)
  await expect(page.getByRole("alert")).toHaveText(/Cannot reach/)
})

test("a guest presses a button and writes, as long as the plugin is on", async ({
  page,
  party,
}) => {
  await open(page, party.address)
  await page.getByRole("tab", { name: "Queue" }).tap()
  const teams = page.getByRole("region", { name: "Two teams" })
  const wall = page.getByRole("region", { name: "Message wall" })
  await expect(page.getByText("Nobody is waiting")).toBeVisible()
  await expect(page.getByRole("region")).toHaveCount(0)
  party.togglePlugin()
  const field = wall.getByRole("textbox", { name: "Write a message" })

  await test.step("they are under the queue, and a name is only a text", async () => {
    await expect(teams.getByRole("button")).toHaveCount(6)
    await expect(
      teams.getByRole("button", { name: "<b>12 ตัว</b>" })
    ).toBeVisible()
    const queue = await page.getByText("Nobody is waiting").boundingBox()
    const first = await teams.boundingBox()
    expect(first!.y).toBeGreaterThan(queue!.y + queue!.height)
  })

  await test.step("the name is asked once, and goes along", async () => {
    await teams.getByRole("button", { name: "ทีมส้ม" }).tap()
    await expect(page.getByText("It goes along with")).toBeVisible()
    await page.getByRole("textbox", { name: "Name" }).fill("Aek")
    await page.getByRole("button", { name: "Send" }).tap()
    await expect(teams.getByRole("status")).toHaveText("Sent")
    await expect(page.getByRole("dialog")).toHaveCount(0)
  })

  await test.step("while one is on its way, it shows which, and no other can go", async () => {
    const sent: Array<unknown> = []
    let arrive = () => {}
    await page.route("**/api/messages", async (route) => {
      sent.push(route.request().postDataJSON())
      await new Promise<void>((done) => (arrive = done))
      await route.fulfill({ json: {} })
    })
    const sending = page.getByRole("img", { name: "Sending" })
    const [first, second] = ["ทีมส้ม", "ทีมฟ้า"].map((name) =>
      teams.getByRole("button", { name })
    )
    await first.tap()
    await expect(first.getByRole("img", { name: "Sending" })).toBeVisible()
    await expect(sending).toHaveCount(1)
    await expect(teams.getByRole("status")).toHaveText("")
    await expect(second).toHaveAttribute("aria-disabled", "true")
    // A tap by a person, who does not know that it cannot be used.
    await second.dispatchEvent("click")
    await field.fill("hello")
    await field.press("Enter")
    arrive()
    await expect(teams.getByRole("status")).toHaveText("Sent")
    await expect(sending).toHaveCount(0)
    await expect(second).toHaveAttribute("aria-disabled", "false")
    expect(sent).toEqual([expect.objectContaining({ button: "ทีมส้ม" })])

    const send = wall.getByRole("button", { name: "Send" })
    await send.tap()
    await expect(send.getByRole("img", { name: "Sending" })).toBeVisible()
    arrive()
    await expect(wall.getByRole("status")).toHaveText("Sent")
    // Its button cannot be used without a text, so the focus is not left there.
    await expect(field).toHaveValue("")
    await expect(field).toBeFocused()
    expect(sent).toHaveLength(2)
    await page.unroute("**/api/messages")
  })

  await test.step("the field with the focus is above the line at the bottom", async () => {
    await page.evaluate(() => scrollTo(0, 0))
    await teams.getByRole("button").last().focus()
    await page.keyboard.press("Tab")
    await expect(field).toBeFocused()
    const line = await page.locator("footer").boundingBox()
    const box = await field.boundingBox()
    expect(box!.y + box!.height).toBeLessThanOrEqual(line!.y)
  })

  await test.step("too soon, it says when, and the text stays", async () => {
    await field.fill("สุขสันต์วันเกิด")
    await wall.getByRole("button", { name: "Send" }).tap()
    await expect(page.getByRole("alert")).toHaveText(
      /^You can send again in [1-5] seconds?$/
    )
    await expect(field).toHaveValue("สุขสันต์วันเกิด")
    await expect(page.getByRole("alert")).toHaveCount(0, { timeout: 7000 })
    await field.press("Enter")
    await expect(wall.getByRole("status")).toHaveText("Sent")
    await expect(field).toHaveValue("")
  })

  await test.step("off at the computer, they are gone within 5 seconds", async () => {
    await field.fill("half a")
    party.togglePlugin()
    await expect(page.getByRole("region")).toHaveCount(0, { timeout: 5000 })
    // What somebody was writing is there again with it.
    party.togglePlugin()
    await expect(field).toHaveValue("half a")
  })
})

for (const [locale, text] of [
  ["th-TH", 100],
  ["en-US", 200],
] as const) {
  test(`${locale} with text of ${text}% fits and is right for a screen reader`, async ({
    browser,
    party,
  }) => {
    const context = await browser.newContext({ locale })
    const page = await context.newPage()
    party.togglePlugin()
    await open(page, party.address, longName)
    for (const number of [1, 2]) {
      await song(page, number).click()
      await expect(song(page, number)).toHaveAccessibleName(
        /(On stage|กำลังร้อง|No\. 1|คิวที่ 1)$/
      )
    }
    // As a phone does it with a larger text in its settings.
    await page.addStyleTag({ content: `html { font-size: ${text}% }` })
    await search(page).focus()
    for (const tab of [0, 1]) {
      await page.getByRole("tab").nth(tab).click()
      await expect(page.getByRole("region")).toHaveCount(tab * 2)
      const { violations } = await new AxeBuilder({ page }).analyze()
      expect.soft(violations.map(({ id }) => id)).toEqual([])
      const wider = await page.evaluate(
        () => document.documentElement.scrollWidth - window.innerWidth
      )
      expect.soft(wider).toBeLessThanOrEqual(0)
      await page.screenshot({
        path: `test-results/${locale}-${text}-${tab}.png`,
        fullPage: true,
      })
    }
    await page.getByRole("button", { name: /Change|เปลี่ยน/ }).click()
    await expect(page.getByRole("dialog")).toBeInViewport({ ratio: 0.99 })
    const save = page.getByRole("button", { name: /Use this|ใช้ชื่อนี้/ })
    await save.scrollIntoViewIfNeeded()
    await expect(save).toBeInViewport({ ratio: 0.99 })
    await page.screenshot({ path: `test-results/${locale}-${text}-name.png` })
    await context.close()
  })
}
