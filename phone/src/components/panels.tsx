import { Alert, AlertTitle } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import type { Panel } from "@/server"
import type { Words } from "@/words"

/** The longest text that the server takes. */
const longestText = 80

/** What gets the focus comes to rest above the lines at the bottom, which would cover it. */
const aboveFooter = "scroll-mb-40"

/** A message that has no name yet. */
export type Draft = { to: number } & ({ button: string } | { text: string })

type Props = {
  panels: ReadonlyArray<Panel>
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

function PanelView({ panel, sent, words, ...rest }: ViewProps) {
  const name = panel.name[words.language]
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
              className={aboveFooter}
              onClick={(event) =>
                rest.onSend({ to: panel.id, button }, event.currentTarget)
              }
            >
              {button}
            </Button>
          ))}
        </div>
      )}
      {panel.write && <Writing panel={panel} words={words} {...rest} />}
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

type WritingProps = Omit<ViewProps, "sent">

function Writing({ panel, drafts, words, onDraft, onSend }: WritingProps) {
  const text = drafts[panel.id] ?? ""
  return (
    <form
      className="flex flex-wrap gap-2"
      onSubmit={(event) => {
        event.preventDefault()
        if (!text.trim()) return
        const field = event.currentTarget.querySelector("input")!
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
      >
        {words.message.send}
      </Button>
    </form>
  )
}
