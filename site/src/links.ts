import type { Language } from "./words.ts"

export const site = "https://qaraoke.fourbite.dev"
export const repository = "https://github.com/fourbite/qaraoke"

/** A document of the repository, as people read it on GitHub. `build/check.ts` looks whether it is there. */
export function documentUrl(path: string) {
  return `${repository}/blob/main/${path}`
}

export const links = {
  discord: "https://discord.gg/EfhAApyK5p",
  problems: documentUrl("docs/known-problems.md"),
  roadmap: documentUrl("docs/roadmap.md"),
  source: repository,
}

export const helpUrl: Record<Language, string> = {
  th: documentUrl("SUPPORT.md"),
  en: documentUrl("SUPPORT.md#where-to-go"),
}

export type Page = "home" | "guide"

/** With the slash at the end, because GitHub Pages sends everybody there anyway. */
export const paths: Record<Page, Record<Language, string>> = {
  home: { th: "/", en: "/en/" },
  guide: { th: "/guide/", en: "/en/guide/" },
}
