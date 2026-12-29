import icon from "../../../packaging/macos/icon.svg"
import { Button } from "@/components/ui/button"
import { Separator } from "@/components/ui/separator"
import { helpUrl, links, paths } from "@/links"
import type { Page } from "@/links"
import { otherLanguage, words } from "@/words"
import type { Language } from "@/words"

export function Layout({
  language,
  page,
  children,
}: {
  language: Language
  page: Page
  children: React.ReactNode
}) {
  const text = words[language]
  const other = otherLanguage[language]
  const footer = [
    [text.links.guide, paths.guide[language]],
    [text.links.problems, links.problems],
    [text.links.help, helpUrl[language]],
    [text.links.discord, links.discord],
    [text.links.source, links.source],
    [text.links.roadmap, links.roadmap],
  ]
  return (
    <div className="flex min-h-svh flex-col">
      <Button asChild className="absolute top-2 left-2 not-focus:sr-only">
        <a href="#content">{text.toContent}</a>
      </Button>
      <header className="top-bar">
        <Button asChild variant="ghost">
          <a href={paths.home[language]}>
            <img src={icon} alt="" width="36" height="36" />
            Qaraoke
          </a>
        </Button>
        <nav aria-label={text.navigation} className="flex">
          <Button asChild variant="ghost">
            <a href={paths.guide[language]}>{text.links.guide}</a>
          </Button>
          <Button asChild variant="ghost">
            <a href={helpUrl[language]} className="max-sm:hidden">
              {text.links.help}
            </a>
          </Button>
          <Button asChild variant="ghost">
            <a href={paths[page][other]} hrefLang={other} lang={other}>
              {words[other].languageName}
            </a>
          </Button>
        </nav>
      </header>
      <main id="content" tabIndex={-1} className="grow outline-none">
        {children}
      </main>
      <footer className="mx-auto w-full max-w-5xl px-4 pt-16 pb-6">
        <Separator />
        <ul className="flex flex-wrap justify-center gap-x-2 pt-4">
          {footer.map(([name, href]) => (
            <li key={href}>
              <Button asChild variant="link">
                <a href={href}>{name}</a>
              </Button>
            </li>
          ))}
        </ul>
      </footer>
    </div>
  )
}
