type Link = { title: string; url: string }

type Ways = {
  /** Not every browser has a share sheet. */
  share?: (link: Link) => Promise<void>
  copy: (text: string) => Promise<void>
}

export type Sent = "shared" | "copied" | "failed"

function isClosed(error: unknown) {
  return error instanceof DOMException && error.name === "AbortError"
}

/** Opens the share sheet, or copies the address when there is none. */
export async function sendLink(link: Link, ways: Ways): Promise<Sent> {
  if (ways.share) {
    try {
      await ways.share(link)
      return "shared"
    } catch (error) {
      if (isClosed(error)) return "shared"
    }
  }
  try {
    await ways.copy(link.url)
    return "copied"
  } catch {
    return "failed"
  }
}

/** Browsers inside of other apps often have no clipboard, or refuse it. The old way needs a text that is selected. */
export async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text)
  } catch {
    const field = document.createElement("textarea")
    field.value = text
    field.readOnly = true
    field.className = "sr-only"
    const before = document.activeElement
    document.body.append(field)
    field.select()
    const isCopied = document.execCommand("copy")
    field.remove()
    if (before instanceof HTMLElement) before.focus({ preventScroll: true })
    if (!isCopied) throw new Error("Not copied")
  }
}
