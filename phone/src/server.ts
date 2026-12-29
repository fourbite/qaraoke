/** What the page knows of the server. `docs/remote.md` has all of it. */

export type Song = { song: number; title: string; artist: string | null }

export type Place = {
  id: number
  title: string
  artist: string | null
  singer: string | null
  mine: boolean
}

export type Queue = { on: Place | null; waiting: Array<Place> }

/** Why there is no good answer. All but `away` are words of the server. */
export type Reason =
  "away" | "broken" | "not found" | "songs" | "often" | "phones" | "busy"

export class Refused extends Error {
  reason: Reason

  constructor(reason: Reason) {
    super(reason)
    this.reason = reason
  }
}

export type Server = {
  search: (text: string, signal: AbortSignal) => Promise<Array<Song>>
  queue: (signal: AbortSignal) => Promise<Queue>
  add: (song: number, singer: string) => Promise<Queue>
  takeBack: (id: number) => Promise<Queue>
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
  }
}

type Answer = { ok: true; body: unknown } | { ok: false; reason: Reason }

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
      : { ok: false, reason: body.error as Reason }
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
