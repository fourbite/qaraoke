// Draws the picture of a shared link, once for each language: the room, with the line on the television half filled.
// Run `pnpm build` and then `pnpm share` after a change of the first screen, and commit what it writes: the build does
// not start a browser.
import { fileURLToPath } from "node:url"
import { chromium } from "@playwright/test"
import { paths } from "../src/links.ts"
import "./serve.ts"

const browser = await chromium.launch({ channel: "chrome" })
const page = await browser.newPage({ viewport: { width: 1200, height: 630 } })
for (const language of ["th", "en"] as const) {
  await page.goto(`http://localhost:4186${paths.home[language]}`, {
    waitUntil: "networkidle",
  })
  // Nobody can press a button in a picture.
  await page.addStyleTag({ content: ".top-bar nav, .view { display: none }" })
  await page.evaluate(async () => {
    await document.fonts.ready
    for (const animation of document.getAnimations()) {
      const { target } = animation.effect as KeyframeEffect
      const { delay = 0, duration } = animation.effect!.getTiming()
      animation.pause()
      animation.currentTime = target?.closest(".large")
        ? delay + Number(duration) / 2
        : 0
      if (target?.closest(".dots")) animation.cancel()
    }
  })
  await page.screenshot({
    path: fileURLToPath(
      new URL(`../public/share-${language}.png`, import.meta.url)
    ),
  })
}
await browser.close()
process.exit()
