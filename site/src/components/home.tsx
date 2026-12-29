import { Layout } from "@/components/layout"
import { Night } from "@/components/night"
import {
  Accordion,
  AccordionContent,
  AccordionItem,
  AccordionTrigger,
} from "@/components/ui/accordion"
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
        <Accordion type="multiple">
          {questionsFor(language, release).map(({ title, text }) => (
            <AccordionItem key={title} value={title}>
              <AccordionTrigger>{title}</AccordionTrigger>
              <AccordionContent>{text}</AccordionContent>
            </AccordionItem>
          ))}
        </Accordion>
      </section>
    </Layout>
  )
}
