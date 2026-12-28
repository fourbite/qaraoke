// The font of the app, smaller for the web. It is made here, so that there is no second copy in Git.
import { copyFile, mkdir, readFile, writeFile } from "node:fs/promises"
import wawoff2 from "wawoff2"

const fonts = new URL("../../crates/qaraoke/assets/fonts/", import.meta.url)
const font = new URL("NotoSansThai-Regular.ttf", fonts)
const made = new URL("../src/made/", import.meta.url)

await mkdir(made, { recursive: true })
await writeFile(
  new URL("NotoSansThai-Regular.woff2", made),
  await wawoff2.compress(await readFile(font))
)
// Its license has to go with it.
await copyFile(
  new URL("NotoSansThai-OFL.txt", fonts),
  new URL("../public/licenses/NotoSansThai-OFL.txt", import.meta.url)
)
