// Draws the picture of a shared link, once for each language. Run `pnpm share` after a change of the words or the
// icon, and commit what it writes: the build does not start a browser.
import { readFile } from "node:fs/promises"
import { fileURLToPath } from "node:url"
import { chromium } from "@playwright/test"
import { words } from "../src/words.ts"

const root = new URL("../..", import.meta.url)
const icon = await readFile(new URL("packaging/macos/icon.svg", root), "utf8")
const font = await readFile(
  new URL("crates/qaraoke/assets/fonts/NotoSansThai-Regular.ttf", root),
  "base64"
)

const browser = await chromium.launch({ channel: "chrome" })
const page = await browser.newPage({ viewport: { width: 1200, height: 630 } })
for (const language of ["th", "en"] as const) {
  const { heading, subheading } = words[language].home
  await page.setContent(`<style>
    @font-face { font-family: Noto; src: url(data:font/ttf;base64,${font}) }
    body { margin: 0; height: 630px; display: grid; place-content: center; justify-items: center;
      font: 44px/1.5 Noto; background: #0b0b12; color: #a3a0b8 }
    svg { width: 150px; margin-bottom: 8px }
    b { font-weight: 400; color: #f5f3ff }
    h1 { margin: 0; font-weight: 400; font-size: 116px; line-height: 1.5; color: #ffb224 }
  </style>${icon}<b>Qaraoke</b><h1>${heading}</h1>${subheading}`)
  await page.evaluate(() => document.fonts.ready)
  await page.screenshot({
    path: fileURLToPath(
      new URL(`../public/share-${language}.png`, import.meta.url)
    ),
  })
}
await browser.close()
