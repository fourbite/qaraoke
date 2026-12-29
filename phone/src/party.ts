import { Refused } from "@/server"
import type { Queue, Reason, Server, Song } from "@/server"
import type { Words } from "@/words"

/** Something that a guest wants from the queue. */
export type Tap =
  | { kind: "add"; song: number; singer: string }
  | { kind: "takeBack"; id: number }

type Notice = keyof Words["notice"]

export type State = {
  /** `undefined` until the first answer. */
  songs?: Array<Song>
  /** What the songs were searched with. */
  searched?: string
  queue?: Queue
  /** Nothing works just now. */
  trouble?: keyof Words["trouble"]
  /** What became of a tap that did not work. */
  notice?: Notice
  /** All that nobody knows the end of yet. Only the first one is ever on its way. */
  taps: ReadonlyArray<Tap>
  /** The places in the queue of the songs that were added here, by the number of the song. */
  added: ReadonlyMap<number, number>
}

const lookPause = 3000
const typingPause = 300

/** The refusals after which nothing has changed. After all others, only the queue knows. */
const notices: Partial<Record<Reason, Notice>> = {
  broken: "name",
  "not found": "gone",
  often: "often",
  songs: "songs",
}

/** The party as this phone knows it. It goes on asking for as long as the page shows. */
export class Party {
  state: State = { taps: [], added: new Map() }
  private server: Server
  private listeners = new Set<() => void>()
  private text = ""
  private isShown = false
  private isChanging = false
  /** How often in a row the code was not known. */
  private unknown = 0
  /** The first tap was sent, and these places were there before it. */
  private before?: Set<number>
  private isNoticeTrue: (queue: Queue) => boolean = () => true
  private typing?: ReturnType<typeof setTimeout>
  private nextLook?: ReturnType<typeof setTimeout>
  private search?: AbortController
  private look?: AbortController

  constructor(server: Server) {
    this.server = server
  }

  subscribe = (listener: () => void) => {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }

  /** A page that nobody sees asks for nothing. */
  show(isShown: boolean) {
    this.isShown = isShown
    this.stopLooking()
    if (isShown && !this.isChanging) void this.lookNow()
  }

  type(text: string) {
    this.text = text.trim()
    this.set({ notice: undefined })
    clearTimeout(this.typing)
    this.typing = setTimeout(() => void this.searchNow(), typingPause)
  }

  add(song: number, singer: string) {
    this.tap({ kind: "add", song, singer })
  }

  takeBack(id: number) {
    this.tap({ kind: "takeBack", id })
  }

  /** The guest has a new name, so nothing is wrong with it yet. */
  rename() {
    if (this.state.notice === "name") this.set({ notice: undefined })
  }

  private tap(tap: Tap) {
    const { taps, trouble } = this.state
    if (trouble === "ended" || taps.some((one) => isSame(one, tap))) return
    this.set({ notice: undefined, taps: [...taps, tap] })
    if (this.isReady()) void this.change()
  }

  /** One change at a time, and none before it is known what became of the last one. */
  private isReady() {
    const { queue, taps, trouble } = this.state
    return taps.length > 0 && queue && !trouble && !this.before
  }

  /** Nobody looks at the queue in the meantime: that could bring an older one. */
  private async change() {
    const [tap] = this.state.taps
    this.before = new Set(this.ownPlaces(this.state.queue))
    this.isChanging = true
    this.stopLooking()
    try {
      const queue = await (tap.kind === "add"
        ? this.server.add(tap.song, tap.singer)
        : this.server.takeBack(tap.id))
      this.isChanging = false
      this.take(queue)
      this.goOn()
    } catch (error) {
      this.isChanging = false
      this.refuse(tap, reasonOf(error))
      this.show(this.isShown)
    }
  }

  private refuse(tap: Tap, reason: Reason) {
    // A place that is not found can be on the stage by now, which the queue shows.
    const notice =
      tap.kind === "takeBack" && reason === "not found"
        ? undefined
        : notices[reason]
    if (notice) {
      this.settle()
      if (tap.kind === "takeBack") this.say(notice, (now) => waits(now, tap.id))
      else this.say(notice, reason === "songs" ? untilOneLeaves() : undefined)
      if (notice === "gone") this.set({ searched: undefined })
    } else if (reason !== "not found") {
      this.set({ trouble: reason === "phones" ? "phones" : "away" })
    }
  }

