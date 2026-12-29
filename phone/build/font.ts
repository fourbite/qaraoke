// The font of the app, smaller for the web. It is made here, so that there is no second copy in Git.
import { mkdir, readFile, writeFile } from "node:fs/promises"
import wawoff2 from "wawoff2"

const font = new URL(
  "../../crates/qaraoke/assets/fonts/NotoSansThai-Regular.ttf",
  import.meta.url
)
const made = new URL("../src/made/", import.meta.url)

await mkdir(made, { recursive: true })
await writeFile(
  new URL("NotoSansThai-Regular.woff2", made),
  await wawoff2.compress(await readFile(font))
)
