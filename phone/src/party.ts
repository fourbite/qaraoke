import { Refused } from "@/server"
import type { Queue, Reason, Server, Song } from "@/server"
import type { Words } from "@/words"

export type State = {
  /** `undefined` until the first answer. */
  songs?: Array<Song>
  /** What the songs were searched with. */
  searched?: string
  queue?: Queue
  /** Nothing works just now. */
  trouble?: keyof Words["trouble"]
  /** Why the last song was not added. */
  notice?: keyof Words["notice"]
  /** The song that is on its way into the queue. */
  adding?: number
  /** The places in the queue of the songs that were added here, by the number of the song. */
  added: ReadonlyMap<number, number>
}

const lookPause = 3000
const typingPause = 300

const notices: Partial<Record<Reason, State["notice"]>> = {
  broken: "name",
  busy: "notAdded",
  "not found": "gone",
  often: "often",
  songs: "songs",
}

/** The party as this phone knows it. It goes on asking for as long as the page shows. */
export class Party {
  state: State = { added: new Map() }
  private server: Server
  private listeners = new Set<() => void>()
  private text = ""
  private isShown = false
  private isChanging = false
  /** How often in a row the code was not known. */
  private unknown = 0
  /** A song that was sent, and the places that were there before it. */
  private sent?: { song: number; before: Set<number> }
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

  async add(song: number, singer: string) {
    if (this.isChanging || this.state.trouble) return
    this.sent = { song, before: new Set(this.ownPlaces(this.state.queue)) }
    this.set({ adding: song })
    const reason = await this.change(() => this.server.add(song, singer))
    // Without an answer, the next look at the queue says whether the song is there.
    if (reason && reason !== "away") {
      this.sent = undefined
      this.set({ notice: notices[reason] })
    }
    if (reason === "not found") this.set({ searched: undefined })
    this.set({ adding: undefined })
  }

  /** When it is on the stage already or gone, the next look shows that. */
  async takeBack(id: number) {
    if (!this.isChanging) await this.change(() => this.server.takeBack(id))
  }

  /** Nobody looks at the queue in the meantime: that could bring an older one. */
  private async change(ask: () => Promise<Queue>): Promise<Reason | undefined> {
    this.isChanging = true
    this.stopLooking()
    this.set({ notice: undefined })
    try {
      this.take(await ask())
      this.lookLater()
      return undefined
    } catch (error) {
      const reason = reasonOf(error)
      if (reason === "away" || reason === "phones") {
        this.set({ trouble: reason })
      }
      return reason
    } finally {
      this.isChanging = false
      if (!this.nextLook) this.show(this.isShown)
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
    this.lookLater()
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
    if (!this.sent) return
    const { song, before } = this.sent
    this.sent = undefined
    const place = this.ownPlaces(queue).find((id) => !before.has(id))
    if (place === undefined) {
      this.set({ notice: "notAdded" })
    } else {
      this.set({ added: new Map(this.state.added).set(song, place) })
    }
  }

  private stumble(reason: Reason) {
    // A request that was cut off on its way gets the same answer as a wrong code.
    this.unknown = reason === "not found" ? this.unknown + 1 : 0
    if (reason === "phones") this.set({ trouble: "phones" })
    else if (this.unknown > 1) this.set({ trouble: "ended" })
    else if (reason === "away" || reason === "busy") {
      this.set({ trouble: "away" })
    }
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

function reasonOf(error: unknown): Reason {
  if (error instanceof Refused) return error.reason
  throw error
}
