// What `build/guide.ts` makes from the Markdown.
declare module "*.md" {
  import type { MDXContent } from "mdx/types"

  export const contents: Array<{ id: string; text: string }>
  const Content: MDXContent
  export default Content
}
