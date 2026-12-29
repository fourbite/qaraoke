import { useEffect, useRef, useState, useSyncExternalStore } from "react"
import type { ReactNode } from "react"
import { NameDrawer } from "@/components/name-drawer"
import { QueueList } from "@/components/queue-list"
import { SongList } from "@/components/song-list"
import { StatusBar } from "@/components/status-bar"
import { Input } from "@/components/ui/input"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { keepName, keptName } from "@/kept"
import type { Party } from "@/party"
import type { Song } from "@/server"
import type { Words } from "@/words"

export function App({ party, words }: { party: Party; words: Words }) {
  const state = useSyncExternalStore(party.subscribe, () => party.state)
  const [view, setView] = useState("songs")
  const { name, asking, opener, setAsking, add, takeName } = useGuest(party)
  const queueView = useRef<HTMLDivElement>(null)

  useShown(party)

  const waiting = state.queue?.waiting.length ?? 0
  return (
    <Tabs
      value={view}
      onValueChange={setView}
      className="mx-auto min-h-screen max-w-xl"
    >
      <Header>
        <h1 className="sr-only">{words.title}</h1>
        <Input
          type="search"
          enterKeyHint="search"
          autoComplete="off"
          autoCorrect="off"
          maxLength={100}
          aria-label={words.search}
          placeholder={words.search}
          onChange={(event) => {
            setView("songs")
            party.type(event.target.value)
          }}
        />
        <TabsList className="w-full">
          <TabsTrigger value="songs">{words.songs}</TabsTrigger>
          <TabsTrigger value="queue">
            {waiting > 0 ? `${words.queue} ${waiting}` : words.queue}
          </TabsTrigger>
        </TabsList>
      </Header>
      <main className="flex-1 px-2">
        <TabsContent value="songs">
          <SongList state={state} words={words} onAdd={add} />
        </TabsContent>
        <TabsContent value="queue" ref={queueView}>
          <QueueList
            queue={state.queue}
            words={words}
            name={name}
            taps={state.taps}
            onChangeName={(button) => setAsking({ opener: button })}
            onTakeBack={(id) => {
              // Its button goes away, and somebody who listens to the page would be lost.
              queueView.current?.focus()
              party.takeBack(id)
            }}
          />
        </TabsContent>
      </main>
      <StatusBar state={state} words={words} />
      <NameDrawer
        isOpen={asking !== undefined}
        name={name}
        song={asking?.song}
        words={words}
        opener={opener}
        onClose={() => setAsking(undefined)}
        onName={takeName}
      />
    </Tabs>
  )
}

/** What has the focus again after the drawer, and the song that waits for the name. */
type Asking = { opener: HTMLElement; song?: Song }

/** The name of the guest, and the songs they add with it. */
function useGuest(party: Party) {
  const [name, setName] = useState(keptName)
  /** The drawer for the name, and the song that waits for it. */
  const [asking, setAsking] = useState<Asking>()
  /** Still there while the drawer closes. */
  const opener = useRef<HTMLElement>(null)
  if (asking) opener.current = asking.opener

  function add(song: Song, row: HTMLElement) {
    // The keyboard covers the line that says when it is their turn.
    if (document.activeElement instanceof HTMLInputElement) {
      document.activeElement.blur()
    }
    if (name) party.add(song.song, name)
    else setAsking({ song, opener: row })
  }

  function takeName(newName: string) {
    keepName(newName)
    setName(newName)
    setAsking(undefined)
    party.rename()
    if (asking?.song) party.add(asking.song.song, newName)
  }

  return { name, asking, opener, setAsking, add, takeName }
}

/** Tells the party whether somebody sees the page. */
function useShown(party: Party) {
  useEffect(() => {
    const show = () => party.show(document.visibilityState === "visible")
    show()
    document.addEventListener("visibilitychange", show)
    return () => {
      document.removeEventListener("visibilitychange", show)
      party.show(false)
    }
  }, [party])
}

/** On a low screen it would leave no room for the songs, so there it goes away with them. */
function Header({ children }: { children: ReactNode }) {
  return (
    <header className="top-0 z-10 flex flex-col gap-3 bg-background p-4 pb-2 tall:sticky">
      {children}
    </header>
  )
}
