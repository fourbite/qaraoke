// Adds a song and sends a message in the browsers of 2020 against the real server. It runs with an old Playwright, which brings them:
// node tests/old.cjs <address of the party> <folder for the pictures>
const assert = require("assert")
const { chromium, webkit } = require("playwright")

const [address, folder] = process.argv.slice(2)

async function check(type, number) {
  const browser = await type.launch()
  const context = await browser.newContext({
    viewport: { width: 320, height: 568 },
    locale: "th-TH",
    isMobile: true,
    hasTouch: true,
  })
  const page = await context.newPage()
  const wrong = []
  page.on("pageerror", (error) => wrong.push(String(error)))
  await page.goto(address)
  await page.waitForSelector('text="เพลงที่ 1"')
  await page.fill("input", `ที่ ${number}`)
  await page.waitForFunction(
    () => document.querySelectorAll("[role=listitem]").length < 50
  )
  await page.tap(`text="เพลงที่ ${number}"`)
  await page.waitForSelector("[role=dialog] input")
  await page.fill("[role=dialog] input", type.name())
  // The drawer comes in from below.
  await page.waitForTimeout(1000)
  await page.screenshot({ path: `${folder}/${type.name()}-name.png` })
  await page.tap("[role=dialog] button")
  await page.waitForSelector("[role=status] [data-slot=alert]")
  await page.waitForTimeout(1000)
  await page.screenshot({ path: `${folder}/${type.name()}-songs.png` })
  await page.tap("[role=tab]:nth-child(2)")
  await page.waitForSelector(`main >> text=${type.name()}`)
  await page.waitForTimeout(500)
  await page.screenshot({ path: `${folder}/${type.name()}-queue.png` })

  // The plugins of the party are below it. Both browsers have one address, so the second one has to wait.
  await page.waitForSelector("section button")
  await page.fill("section input", type.name())
  // The line at the bottom is over it until somebody scrolls.
  const send = async () => {
    await page.evaluate(() => scrollTo(0, document.body.scrollHeight))
    await page.tap("section form button")
  }
  await send()
  for (let tries = 0; tries < 10; tries++) {
    await page.waitForTimeout(1000)
    if (await page.$("section [data-slot=alert]")) break
    if (!(await page.$("[role=alert]"))) await send()
  }
  assert(await page.$("section [data-slot=alert]"), "the message was sent")
  assert.strictEqual(await page.$eval("section input", (it) => it.value), "")
  await page.screenshot({ path: `${folder}/${type.name()}-sent.png` })

  // The styles are there, and nothing is wider than the phone.
  const look = await page.evaluate(() => {
    const style = (selector) =>
      getComputedStyle(document.querySelector(selector))
    return {
      wider: document.documentElement.scrollWidth - innerWidth,
      page: style("html").backgroundColor,
      open: style("[role=tab][data-state=active]").backgroundColor,
      search: style("input").borderTopLeftRadius,
      isDark: style("input").webkitAppearance === "none",
      space: parseFloat(style("[data-slot=item]").paddingLeft) > 0,
      header: style("header").position,
    }
  })
  assert.deepStrictEqual(wrong, [])
  assert.deepStrictEqual(look, {
    wider: 0,
    page: "rgb(11, 11, 18)",
    open: "rgb(11, 11, 18)",
    search: look.search,
    isDark: true,
    space: true,
    header: "sticky",
  })
  assert(parseFloat(look.search) > 10, look.search)
  console.log(`${type.name()} ${browser.version()}: good`)
  await browser.close()
}

;(async () => {
  await check(chromium, 12)
  await check(webkit, 34)
})().catch((error) => {
  console.error(error)
  process.exit(1)
})
