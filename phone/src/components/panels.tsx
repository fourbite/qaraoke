import { cn } from "cn"
import { Alert, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Spinner } from "@/components/ui/spinner"
import type { Message, Panel } from "@/server"
import type { Words } from "@/words"

/** The longest text that the server takes. */
const longestText = 80

/** What gets the focus comes to rest above the lines at the bottom, which would cover it. */
const aboveFooter = "scroll-mb-40"

/** With large text, a name can be wider than a small phone. */
const wrapping = "h-auto min-h-10 max-w-full wrap-anywhere whitespace-normal"

/** A message that has no name yet. */
export type Draft = { to: number } & ({ button: string } | { text: string })

type Props = {
  panels: ReadonlyArray<Panel>
  /** Until it has arrived, no other one can go. */
  sending?: Message
  /** The one that has just got a message. */
  sent?: number
  /** What somebody has written so far, by the number of the panel. */
  drafts: Record<number, string>
  words: Words
  onDraft: (id: number, text: string) => void
  /** `from` has the focus again when the name was asked first. */
  onSend: (message: Draft, from: HTMLElement) => void
}

/** What plugins have here. Each has its name above it, so that nobody takes its words for ours. */
export function Panels({ panels, ...rest }: Props) {
  return panels.map((panel) => (
    <PanelView key={panel.id} panel={panel} {...rest} />
  ))
}

type ViewProps = Omit<Props, "panels"> & { panel: Panel }

function PanelView({ panel, sent, ...rest }: ViewProps) {
  const { sending, words } = rest
  const name = panel.name[words.language]
  const isOnItsWay = (button: string) =>
    sending?.to === panel.id && "button" in sending && sending.button === button
  return (
    <section aria-label={name} className="flex flex-col gap-3 px-2 py-4">
      <h2 className="wrap-anywhere">{name}</h2>
      {panel.buttons.length > 0 && (
        <div className="flex flex-wrap gap-2">
          {panel.buttons.map((button) => (
            <Button
              key={button}
              variant="outline"
              size="lg"
              className={cn(aboveFooter, wrapping)}
              aria-disabled={sending !== undefined}
              onClick={(event) => {
                if (sending) return
                rest.onSend({ to: panel.id, button }, event.currentTarget)
              }}
            >
              <Label
                sending={sending}
                isOnItsWay={isOnItsWay(button)}
                words={words}
              >
                {button}
              </Label>
            </Button>
          ))}
        </div>
      )}
      {panel.write && <Writing panel={panel} {...rest} />}
      <div role="status">
        {sent === panel.id && (
          <Alert role="presentation">
            <AlertTitle>{words.message.sent}</AlertTitle>
          </Alert>
        )}
      </div>
    </section>
  )
}

type LabelProps = {
  sending?: Message
  isOnItsWay: boolean
  words: Words
  children: string
}

/** Shows which one is on its way, and that the others have to wait for it. */
function Label({ sending, isOnItsWay, words, children }: LabelProps) {
  if (isOnItsWay) {
    return (
      <>
        <Spinner role="img" aria-label={words.message.sending} />
        {children}
      </>
    )
  }
  return <span className={cn(sending && "opacity-50")}>{children}</span>
}

type WritingProps = Omit<ViewProps, "sent">

function Writing({
  panel,
  sending,
  drafts,
  words,
  onDraft,
  onSend,
}: WritingProps) {
  const text = drafts[panel.id] ?? ""
  const isOnItsWay = sending?.to === panel.id && "text" in sending
  return (
    <form
      className="flex flex-wrap gap-2"
      onSubmit={(event) => {
        event.preventDefault()
        if (sending || !text.trim()) return
        const field = event.currentTarget.querySelector("input")!
        // Once it was sent, the button cannot be used, and what cannot be used loses the focus.
        field.focus()
        onSend({ to: panel.id, text }, field)
      }}
    >
      <Input
        className="min-w-0 flex-1 basis-40"
        aria-label={words.message.label}
        placeholder={words.message.label}
        autoComplete="off"
        enterKeyHint="send"
        maxLength={longestText}
        value={text}
        // WebKit leaves it below the line at the bottom.
        onFocus={(event) =>
          event.currentTarget.scrollIntoView({ block: "center" })
        }
        onChange={(event) => onDraft(panel.id, event.target.value)}
      />
      <Button
        type="submit"
        size="lg"
        className={aboveFooter}
        disabled={!text.trim()}
        aria-disabled={sending !== undefined}
      >
        <Label sending={sending} isOnItsWay={isOnItsWay} words={words}>
          {words.message.send}
        </Label>
      </Button>
    </form>
  )
}
