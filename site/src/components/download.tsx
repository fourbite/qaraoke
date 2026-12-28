import { useState } from "react"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { links, paths, site } from "@/links"
import type { Download as File, Release } from "@/release"
import { sendLink } from "@/share"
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
    <div data-for={system} className="flex flex-col items-center gap-4">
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
    <p className="flex flex-wrap items-center justify-center gap-x-3 gap-y-1 text-sm text-muted-foreground">
      {version && <Badge variant="secondary">{version}</Badge>}
      {file && <span>{Math.round(file.size / 1_000_000)} MB</span>}
      <span>{needs}</span>
    </p>
  )
}

function Share({
  language,
  children,
}: {
  language: Language
  children: React.ReactNode
}) {
  const text = words[language]
  const [sent, setSent] = useState<Sent>("shared")
  const send = async () => {
    const link = {
      title: text.home.title,
      url: site + paths.home[language],
    }
    setSent(
      await sendLink(link, {
        // Old browsers have no share sheet, whatever the types say.
        share: "share" in navigator ? (it) => navigator.share(it) : undefined,
        copy: (it) => navigator.clipboard.writeText(it),
      })
    )
  }
  const messages: Record<Sent, string> = {
    shared: "",
    copied: text.download.copied,
    failed: text.download.notCopied,
  }
  return (
    <>
      <Button size="lg" onClick={send}>
        {text.download.share}
      </Button>
      {children}
      <p role="status" className="text-sm">
        {messages[sent]}
      </p>
    </>
  )
}

export function Download({
  language,
  release,
}: {
  language: Language
  release: Release | null
}) {
  const text = words[language].download
  const forMac = (
    <Details
      version={release?.version}
      file={release?.mac}
      needs={text.macNeeds}
    />
  )
  return (
    <>
      <For system="mac">
        <Main href={release?.mac.url ?? links.roadmap}>
          {release ? text.mac : text.firstVersion}
        </Main>
        {forMac}
      </For>
      <For system="windows">
        {release?.windows ? (
          <>
            <Main href={release.windows.url}>{text.windows}</Main>
            <Details
              version={release.version}
              file={release.windows}
              needs={text.windowsNeeds}
            />
          </>
        ) : (
          <>
            <Main href={links.roadmap}>{text.windowsLater}</Main>
            {forMac}
          </>
        )}
      </For>
      <For system="linux">
        <Main href={links.roadmap}>{text.linuxLater}</Main>
        {forMac}
      </For>
      <For system="phone">
        <Share language={language}>{forMac}</Share>
      </For>
    </>
  )
}
