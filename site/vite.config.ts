import { readFile } from "node:fs/promises"
import { fileURLToPath } from "node:url"
import mdx from "@mdx-js/rollup"
import tailwindcss from "@tailwindcss/vite"
import { tanstackStart } from "@tanstack/react-start/plugin/vite"
import viteReact from "@vitejs/plugin-react"
import rehypeSlug from "rehype-slug"
import remarkGfm from "remark-gfm"
import { defineConfig } from "vite"
import { guide } from "./build/guide.ts"
import { latestRelease, readRelease } from "./build/release.ts"

const repository = fileURLToPath(new URL("..", import.meta.url))

/** A pull request names a file here, so that it does not depend on what is released. */
async function release() {
  const { RELEASE_FILE, GITHUB_TOKEN } = process.env
  return RELEASE_FILE
    ? readRelease(JSON.parse(await readFile(RELEASE_FILE, "utf8")))
    : latestRelease(fetch, GITHUB_TOKEN)
}

export default defineConfig(async () => ({
  define: { __RELEASE__: JSON.stringify(await release()) },
  resolve: {
    tsconfigPaths: true,
    // The guide lies outside of this folder and would not find it.
    dedupe: ["react"],
  },
  server: { fs: { allow: [repository] } },
  build: {
    // The licenses of the packages have to go with their code.
    license: { fileName: "licenses/packages.md" },
  },
  plugins: [
    {
      enforce: "pre" as const,
      ...mdx({
        // Markdown as on GitHub, without the additions of MDX.
        format: "md",
        remarkPlugins: [remarkGfm],
        rehypePlugins: [rehypeSlug, guide],
      }),
    },
    tailwindcss(),
    tanstackStart({
      pages: [{ path: "/404", prerender: { outputPath: "/404.html" } }],
      prerender: { enabled: true, crawlLinks: false, failOnError: true },
    }),
    viteReact(),
  ],
}))
