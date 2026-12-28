declare module "wawoff2" {
  const wawoff2: { compress: (font: Uint8Array) => Promise<Uint8Array> }
  export default wawoff2
}

// What `build/guide.ts` makes from the Markdown.
declare module "*.md" {
  import type { MDXContent } from "mdx/types"

  export const contents: Array<{ id: string; text: string }>
  const Content: MDXContent
  export default Content
}
