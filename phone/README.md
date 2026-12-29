# The page on the phone

What a phone opens after it scans the code: search, add a song, and see the queue. `qaraoke-remote` has the finished page
inside, as one packed file, so nobody needs Node to build or run the app. [Phones on the home network](../docs/remote.md)
says what it may ask, and [the design](../docs/design.md#phone) how it looks.

After a change here, build it and commit the file that comes out. CI builds it again and wants the same one.

You need Node 22.18 or later, and [pnpm](https://pnpm.io).

```sh
pnpm install
pnpm lint && pnpm typecheck && pnpm test
pnpm build                        # writes crates/qaraoke-remote/src/page.html.gz and the licenses
cargo build -p qaraoke-remote --example party
pnpm test:browser                 # needs the two builds before, Chrome, and pnpm playwright install webkit
```

To try it, `cargo run -p qaraoke-remote --example party` starts a party with made-up songs and writes its address. Any phone
in the same Wi-Fi can open it, and Enter ends the song on the stage. For quick changes of the page, start it with
`-- --alone`, and then `PARTY=<its address> pnpm dev`.

- **Words** are in `src/words.ts`, in Thai and English. A text in only one language is a type error.
- **The components** in `src/components/ui` are as shadcn/ui makes them: `pnpm shadcn add <name>` brings a new one. Our
  own classes only place things, and `@shadcn/lint` looks after that.
- **`build/pack.ts`** makes one file of the page, with the font, the styles and the script inside. It stops above 200 KB,
  or when the page would load anything else.
- **`build/styles.ts`** rewrites the styles for browsers of the end of 2020. Tailwind is made for those of 2023.
- **`tests/old.cjs`** adds a song in Chromium 88 and WebKit 14.0, which an old image of Playwright has. CI runs it.
