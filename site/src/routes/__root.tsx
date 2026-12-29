import {
  HeadContent,
  Scripts,
  createRootRoute,
  useLocation,
} from "@tanstack/react-router"
import font from "../fonts/NotoSansThai.woff2"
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

/** When a script does not come, the page is the one without JavaScript, where everything can be read. */
const watchScripts = `addEventListener("error",e=>{if(e.target.matches?.("script,link[rel=modulepreload]"))delete document.documentElement.dataset.system},true)`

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
          dangerouslySetInnerHTML={{ __html: `${writeSystem};${watchScripts}` }}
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
