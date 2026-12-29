import { afterEach, beforeEach, describe, expect, test, vi } from "vitest"
import { Party } from "@/party"
import { Refused } from "@/server"
import type { Place, Queue, Reason, Server, Song } from "@/server"

const song = (number: number): Song => ({
  song: number,
  title: `Song ${number}`,
  artist: null,
})

const place = (id: number, mine = false): Place => ({
  id,
  title: `Song ${id}`,
  artist: null,
  singer: null,
  mine,
})

const later = (time: number) => vi.advanceTimersByTimeAsync(time)

/** A server that answers at once, or never, or not as hoped. */
function makeServer() {
  const it = {
    queue: { on: null, waiting: [] } as Queue,
    refusal: undefined as Reason | undefined,
    /** The answer to a change gets lost, and the change is made. */
    isLost: false,
    asked: [] as Array<string>,
    /** Requests wait here while `isHeld`. */
    isHeld: false,
    held: [] as Array<() => void>,
  }
  const answer = async <T>(what: string, body: () => T): Promise<T> => {
    it.asked.push(what)
    const { refusal } = it
    const made = refusal ? undefined : body()
    if (it.isHeld) await new Promise<void>((go) => it.held.push(go))
    if (refusal) throw new Refused(refusal)
    return made as T
  }
  const server: Server = {
    search: (text) => answer(`search ${text}`, () => [song(1)]),
    queue: () => answer("queue", () => it.queue),
    add: async (number, singer) => {
      const queue = await answer(`add ${number} ${singer}`, () => {
        const waiting = [...it.queue.waiting, place(100 + number, true)]
        return (it.queue = { ...it.queue, waiting })
      })
      if (it.isLost) throw new Refused("away")
      return queue
    },
    takeBack: (id) =>
      answer(`take back ${id}`, () => {
        const waiting = it.queue.waiting.filter((one) => one.id !== id)
        return (it.queue = { ...it.queue, waiting })
      }),
  }
  return { it, server }
}

function open(queue?: Queue) {
  const { it, server } = makeServer()
  if (queue) it.queue = queue
  const party = new Party(server)
  party.show(true)
  return { it, party }
}

beforeEach(() => void vi.useFakeTimers())
afterEach(() => void vi.useRealTimers())

describe("looking", () => {
  test("shows songs and the queue, and goes on while somebody sees it", async () => {
    const { it, party } = open()
    await later(0)
    expect(it.asked).toEqual(["queue", "search "])
    expect(party.state.songs).toEqual([song(1)])
    it.queue = { on: place(1), waiting: [] }
    await later(3000)
    expect(party.state.queue).toEqual(it.queue)
    expect(it.asked).toEqual(["queue", "search ", "queue"])
    party.show(false)
    await later(60_000)
    expect(it.asked).toHaveLength(3)
    party.show(true)
    expect(it.asked).toHaveLength(4)
  })

  test("says that the computer is away until it is back", async () => {
    const { it, party } = open()
    await later(0)
    for (const reason of ["away", "busy"] as const) {
      it.refusal = reason
      await later(3000)
      expect(party.state.trouble).toBe("away")
      it.refusal = undefined
      await later(3000)
      expect(party.state.trouble).toBeUndefined()
    }
    it.refusal = "phones"
    await later(3000)
    expect(party.state.trouble).toBe("phones")
    // Asked too often: what is there is still right.
    it.refusal = undefined
    await later(3000)
    it.refusal = "often"
    await later(3000)
    expect(party.state.trouble).toBeUndefined()
  })

  test("a code is only over when it is unknown twice in a row", async () => {
    const { it, party } = open()
    await later(0)
    for (const round of [1, 2]) {
      it.refusal = "not found"
      await later(3000)
      expect(party.state.trouble, `round ${round}`).toBeUndefined()
      it.refusal = undefined
      await later(3000)
    }
    it.refusal = "not found"
    await later(6000)
    expect(party.state.trouble).toBe("ended")
    it.refusal = undefined
    await later(3000)
    expect(party.state.trouble).toBeUndefined()
  })
})

