import { Alert, AlertTitle } from "@/components/ui/alert"
import type { State } from "@/party"
import { turn } from "@/turn"
import type { Words } from "@/words"

/** What a guest has to know now. A screen reader says it when it changes. */
export function StatusBar({ state, words }: { state: State; words: Words }) {
  const { queue, trouble, notice, seconds } = state
  const problem = trouble
    ? words.trouble[trouble]
    : notice === "wait"
      ? words.notice.wait(seconds)
      : notice && words.notice[notice]
  // When the computer is away, nobody knows whose turn it is.
  const now = !trouble && queue ? turn(queue, words) : undefined
  return (
    <footer className="bottom-0 z-10 mt-auto flex flex-col gap-2 bg-background p-2 tall:sticky">
      {problem && (
        <Alert variant="destructive">
          <AlertTitle>{problem}</AlertTitle>
        </Alert>
      )}
      <div role="status">
        {now && (
          <Alert role="presentation">
            <AlertTitle>{now}</AlertTitle>
          </Alert>
        )}
      </div>
    </footer>
  )
}
