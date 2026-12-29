import { Fragment, useState } from "react"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { links, paths, site } from "@/links"
import type { Download as File, Release } from "@/release"
import type { SingVariant } from "@/components/sing-button"
import { copyText, sendLink } from "@/share"
import type { Sent } from "@/share"
import type { System } from "@/system"
import { words } from "@/words"
import type { Language } from "@/words"

/** One for each system is in the page, and `styles.css` shows the right one. */
function For({
  system,
  children,
}: {
  system: System
  children: React.ReactNode
}) {
  return (
    <div data-for={system} className="flex flex-col items-center gap-2">
      {children}
    </div>
  )
}

function Buttons({ children }: { children: React.ReactNode }) {
  return (
    <div className="flex flex-wrap items-center justify-center gap-3">
      {children}
    </div>
  )
}

function Main({ href, children }: { href: string; children: string }) {
  return (
    <Button asChild size="lg">
      <a href={href}>{children}</a>
    </Button>
  )
}

function Details({
  version,
  file,
  needs,
}: {
  version?: string
  file?: File
  needs: string
}) {
  return (
    <p className="flex flex-wrap items-center justify-center gap-x-3 text-muted-foreground">
      {version && <Badge variant="secondary">{version}</Badge>}
      {file && <span>{Math.round(file.size / 1_000_000)} MB</span>}
      <span>{needs}</span>
    </p>
  )
}

type Sing = (variant: SingVariant) => React.ReactNode

function Share({
  language,
  sing,
  linkFirst,
  children,
}: {
  language: Language
  sing?: Sing
  linkFirst: boolean
  children: React.ReactNode
}) {
  const text = words[language]
  const [sent, setSent] = useState<Sent>("shared")
  const send = async () => {
    const link = {
      title: text.home.title,
      url: site + paths.home[language],
    }
    // Not every browser has a share sheet, whatever the types say.
    const canShare = typeof navigator.share === "function"
    setSent(
      await sendLink(link, {
        share: canShare ? (it) => navigator.share(it) : undefined,
        copy: copyText,
      })
    )
  }
  const messages: Record<Sent, string> = {
    shared: "",
    copied: text.download.copied,
    failed: text.download.notCopied,
  }
  const isFirst = linkFirst || !sing
  const buttons = [
    <Button
      key="send"
      size="lg"
      variant={isFirst ? "default" : "secondary"}
      onClick={send}
    >
      {text.download.share}
    </Button>,
    <Fragment key="sing">{sing?.(isFirst ? "secondary" : "default")}</Fragment>,
  ]
  return (
    <>
      {/* One below the other, so that nothing moves away under a finger when a word gets shorter. */}
      <div className="flex flex-col items-center gap-3 landscape:flex-row">
        {isFirst ? buttons : buttons.reverse()}
      </div>
      {children}
      <p role="status">{messages[sent]}</p>
    </>
  )
}

/** The setup, or when it comes. Until then, there is the app for the Mac to read about. */
function ForWindows({
  language,
  release,
  second,
  isShort,
  children,
}: {
  language: Language
  release: Release | null
  second: React.ReactNode
  isShort: boolean
  children: React.ReactNode
}) {
  const text = words[language].download
  if (!release?.windows) {
    return (
      <>
        <Buttons>
          <Main href={links.roadmap}>{text.windowsLater}</Main>
          {second}
        </Buttons>
        {children}
      </>
    )
  }
  const { version, windows } = release
  return (
    <>
      <Buttons>
        <Main href={windows.url}>{text.windows}</Main>
        {second}
      </Buttons>
      {!isShort && (
        <Details version={version} file={windows} needs={text.windowsNeeds} />
      )}
    </>
  )
}

export function Download({
  language,
  release,
  sing,
  linkFirst = true,
  isShort = false,
}: {
  language: Language
  release: Release | null
  /** The button for the song, which comes second on a computer. */
  sing?: Sing
  /** On a phone, the song comes first until it was sung. */
  linkFirst?: boolean
  /** Without the version, the size and what it needs. */
  isShort?: boolean
}) {
  const text = words[language].download
  const forMac = isShort ? null : (
    <Details
      version={release?.version}
      file={release?.mac}
      needs={text.macNeeds}
    />
  )
  const second = sing?.("secondary")
  return (
    <>
      <For system="mac">
        <Buttons>
          <Main href={release?.mac.url ?? links.roadmap}>
            {release ? text.mac : text.firstVersion}
          </Main>
          {second}
        </Buttons>
        {forMac}
      </For>
      <For system="windows">
        <ForWindows
          language={language}
          release={release}
          second={second}
          isShort={isShort}
        >
          {forMac}
        </ForWindows>
      </For>
      <For system="linux">
        <Buttons>
          <Main href={links.roadmap}>{text.linuxLater}</Main>
          {second}
        </Buttons>
        {forMac}
      </For>
      <For system="phone">
        <Share language={language} sing={sing} linkFirst={linkFirst}>
          {forMac}
        </Share>
      </For>
    </>
  )
}