describe("searching", () => {
  test("waits for the end of a word, and shows only the last answer", async () => {
    const { it, party } = open()
    await later(0)
    it.asked = []
    party.type("a")
    await later(299)
    party.type("ab ")
    await later(299)
    expect(it.asked).toEqual([])
    it.isHeld = true
    await later(1)
    party.type("abc")
    await later(300)
    expect(it.asked).toEqual(["search ab", "search abc"])
    it.held[1]()
    await later(0)
    expect(party.state.searched).toBe("abc")
    it.held[0]()
    await later(0)
    expect(party.state.searched).toBe("abc")
  })

  test("searches again when the computer is back", async () => {
    const { it, party } = open()
    await later(0)
    it.refusal = "away"
    party.type("a")
    await later(3000)
    expect(party.state.searched).toBe("")
    it.refusal = undefined
    await later(3000)
    expect(party.state.searched).toBe("a")
    it.asked = []
    await later(3000)
    expect(it.asked).toEqual(["queue"])
  })
})

describe("adding", () => {
  test("shows the place at once, and asks once for two taps", async () => {
    const waiting = [place(2), place(3, true)]
    const { it, party } = open({ on: place(1), waiting })
    await later(0)
    it.isHeld = true
    void party.add(7, "Aek")
    void party.add(8, "Aek")
    expect(party.state.adding).toBe(7)
    // Nothing else is on its way that could bring an older queue.
    await later(5000)
    party.show(true)
    expect(it.asked).toEqual(["queue", "search ", "add 7 Aek"])
    it.isHeld = false
    it.held.forEach((go) => go())
    await later(0)
    expect(party.state.adding).toBeUndefined()
    expect(party.state.added).toEqual(new Map([[7, 107]]))
    expect(party.state.queue?.waiting).toHaveLength(3)
    await later(3000)
    expect(it.asked.at(-1)).toBe("queue")
  })

  test("a look from before does not hide the new song", async () => {
    const { it, party } = open()
    await later(0)
    it.isHeld = true
    await later(3000)
    it.isHeld = false
    void party.add(7, "Aek")
    await later(0)
    it.held.forEach((go) => go())
    await later(0)
    expect(party.state.queue?.waiting).toHaveLength(1)
  })

  test("says why not", async () => {
    const { it, party } = open()
    await later(0)
    for (const [reason, notice] of [
      ["songs", "songs"],
      ["often", "often"],
      ["busy", "notAdded"],
      ["not found", "gone"],
      ["broken", "name"],
    ] as const) {
      it.refusal = reason
      const adding = party.add(7, "Aek")
      it.refusal = undefined
      await adding
      await later(0)
      expect(party.state.notice).toBe(notice)
      expect(party.state.trouble).toBeUndefined()
      expect(party.state.adding).toBeUndefined()
    }
    // A list with a song that is gone is an old one.
    expect(it.asked.filter((what) => what === "search ")).toHaveLength(2)
    party.type("a")
    expect(party.state.notice).toBeUndefined()
  })

  test("a lost answer is not a lost song", async () => {
    const { it, party } = open()
    await later(0)
    it.isLost = true
    await party.add(7, "Aek")
    await later(0)
    expect(it.asked.filter((what) => what.startsWith("add"))).toHaveLength(1)
    expect(party.state.added.get(7)).toBe(107)
    expect(party.state.notice).toBeUndefined()
  })

  test("a song that never arrived can be tapped again", async () => {
    const { it, party } = open()
    await later(0)
    it.refusal = "away"
    await party.add(7, "Aek")
    expect(party.state.trouble).toBe("away")
    expect(party.state.notice).toBeUndefined()
    // Not while the computer is away.
    await party.add(8, "Aek")
    expect(it.asked).not.toContain("add 8 Aek")
    it.refusal = undefined
    await later(3000)
    expect(party.state.notice).toBe("notAdded")
    await party.add(7, "Aek")
    expect(party.state.added.get(7)).toBe(107)
    expect(party.state.notice).toBeUndefined()
  })
})

test("a song is taken back, or the queue shows why not", async () => {
  const { it, party } = open({ on: null, waiting: [place(3, true)] })
  await later(0)
  await party.takeBack(3)
  expect(party.state.queue?.waiting).toEqual([])
  it.queue = { on: place(4, true), waiting: [] }
  it.refusal = "not found"
  const taking = party.takeBack(4)
  it.refusal = undefined
  await taking
  await later(0)
  expect(party.state.queue).toEqual(it.queue)
  expect(party.state.notice).toBeUndefined()
})
