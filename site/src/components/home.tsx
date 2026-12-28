import {
  LaptopIcon,
  PartyPopperIcon,
  TypeIcon,
  Volume2Icon,
} from "lucide-react"
import newYear from "../../../docs/images/released/new-year.png"
import picker from "../../../docs/images/released/picker.png"
import stage from "../../../docs/images/released/stage.png"
import { Download } from "@/components/download"
import { Layout } from "@/components/layout"
import {
  Accordion,
  AccordionContent,
  AccordionItem,
  AccordionTrigger,
} from "@/components/ui/accordion"
import { AspectRatio } from "@/components/ui/aspect-ratio"
import {
  Item,
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemMedia,
  ItemTitle,
} from "@/components/ui/item"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import type { Release } from "@/release"
import { words } from "@/words"
import type { Language } from "@/words"

function Section({
  id,
  heading,
  children,
}: {
  id: string
  heading: string
  children: React.ReactNode
}) {
  return (
    <section aria-labelledby={id} className="flex flex-col gap-6 pt-20">
      <h2 id={id} className="text-center text-2xl leading-normal">
        {heading}
      </h2>
      {children}
    </section>
  )
}

function Pictures({ language }: { language: Language }) {
  const text = words[language].pictures
  const pictures = [
    { ...text.picker, file: picker },
    { ...text.stage, file: stage },
    { ...text.newYear, file: newYear },
  ]
  return (
    <Section id="pictures" heading={text.heading}>
      <Tabs defaultValue={picker} className="items-center">
        <TabsList>
          {pictures.map(({ title, file }) => (
            <TabsTrigger key={file} value={file}>
              {title}
            </TabsTrigger>
          ))}
        </TabsList>
        {pictures.map(({ text: alt, file }) => (
          <TabsContent key={file} value={file} className="w-full">
            <AspectRatio ratio={16 / 10}>
              <img
                src={file}
                alt={alt}
                width="960"
                height="600"
                loading="lazy"
                className="size-full rounded-lg border object-contain"
              />
            </AspectRatio>
          </TabsContent>
        ))}
      </Tabs>
    </Section>
  )
}

function Why({ language }: { language: Language }) {
  const text = words[language].why
  const points = [
    { ...text.opens, Icon: LaptopIcon },
    { ...text.thai, Icon: TypeIcon },
    { ...text.sound, Icon: Volume2Icon },
    { ...text.party, Icon: PartyPopperIcon },
  ]
  return (
    <Section id="why" heading={text.heading}>
      <ItemGroup>
        {points.map(({ title, text: description, Icon }) => (
          <Item key={title} role="listitem" variant="muted">
            <ItemMedia variant="icon">
              <Icon aria-hidden className="text-primary" />
            </ItemMedia>
            <ItemContent>
              <ItemTitle>{title}</ItemTitle>
              <ItemDescription className="line-clamp-none">
                {description}
              </ItemDescription>
            </ItemContent>
          </Item>
        ))}
      </ItemGroup>
      <p className="text-center text-muted-foreground">
        {words[language].home.plain}
      </p>
    </Section>
  )
}

function Questions({
  language,
  windows,
}: {
  language: Language
  windows: boolean
}) {
  const text = words[language].questions
  const systems = windows
    ? { ...text.systems, text: text.systemsWithWindows }
    : text.systems
  return (
    <Section id="questions" heading={text.heading}>
      <Accordion type="multiple">
        {[text.songs, text.cost, text.network, systems, text.sends].map(
          ({ title, text: answer }) => (
            <AccordionItem key={title} value={title}>
              <AccordionTrigger>{title}</AccordionTrigger>
              <AccordionContent>{answer}</AccordionContent>
            </AccordionItem>
          )
        )}
      </Accordion>
    </Section>
  )
}

export function Home({
  language,
  release,
}: {
  language: Language
  release: Release | null
}) {
  const text = words[language].home
  return (
    <Layout language={language} page="home">
      <div className="mx-auto max-w-3xl">
        <div className="flex flex-col items-center gap-8 py-16 text-center sm:py-24">
          <div>
            <h1 className="text-4xl leading-normal sm:text-6xl sm:leading-normal">
              <span className="sung">{text.heading}</span>
            </h1>
            <p className="text-xl leading-normal text-muted-foreground">
              {text.subheading}
            </p>
          </div>
          <Download language={language} release={release} />
        </div>
        <Pictures language={language} />
        <Why language={language} />
        <Questions language={language} windows={Boolean(release?.windows)} />
      </div>
    </Layout>
  )
}
