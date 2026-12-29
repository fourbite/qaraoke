// Makes one packed file of the finished page, which the app has inside. With --check it only says whether the one in Git
// is the same.
import { createHash } from "node:crypto"
import { readFile, readdir, writeFile } from "node:fs/promises"
import { gunzipSync, gzipSync } from "node:zlib"
import { styles } from "./styles.ts"

/** In bytes, packed. */
const most = 200_000

const dist = new URL("../dist/", import.meta.url)
const page = new URL(
  "../../crates/qaraoke-remote/src/page.html.gz",
  import.meta.url
)
const licenses = new URL(
  "../../packaging/licenses/phone-page.md",
  import.meta.url
)

const made = await pack()
const packed = gzipSync(made, { level: 9 })
const texts = await licenseTexts()
if (packed.length > most) fail(`the page has ${packed.length} bytes`)

if (process.argv.includes("--check")) {
  // Two versions of zlib can pack the same page in two ways.
  const kept = gunzipSync(await readFile(page)).toString()
  const keptTexts = await readFile(licenses, "utf8")
  if (kept !== made || keptTexts !== texts) {
    fail("the page in Git is another one. Run `pnpm build` and commit it")
  }
} else {
  await writeFile(page, packed)
  await writeFile(licenses, texts)
}
console.log(`${packed.length} bytes, packed`)

/** One file is there or not, and never half of it. */
async function pack() {
  const html = await readFile(new URL("index.html", dist), "utf8")
  const css = styles(await asset(".css"))
  // The end of a script is found before anybody reads the script.
  const js = (await asset(".js"))
    .replaceAll("</script", "<\\/script")
    .replaceAll("<!--", "\\x3c!--")
    .trim()
  const hash = createHash("sha256").update(js).digest("base64")
  const rules = [
    "default-src 'none'",
    `script-src 'sha256-${hash}'`,
    // The drawer adds styles of its own.
    "style-src 'unsafe-inline'",
    "font-src data:",
    "img-src data:",
    "connect-src 'self'",
    "base-uri 'none'",
    "form-action 'none'",
  ].join("; ")
  const whole = html
    .replace(/\s*<(script|link)[^>]*(assets\/)[^>]*>(<\/script>)?/g, "")
    .replace(
      '<meta charset="utf-8" />',
      (first) =>
        `${first}\n    <meta http-equiv="Content-Security-Policy" content="${rules}" />`
    )
    .replace("</head>", () => `  <style>${css}</style>\n  </head>`)
    .replace(
      "</body>",
      () => `  <script type="module">${js}</script>\n  </body>`
    )
  const elsewhere = /(src|href)="(?!data:)[^"]*"/.exec(
    whole.replace(js, "").replace(css, "")
  )
  if (elsewhere) fail(`the page would load ${elsewhere[0]}`)
  return whole
}

/** Vite knows the packages in the script. These are in the styles, or copied into `src`. */
async function licenseTexts() {
  let all = (await readFile(new URL("licenses.md", dist), "utf8")).trimEnd()
  for (const name of ["shadcn", "tailwindcss", "tw-animate-css"]) {
    const folder = new URL(`../node_modules/${name}/`, import.meta.url)
    const file = (await readdir(folder)).find((it) => /^licen[sc]e/i.test(it))
    if (!file) fail(`${name} has no license`)
    const text = await readFile(new URL(file, folder), "utf8")
    all += `\n\n## ${name}\n\n${text.trim()}`
  }
  // Git changes the line ends of some of them, and then CI would find another file.
  return `${all}\n`.replaceAll("\r\n", "\n")
}

async function asset(end: string) {
  const folder = new URL("assets/", dist)
  const names = (await readdir(folder)).filter((name) => name.endsWith(end))
  if (names.length !== 1) fail(`${names.length} files with ${end}`)
  return readFile(new URL(names[0], folder), "utf8")
}

function fail(why: string): never {
  console.error(why)
  process.exit(1)
}
