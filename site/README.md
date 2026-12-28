# The web page

[qaraoke.fourbite.dev](https://qaraoke.fourbite.dev), where people download Qaraoke. It is made of finished files, so it
needs no server.

You need Node 22.18 or later, and [pnpm](https://pnpm.io).

```sh
pnpm install
pnpm dev                          # http://localhost:3000
pnpm lint && pnpm typecheck && pnpm test
RELEASE_FILE=tests/release.json pnpm build
pnpm test:browser                 # needs Chrome, and the build before
pnpm preview                      # the finished pages, http://localhost:4186
```

- **Words** are in `src/words.ts`, in Thai and English. A text in only one language is a type error.
- **The guide** is `docs/guide`, and is never copied here.
- **The pictures of the app** are in `docs/images/released`, from the version that is out.
  [Release](../docs/release.md#publish) says how they change. In the guide, a picture of something newer stands under
  words such as "From 0.2 on".
- **The release** comes from GitHub when the page is built. `RELEASE_FILE` takes its place, for a test.
- **The components** in `src/components/ui` are as shadcn/ui makes them: `pnpm shadcn add <name>` brings a new one. Our
  own classes only place things, and `@shadcn/lint` looks after that.
- **The pictures of a shared link** are drawn by `pnpm share`, after a change of the first words or the icon.
- **`build/check.ts`** ends the build on a link, a picture or an anchor that is not there, on anything from another
  server, and when the two guides do not have the same headings and pictures.

`.github/workflows/site.yml` publishes it with GitHub Pages.
