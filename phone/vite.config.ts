import tailwindcss from "@tailwindcss/vite"
import viteReact from "@vitejs/plugin-react"
import { defineConfig } from "vite"

/** For `pnpm dev`: the server that `cargo run -p qaraoke-remote --example party -- --alone` has started. */
const party = process.env.PARTY

export default defineConfig({
  base: "./",
  resolve: { tsconfigPaths: true },
  server: party
    ? {
        proxy: {
          "/api": {
            target: new URL(party).origin,
            rewrite: (path) => new URL(party).pathname + path.slice(1),
            headers: { origin: new URL(party).origin },
            changeOrigin: true,
          },
        },
      }
    : {},
  build: {
    // iOS 14 and Chrome of the end of 2020.
    target: ["chrome87", "safari14"],
    // The font goes into the styles. `build/pack.ts` makes one page of all files.
    assetsInlineLimit: () => true,
    modulePreload: false,
    // Done in build/pack.ts, which knows more about old browsers.
    cssMinify: false,
    // The licenses of the packages have to go with their code.
    license: { fileName: "licenses.md" },
  },
  plugins: [tailwindcss(), viteReact()],
})
