import {
  HeadContent,
  Scripts,
  createRootRoute,
  useLocation,
} from "@tanstack/react-router"
import font from "../made/NotoSansThai-Regular.woff2"
import styles from "../styles.css?url"
import { NotFound } from "@/components/not-found"
import { systemOf } from "@/system"

export const Route = createRootRoute({
  head: () => ({
    meta: [
      { charSet: "utf-8" },
      { name: "viewport", content: "width=device-width, initial-scale=1" },
      { name: "theme-color", content: "#0b0b12" },
    ],
    links: [
      {
        rel: "preload",
        href: font,
        as: "font",
        type: "font/woff2",
        crossOrigin: "anonymous",
      },
      { rel: "stylesheet", href: styles },
    ],
  }),
  notFoundComponent: NotFound,
  shellComponent: Document,
})

const writeSystem = `document.documentElement.dataset.system=(${systemOf.toString()})(navigator.userAgent,navigator.maxTouchPoints)`

function Document({ children }: { children: React.ReactNode }) {
  const path = useLocation({ select: ({ pathname }) => pathname })
  const english = /^\/en(\/|$)/.test(path)
  // GitHub Pages shows the page for a wrong address under that address, where React would not find itself again.
  const isStill = /^\/404(\/|$)/.test(path)
  return (
    // The script in the head adds the system, which the server cannot know.
    <html
      lang={english ? "en" : "th"}
      className="dark"
      suppressHydrationWarning
    >
      <head>
        <script
          dangerouslySetInnerHTML={{ __html: writeSystem }}
          suppressHydrationWarning
        />
        <HeadContent />
      </head>
      <body>
        {children}
        {!isStill && <Scripts />}
      </body>
    </html>
  )
}
