import icon from "../../packaging/macos/icon.svg"
import { paths, site } from "@/links"
import type { Page } from "@/links"
import { otherLanguage, words } from "@/words"
import type { Language } from "@/words"

const locale = { th: "th_TH", en: "en_US" }

/** What search and a shared link show of a page, in its own language. */
export function headOf(page: Page, language: Language) {
  const { title, description } = words[language][page]
  const url = site + paths[page][language]
  const property = (name: string, content: string) => ({
    property: `og:${name}`,
    content,
  })
  return {
    meta: [
      { title },
      { name: "description", content: description },
      property("type", "website"),
      property("site_name", "Qaraoke"),
      property("title", title),
      property("description", description),
      property("url", url),
      property("locale", locale[language]),
      property("locale:alternate", locale[otherLanguage[language]]),
      property("image", `${site}/share-${language}.png`),
      property("image:width", "1200"),
      property("image:height", "630"),
      property("image:alt", words[language].sharePicture),
      { name: "twitter:card", content: "summary_large_image" },
    ],
    links: [
      { rel: "icon", type: "image/svg+xml", href: icon },
      { rel: "canonical", href: url },
      ...(["th", "en"] as const).map((hrefLang) => ({
        rel: "alternate",
        hrefLang,
        href: site + paths[page][hrefLang],
      })),
    ],
  }
}
