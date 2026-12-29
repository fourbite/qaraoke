import { Loading, Nothing } from "@/components/song-list"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemMedia,
  ItemTitle,
} from "@/components/ui/item"
import type { Tap } from "@/party"
import type { Place, Queue } from "@/server"
import type { Words } from "@/words"

/** With large text on a small phone, the button of a row goes below its words. */
type Props = {
  queue?: Queue
  words: Words
  name: string
  taps: ReadonlyArray<Tap>
  onChangeName: (button: HTMLElement) => void
  onTakeBack: (id: number) => void
}

export function QueueList(props: Props) {
  const { queue, words, name, taps, onChangeName, onTakeBack } = props
  return (
    <>
      {name && (
        <Item size="xs">
          <ItemContent className="min-w-0 basis-32">
            <ItemDescription className="line-clamp-none wrap-anywhere">
              {words.name.singAs} {name}
            </ItemDescription>
          </ItemContent>
          <Button
            variant="outline"
            size="lg"
            onClick={(event) => onChangeName(event.currentTarget)}
          >
            {words.name.change}
          </Button>
        </Item>
      )}
      {!queue ? (
        <Loading words={words} />
      ) : !queue.on && queue.waiting.length === 0 ? (
        <Nothing {...words.emptyQueue} />
      ) : (
        <ItemGroup>
          {queue.on && (
            <Row place={queue.on} words={words}>
              <Badge variant="outline">{words.onStage}</Badge>
            </Row>
          )}
          {queue.waiting.map((place, index) => (
            <Row
              key={place.id}
              place={place}
              number={index + 1}
              words={words}
              isLeaving={taps.some(
                (tap) => tap.kind === "takeBack" && tap.id === place.id
              )}
              onTakeBack={onTakeBack}
            />
          ))}
        </ItemGroup>
      )}
    </>
  )
}

type RowProps = {
  place: Place
  number?: number
  words: Words
  /** Somebody tapped to take it back. */
  isLeaving?: boolean
  onTakeBack?: (id: number) => void
  children?: React.ReactNode
}

function Row(props: RowProps) {
  const { place, number, words, isLeaving, onTakeBack, children } = props
  return (
    <Item role="listitem" size="xs">
      {number !== undefined && (
        <ItemMedia>
          <span className="sr-only">{words.place(number)}</span>
          <span aria-hidden>{number}</span>
        </ItemMedia>
      )}
      <ItemContent className="min-w-0 basis-32">
        {children}
        {place.singer && (
          <ItemTitle className="line-clamp-none wrap-anywhere text-primary">
            {place.singer}
          </ItemTitle>
        )}
        <ItemTitle className="line-clamp-none wrap-anywhere">
          {place.title}
        </ItemTitle>
        {place.artist && (
          <ItemDescription className="wrap-anywhere">
            {place.artist}
          </ItemDescription>
        )}
      </ItemContent>
      {place.mine && onTakeBack && (
        <ItemActions>
          <Button
            variant="outline"
            size="lg"
            disabled={isLeaving}
            aria-label={words.takeBackSong(place.title)}
            onClick={() => onTakeBack(place.id)}
          >
            {words.takeBack}
          </Button>
        </ItemActions>
      )}
    </Item>
  )
}
