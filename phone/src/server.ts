/** What the page knows of the server. `docs/remote.md` has all of it. */
import type { Language } from "@/words"

export type Song = { song: number; title: string; artist: string | null }

export type Place = {
  id: number
  title: string
  artist: string | null
  singer: string | null
  mine: boolean
}

/** Buttons and a line to write in, of a plugin on the computer. */
export type Panel = {
  id: number
  name: Record<Language, string>
  buttons: Array<string>
  write: boolean
}

export type Queue = {
  on: Place | null
  waiting: Array<Place>
  /** Only there when a plugin wants something. */
  panels?: Array<Panel>
}

/** What a guest sends to a panel: the name of a button, or a text. */
export type Message = { to: number; name: string } & (
  { button: string } | { text: string }
)

/** Why there is no good answer. All but `away` are words of the server. */
export type Reason =
  | "away"
  | "broken"
  | "not found"
  | "songs"
  | "often"
  | "wait"
  | "phones"
  | "busy"

export class Refused extends Error {
  reason: Reason
  /** After `wait`: when to try again. */
  seconds: number

  constructor(reason: Reason, seconds = 0) {
    super(reason)
    this.reason = reason
    this.seconds = seconds
  }
}

export type Server = {
  search: (text: string, signal: AbortSignal) => Promise<Array<Song>>
  queue: (signal: AbortSignal) => Promise<Queue>
  add: (song: number, singer: string) => Promise<Queue>
  takeBack: (id: number) => Promise<Queue>
  send: (message: Message) => Promise<void>
}

/** The app has 3 seconds for an answer. A computer that sleeps never gives one. */
const patience = 6000

/** `often` changed nothing, so the same request may go again. */
const tries = 5
const pause = 1000

export function connect(key: string): Server {
  async function ask<TAnswer>(
    path: string,
    init: RequestInit = {}
  ): Promise<TAnswer> {
    for (let left = tries - 1; ; left--) {
      const answer = await askOnce(path, key, init)
      if (answer.ok) return answer.body as TAnswer
      if (answer.reason !== "often" || left === 0) {
        throw new Refused(answer.reason)
      }
      // Not all phones at the same moment.
      await wait(pause * (1 + Math.random()))
      if (init.signal?.aborted) throw new Refused("away")
    }
  }

  return {
    search: async (text, signal) => {
      const path = `songs?search=${encodeURIComponent(text)}`
      return (await ask<{ songs: Array<Song> }>(path, { signal })).songs
    },
    queue: (signal) => ask("queue", { signal }),
    add: (song, singer) =>
      ask("queue", { method: "POST", body: JSON.stringify({ song, singer }) }),
    takeBack: (id) => ask(`queue/${id}`, { method: "DELETE" }),
    // Once: a moment later, it could be the answer to another question.
    send: async (message) => {
      const body = JSON.stringify(message)
      const answer = await askOnce("messages", key, { method: "POST", body })
      if (!answer.ok) throw new Refused(answer.reason, answer.seconds)
    },
  }
}

type Answer =
  { ok: true; body: unknown } | { ok: false; reason: Reason; seconds?: number }

async function askOnce(
  path: string,
  key: string,
  init: RequestInit
): Promise<Answer> {
  // Browsers of 2020 cannot put two signals together, or make one from a time.
  const control = new AbortController()
  const abort = () => control.abort()
  const timer = setTimeout(abort, patience)
  init.signal?.addEventListener("abort", abort)
  if (init.signal?.aborted) abort()
  try {
    const response = await fetch(`api/${path}`, {
      ...init,
      signal: control.signal,
      headers: { "Qaraoke-Phone": key },
    })
    const body = await response.json()
    return response.ok
      ? { ok: true, body }
      : { ok: false, reason: body.error as Reason, seconds: body.seconds }
  } catch {
    // No answer, half of one, or one from something else at this address.
    return { ok: false, reason: "away" }
  } finally {
    clearTimeout(timer)
    init.signal?.removeEventListener("abort", abort)
  }
}

function wait(time: number) {
  return new Promise((done) => setTimeout(done, time))
}
