import { existsSync, readFileSync, readdirSync, statSync } from "node:fs"
import { join } from "node:path"
import GithubSlugger from "github-slugger"
import { parse } from "node-html-parser"
import type { HTMLElement } from "node-html-parser"
import { documentUrl, site as online } from "../src/links.ts"

const github = documentUrl("")

function filesIn(folder: string, ending: string) {
  return readdirSync(folder, { recursive: true, encoding: "utf8" })
    .filter((name) => name.endsWith(ending))
    .sort()
}

function isFile(path: string) {
  return existsSync(path) && statSync(path).isFile()
}

function headingsOf(markdown: string) {
  const text = markdown.replace(/^```[^]*?^```/gm, "")
  return [...text.matchAll(/^(#+) +(.+)$/gm)]
}

/** The anchors that GitHub gives to the headings of a document. */
function anchorsOf(markdown: string) {
  const slugger = new GithubSlugger()
  return headingsOf(markdown).map(([, , text]) => slugger.slug(text))
}

function idsOf(html: string) {
  return parse(html)
    .querySelectorAll("[id]")
    .map((element) => element.id)
}

function addressIn(href: string) {
  const [path, anchor = ""] = href.split("#")
  return { path: decodeURI(path), anchor: decodeURIComponent(anchor) }
}

function leadsSomewhere(
  file: string,
  anchor: string,
  idsIn: (text: string) => Array<string>
) {
  if (!isFile(file)) return false
  return !anchor || idsIn(readFileSync(file, "utf8")).includes(anchor)
}

/** Whether a link leads to something. What lies on other servers is not asked for. */
function isGoodLink(
  href: string,
  from: string,
  site: string,
  repository: string
) {
  if (href.startsWith(github)) {
    const { path, anchor } = addressIn(href.slice(github.length))
    return leadsSomewhere(join(repository, path), anchor, anchorsOf)
  }
  if (/^[a-z]+:/.test(href)) return true
  const { path, anchor } = addressIn(href)
  const target = path ? join(site, path) : from
  const file = path.endsWith("/") ? join(target, "index.html") : target
  return leadsSomewhere(file, anchor, idsOf)
}

/** What a browser loads by itself. */
const loaded =
  "[src], link[rel=stylesheet], link[rel=icon], link[rel=preload], link[rel=modulepreload]"

function problemsOfLoading(page: HTMLElement, site: string) {
  return page
    .querySelectorAll(loaded)
    .map((element) => String(element.attributes.src ?? element.attributes.href))
    .filter((address) => !isOurFile(address, site))
    .map((address) => `loads ${address}, which is not a file of the page`)
}

function isOurFile(address: string, site: string) {
  if (address.startsWith("data:")) return true
  return /^\/(?!\/)/.test(address) && isFile(join(site, decodeURI(address)))
}

function problemsOfSharing(page: HTMLElement, site: string) {
  const language = page.querySelector("html")?.getAttribute("lang")
  const tag = (name: string) =>
    page
      .querySelector(`meta[property="og:${name}"]`)
      ?.getAttribute("content") ?? ""
  const picture = `/share-${language}.png`
  return [
    !tag("title") && "has no og:title",
    !tag("description") && "has no og:description",
    (tag("image") !== online + picture || !isFile(join(site, picture))) &&
      `has no og:image in its language: ${tag("image")}`,
  ].filter((problem) => problem !== false)
}

function problemsOfPage(name: string, site: string, repository: string) {
  const path = join(site, name)
  const page = parse(readFileSync(path, "utf8"))
  const links = page
    .querySelectorAll("a[href]")
    .map((link) => String(link.getAttribute("href")))
    .filter((href) => !isGoodLink(href, path, site, repository))
    .map((href) => `leads to ${href}, which is not there`)
  // Nobody shares the page for an address that is wrong.
  const sharing = name === "404.html" ? [] : problemsOfSharing(page, site)
  return [...links, ...problemsOfLoading(page, site), ...sharing].map(
    (problem) => `${name} ${problem}`
  )
}

function problemsOfStyle(name: string, site: string) {
  const style = readFileSync(join(site, name), "utf8")
  const elsewhere = /(?:url\(|@import)\s*["']?((?:https?:)?\/\/[^"')]+)/g
  return [...style.matchAll(elsewhere)].map(
    ([, address]) => `${name} loads ${address} from another server`
  )
}

function shapeOf(markdown: string) {
  const headings = headingsOf(markdown).map(([, level]) => level)
  const pictures = [...markdown.matchAll(/!\[[^\]]*\]\(([^)]+)\)/g)]
  return headings.concat(pictures.map(([, source]) => source)).join(" ")
}

function problemsOfGuides(repository: string) {
  const [thai, english] = ["th", "en"].map((language) =>
    shapeOf(readFileSync(join(repository, `docs/guide/${language}.md`), "utf8"))
  )
  return thai === english
    ? []
    : ["docs/guide does not have the same headings and pictures in th and en"]
}

/** What is wrong with the finished pages in the folder `site`, made from the documents in `repository`. */
export function problemsOf(site: string, repository: string) {
  const pages = filesIn(site, ".html")
  if (pages.length === 0) return [`There are no pages in ${site}`]
  return [
    ...pages.flatMap((name) => problemsOfPage(name, site, repository)),
    ...filesIn(site, ".css").flatMap((name) => problemsOfStyle(name, site)),
    ...problemsOfGuides(repository),
  ]
}
