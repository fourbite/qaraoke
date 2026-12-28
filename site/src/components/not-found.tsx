import { Layout } from "@/components/layout"
import { Button } from "@/components/ui/button"
import { paths } from "@/links"
import { words } from "@/words"

/** GitHub Pages shows it for every address that is not there, so it speaks both languages. */
export function NotFound() {
  return (
    <Layout language="th" page="home">
      <div className="flex flex-col items-center gap-16 py-24 text-center">
        {(["th", "en"] as const).map((language) => {
          const text = words[language].notFound
          const Heading = language === "th" ? "h1" : "h2"
          return (
            <section
              key={language}
              lang={language}
              className="flex flex-col items-center gap-4"
            >
              <Heading className="text-3xl leading-normal">
                {text.title}
              </Heading>
              <p className="text-muted-foreground">{text.text}</p>
              <Button asChild>
                <a href={paths.home[language]}>{text.home}</a>
              </Button>
            </section>
          )
        })}
      </div>
    </Layout>
  )
}
