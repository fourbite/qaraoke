import type { MDXComponents } from "mdx/types"
import * as english from "../../../docs/guide/en.md"
import * as thai from "../../../docs/guide/th.md"
import { Layout } from "@/components/layout"
import { Button } from "@/components/ui/button"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table"
import { words } from "@/words"
import type { Language } from "@/words"

const guides = { th: thai, en: english }

const components: MDXComponents = {
  table: Table,
  thead: TableHeader,
  tbody: TableBody,
  tr: TableRow,
  th: TableHead,
  td: ({ children }) => (
    <TableCell className="whitespace-normal">{children}</TableCell>
  ),
}

export function Guide({ language }: { language: Language }) {
  const { default: Content, contents } = guides[language]
  const heading = words[language].guide.contents
  return (
    <Layout language={language} page="guide">
      <div className="mx-auto flex max-w-5xl justify-center gap-12 px-4 py-8">
        <article className="typeset max-w-3xl min-w-0 grow">
          <Content components={components} />
        </article>
        <nav
          aria-label={heading}
          className="sticky top-20 hidden w-64 shrink-0 self-start lg:block"
        >
          <p className="text-sm text-muted-foreground">{heading}</p>
          <ul>
            {contents.map(({ id, text }) => (
              <li key={id}>
                <Button asChild variant="link">
                  <a href={`#${id}`}>{text}</a>
                </Button>
              </li>
            ))}
          </ul>
        </nav>
      </div>
    </Layout>
  )
}