  private async lookNow() {
    const look = (this.look = new AbortController())
    try {
      const queue = await this.server.queue(look.signal)
      if (look.signal.aborted) return
      this.take(queue)
      const isOld = this.state.searched !== this.text
      if (isOld && !this.search) void this.searchNow()
    } catch (error) {
      if (look.signal.aborted) return
      this.stumble(reasonOf(error))
    }
    this.goOn()
  }

  private goOn() {
    if (this.isReady()) void this.change()
    else this.lookLater()
  }

  private lookLater() {
    clearTimeout(this.nextLook)
    if (!this.isShown) return
    this.nextLook = setTimeout(() => void this.lookNow(), lookPause)
  }

  private stopLooking() {
    clearTimeout(this.nextLook)
    this.nextLook = undefined
    this.look?.abort()
  }

  private async searchNow() {
    clearTimeout(this.typing)
    this.search?.abort()
    const search = (this.search = new AbortController())
    const text = this.text
    try {
      const songs = await this.server.search(text, search.signal)
      if (!search.signal.aborted) this.set({ songs, searched: text })
    } catch {
      // The next look says what is wrong, or searches again.
    }
    if (this.search === search) this.search = undefined
  }

  private take(queue: Queue) {
    this.unknown = 0
    this.set({ queue, trouble: undefined })
    if (!this.isNoticeTrue(queue)) this.say(undefined)
    if (this.before) this.decide(this.state.taps[0], this.before, queue)
  }

  /** What became of a tap that was sent: the queue has it, or it did not work. */
  private decide(tap: Tap, before: Set<number>, queue: Queue) {
    this.settle()
    if (tap.kind === "takeBack") {
      const isThere = (now: Queue) => waits(now, tap.id)
      if (isThere(queue)) this.say("notTakenBack", isThere)
      return
    }
    const place = this.ownPlaces(queue).find((id) => !before.has(id))
    if (place === undefined) this.say("notAdded")
    else this.set({ added: new Map(this.state.added).set(tap.song, place) })
  }

  /** The first tap has an end. */
  private settle() {
    this.before = undefined
    this.set({ taps: this.state.taps.slice(1) })
  }

  private say(
    notice: Notice | undefined,
    isTrue: (queue: Queue) => boolean = () => true
  ) {
    this.isNoticeTrue = isTrue
    this.set({ notice })
  }

  private stumble(reason: Reason) {
    // A request that was cut off on its way gets the same answer as a wrong code.
    this.unknown = reason === "not found" ? this.unknown + 1 : 0
    if (reason === "phones") this.set({ trouble: "phones" })
    else if (this.unknown > 1) this.end()
    else if (reason === "away" || reason === "busy") {
      this.set({ trouble: "away" })
    }
  }

  /** Nothing waits for a link that is over. */
  private end() {
    this.set({ trouble: "ended" })
    if (this.state.taps.length === 0) return
    this.before = undefined
    this.set({ taps: [] })
    this.say("notAdded")
  }

  private ownPlaces(queue?: Queue): Array<number> {
    const places = queue ? [queue.on, ...queue.waiting] : []
    return places.flatMap((place) => (place?.mine ? [place.id] : []))
  }

  private set(change: Partial<State>) {
    this.state = { ...this.state, ...change }
    this.listeners.forEach((listener) => listener())
  }
}

function isSame(one: Tap, other: Tap) {
  return one.kind === "add"
    ? other.kind === "add" && one.song === other.song
    : other.kind === "takeBack" && one.id === other.id
}

function waits(queue: Queue, id: number) {
  return queue.waiting.some((place) => place.id === id)
}

/** Phones behind one router share a limit, so the page cannot count to it. But then there is room for one more. */
function untilOneLeaves() {
  let there: Array<number> | undefined
  return (queue: Queue) => {
    there ??= queue.waiting.map(({ id }) => id)
    return there.every((id) => waits(queue, id))
  }
}

function reasonOf(error: unknown): Reason {
  if (error instanceof Refused) return error.reason
  throw error
}
