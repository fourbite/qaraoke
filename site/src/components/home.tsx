import { Fragment } from "react"
import { Layout } from "@/components/layout"
import { Night } from "@/components/night"
import {
  Item,
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemSeparator,
  ItemTitle,
} from "@/components/ui/item"
import type { Release } from "@/release"
import { questionsFor, words } from "@/words"
import type { Language } from "@/words"

export function Home({
  language,
  release,
}: {
  language: Language
  release: Release | null
}) {
  return (
    <Layout language={language} page="home">
      <Night language={language} release={release} />
      <section
        aria-labelledby="questions"
        className="mx-auto flex max-w-3xl flex-col gap-6 px-4 pt-24"
      >
        <h2 id="questions" className="font-bold">
          {words[language].questions.heading}
        </h2>
        <ItemGroup>
          {questionsFor(language, release).map(({ title, text }, index) => (
            <Fragment key={title}>
              {index > 0 && <ItemSeparator className="my-0" />}
              <Item role="listitem" size="xs" className="-mx-3 w-auto">
                <ItemContent className="md:flex-row">
                  <ItemTitle className="md:w-1/3 md:shrink-0 md:self-start">
                    <h3>{title}</h3>
                  </ItemTitle>
                  <ItemDescription className="line-clamp-none md:flex-1">
                    {text}
                  </ItemDescription>
                </ItemContent>
              </Item>
            </Fragment>
          ))}
        </ItemGroup>
      </section>
    </Layout>
  )
}
