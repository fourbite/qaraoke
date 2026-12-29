import { Plus } from "lucide-react"
import { Badge } from "@/components/ui/badge"
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
} from "@/components/ui/empty"
import {
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemTitle,
} from "@/components/ui/item"
import { Spinner } from "@/components/ui/spinner"
import type { State } from "@/party"
import type { Song } from "@/server"
import { placeOf } from "@/turn"
import type { Words } from "@/words"

/** The server gives no more than this at once. */
const most = 50

type Props = {
  state: State
  words: Words
  onAdd: (song: Song, row: HTMLElement) => void
}

export function SongList({ state, words, onAdd }: Props) {
  const { songs, searched } = state
  if (!songs) return <Loading words={words} />
  if (songs.length === 0) {
    return <Nothing {...(searched === "" ? words.noSongs : words.notFound)} />
  }
  return (
    <>
      <ItemGroup>
        {songs.map((song) => (
          <div role="listitem" key={song.song}>
            <SongRow song={song} state={state} words={words} onAdd={onAdd} />
          </div>
        ))}
      </ItemGroup>
      {songs.length >= most && (
        <Empty className="p-4">
          <EmptyDescription>{words.moreSongs(songs.length)}</EmptyDescription>
        </Empty>
      )}
    </>
  )
}

/** The place of a song that was added here, while it has one. */
function placeOfSong({ added, queue }: State, song: number) {
  const id = added.get(song)
  return id !== undefined && queue ? placeOf(queue, id) : undefined
}

/** The whole row is the button. A song that waits already cannot be added again by a second tap. */
function SongRow({ song, state, words, onAdd }: Props & { song: Song }) {
  const place = placeOfSong(state, song.song)
  const isAdding = state.taps.some(
    (tap) => tap.kind === "add" && tap.song === song.song
  )
  const canAdd = place === undefined && !isAdding
  return (
    <Item asChild size="xs" className="flex-nowrap">
      <button
        type="button"
        aria-disabled={!canAdd}
        onClick={(event) => canAdd && onAdd(song, event.currentTarget)}
      >
        <ItemContent className="min-w-0">
          <ItemTitle className="line-clamp-none text-left wrap-anywhere">
            {song.title}
          </ItemTitle>
          {song.artist && (
            <ItemDescription className="wrap-anywhere">
              {song.artist}
            </ItemDescription>
          )}
        </ItemContent>
        <ItemActions>
          {isAdding ? (
            <Spinner aria-label={words.adding} />
          ) : place === undefined ? (
            <Plus role="img" aria-label={words.add} />
          ) : (
            <Badge>{place === 0 ? words.onStage : words.place(place)}</Badge>
          )}
        </ItemActions>
      </button>
    </Item>
  )
}

export function Loading({ words }: { words: Words }) {
  return (
    <div className="flex justify-center p-8">
      <Spinner aria-label={words.loading} />
    </div>
  )
}

export function Nothing({ title, text }: { title: string; text: string }) {
  return (
    <Empty className="p-4">
      <EmptyHeader>
        <EmptyTitle>{title}</EmptyTitle>
        <EmptyDescription>{text}</EmptyDescription>
      </EmptyHeader>
    </Empty>
  )
}
