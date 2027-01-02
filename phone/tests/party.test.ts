import { afterEach, beforeEach, describe, expect, test, vi } from "vitest"
import { Party } from "@/party"
import { Refused } from "@/server"
import type { Panel, Place, Queue, Reason, Server, Song } from "@/server"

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
    /** The answer to a change, which is made all the same. */
    lost: undefined as Reason | undefined,
    asked: [] as Array<string>,
    /** Requests wait here while `isHeld`. */
    isHeld: false,
    held: [] as Array<() => void>,
    /** The answer to a message. */
    unsent: undefined as Refused | undefined,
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
      if (it.lost) throw new Refused(it.lost)
      return queue
    },
    takeBack: async (id) => {
      const queue = await answer(`take back ${id}`, () => {
        const waiting = it.queue.waiting.filter((one) => one.id !== id)
        return (it.queue = { ...it.queue, waiting })
      })
      if (it.lost) throw new Refused(it.lost)
      return queue
    },
    send: async (message) => {
      await answer(`send ${JSON.stringify(message)}`, () => {})
      if (it.unsent) throw it.unsent
    },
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

/** What was asked, without looks at the queue and searches. */
const changes = (asked: Array<string>) =>
  asked.filter((what) => /^(add|take back) /.test(what))

const adding = (party: Party) =>
  party.state.taps.flatMap((tap) => (tap.kind === "add" ? [tap.song] : []))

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
    expect(party.state.notice).toBeUndefined()
    it.refusal = "away"
    await later(3000)
    it.refusal = "not found"
    await later(3000)
    expect(party.state.trouble).toBe("away")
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
    party.add(7, "Aek")
    party.add(7, "Aek")
    expect(adding(party)).toEqual([7])
    // Nothing else is on its way that could bring an older queue.
    await later(5000)
    party.show(true)
    expect(it.asked).toEqual(["queue", "search ", "add 7 Aek"])
    it.isHeld = false
    it.held.forEach((go) => go())
    await later(0)
    expect(adding(party)).toEqual([])
    expect(party.state.added).toEqual(new Map([[7, 107]]))
    expect(party.state.queue?.waiting).toHaveLength(3)
    // That took longer than the pause, so the next look goes out at once.
    expect(it.asked.slice(3)).toEqual(["queue"])
    await later(2999)
    expect(it.asked).toHaveLength(4)
  })

  test("a tap before the first look waits for it", async () => {
    const { it, party } = open({ on: null, waiting: [place(3, true)] })
    party.add(7, "Aek")
    await later(0)
    expect(changes(it.asked)).toEqual(["add 7 Aek"])
    expect(party.state.added).toEqual(new Map([[7, 107]]))
  })

  test("a look from before does not hide the new song", async () => {
    const { it, party } = open()
    await later(0)
    it.isHeld = true
    await later(3000)
    it.isHeld = false
    party.add(7, "Aek")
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
      ["not found", "gone"],
      ["broken", "name"],
    ] as const) {
      it.refusal = reason
      party.add(7, "Aek")
      it.refusal = undefined
      await later(0)
      expect(party.state.notice).toBe(notice)
      expect(party.state.trouble).toBeUndefined()
      expect(adding(party)).toEqual([])
    }
    // A list with a song that is gone is an old one.
    expect(it.asked.filter((what) => what === "search ")).toHaveLength(2)
    party.type("a")
    expect(party.state.notice).toBeUndefined()
  })

  test.each(["away", "busy"] as const)(
    "a song that is there after %s is not lost, and not added twice",
    async (reason) => {
      const { it, party } = open()
      await later(0)
      it.lost = reason
      party.add(7, "Aek")
      await later(0)
      expect(party.state.added.get(7)).toBe(107)
      expect(party.state.notice).toBeUndefined()
      expect(party.state.trouble).toBeUndefined()
      await later(10_000)
      expect(changes(it.asked)).toEqual(["add 7 Aek"])
    }
  )

  test("a song that never arrived can be tapped again", async () => {
    for (const reason of ["away", "busy", "phones"] as const) {
      const { it, party } = open()
      await later(0)
      it.refusal = reason
      party.add(7, "Aek")
      await later(0)
      // Nobody knows yet.
      expect(party.state.notice).toBeUndefined()
      expect(adding(party)).toEqual([7])
      it.refusal = undefined
      await later(3000)
      expect(party.state.notice).toBe("notAdded")
      expect(adding(party)).toEqual([])
      expect(changes(it.asked)).toHaveLength(1)
      party.add(7, "Aek")
      expect(party.state.notice).toBeUndefined()
      await later(0)
      expect(party.state.added.get(7)).toBe(107)
      party.show(false)
    }
  })
})

describe("no tap is lost", () => {
  test.each([
    ["away", "away"],
    ["busy", "away"],
    ["phones", "phones"],
    ["not found", undefined],
  ] as const)("after %s, the next look decides", async (reason, trouble) => {
    const { it, party } = open({ on: null, waiting: [place(3, true)] })
    await later(0)
    it.refusal = reason
    party.takeBack(3)
    it.refusal = undefined
    it.isHeld = true
    await later(0)
    expect(it.asked.at(-1)).toBe("queue")
    expect(party.state.trouble).toBe(trouble)
    expect(party.state.notice).toBeUndefined()
    expect(party.state.taps).toHaveLength(1)
  })

  test("two songs taken back one right after the other", async () => {
    const waiting = [place(3, true), place(4, true)]
    const { it, party } = open({ on: null, waiting })
    await later(0)
    party.takeBack(3)
    party.takeBack(4)
    await later(0)
    expect(party.state.queue?.waiting).toEqual([])
    // Somebody who comes back to the page sees the queue of now.
    party.show(false)
    party.show(true)
    expect(it.asked.at(-1)).toBe("queue")
  })

  test("a song tapped while another one is taken back", async () => {
    const { it, party } = open({ on: null, waiting: [place(3, true)] })
    await later(0)
    it.isHeld = true
    party.takeBack(3)
    party.takeBack(3)
    party.add(7, "Aek")
    party.add(8, "Aek")
    expect(adding(party)).toEqual([7, 8])
    expect(changes(it.asked)).toEqual(["take back 3"])
    it.isHeld = false
    it.held.forEach((go) => go())
    await later(0)
    expect(changes(it.asked)).toEqual(["take back 3", "add 7 Aek", "add 8 Aek"])
    expect(party.state.queue?.waiting.map(({ id }) => id)).toEqual([107, 108])
    expect(party.state.taps).toEqual([])
    // Nothing looked in between, and afterwards it goes on.
    expect(it.asked.at(-1)).toBe("add 8 Aek")
    await later(3000)
    expect(it.asked.at(-1)).toBe("queue")
  })

  test("songs tapped while the computer is away", async () => {
    const { it, party } = open()
    await later(0)
    it.refusal = "away"
    await later(3000)
    party.add(7, "Aek")
    party.add(8, "Aek")
    await later(3000)
    expect(changes(it.asked)).toEqual([])
    expect(adding(party)).toEqual([7, 8])
    it.refusal = undefined
    await later(3000)
    expect(party.state.added).toEqual(
      new Map([
        [7, 107],
        [8, 108],
      ])
    )
    expect(party.state.notice).toBeUndefined()
  })

  test("a song that was refused does not hide the others, nor they its line", async () => {
    const { it, party } = open()
    await later(0)
    it.isHeld = true
    it.refusal = "not found"
    party.add(7, "Aek")
    party.add(8, "Aek")
    it.refusal = undefined
    it.isHeld = false
    it.held.forEach((go) => go())
    await later(0)
    expect(party.state.added).toEqual(new Map([[8, 108]]))
    expect(party.state.notice).toBe("gone")
  })

  test("a song tapped before it is known what became of the last one", async () => {
    const { it, party } = open()
    await later(0)
    it.lost = "away"
    party.add(7, "Aek")
    it.isHeld = true
    it.held.forEach((go) => go())
    await later(0)
    it.held.forEach((go) => go())
    await later(0)
    // The look that says it is on its way.
    expect(it.asked.at(-1)).toBe("queue")
    it.lost = undefined
    party.add(8, "Aek")
    it.isHeld = false
    it.held.forEach((go) => go())
    await later(0)
    expect(changes(it.asked)).toEqual(["add 7 Aek", "add 8 Aek"])
    expect(party.state.added).toEqual(
      new Map([
        [7, 107],
        [8, 108],
      ])
    )
  })

  test("a page that nobody sees sends nothing until it looked again", async () => {
    const { it, party } = open()
    await later(0)
    it.refusal = "away"
    await later(3000)
    party.add(7, "Aek")
    party.show(false)
    it.refusal = undefined
    it.asked = []
    await later(60_000)
    expect(it.asked).toEqual([])
    party.show(true)
    await later(0)
    expect(it.asked).toEqual(["queue", "add 7 Aek"])
  })

  test("nothing waits for a link that is over", async () => {
    const { it, party } = open()
    await later(0)
    it.refusal = "away"
    // One that was sent, and one that waits for it.
    party.add(6, "Aek")
    await later(0)
    it.asked = []
    party.add(7, "Aek")
    it.refusal = "not found"
    await later(6000)
    expect(party.state.trouble).toBe("ended")
    party.add(8, "Aek")
    expect(party.state.taps).toEqual([])
    // It can still turn out that the link is good.
    it.refusal = undefined
    await later(3000)
    expect(party.state.notice).toBe("notAdded")
    expect(changes(it.asked)).toEqual([])
  })
})

describe("taking back", () => {
  test("a song goes, or the queue shows why not", async () => {
    const { it, party } = open({ on: null, waiting: [place(3, true)] })
    await later(0)
    party.takeBack(3)
    await later(0)
    expect(party.state.queue?.waiting).toEqual([])
    it.queue = { on: place(4, true), waiting: [] }
    it.refusal = "not found"
    party.takeBack(4)
    it.refusal = undefined
    await later(0)
    expect(party.state.queue).toEqual(it.queue)
    expect(party.state.notice).toBeUndefined()
    expect(party.state.taps).toEqual([])
  })

  test.each(["away", "busy", "phones", "not found"] as const)(
    "says after %s when the song still waits, for as long as it does",
    async (reason) => {
      const { it, party } = open({ on: null, waiting: [place(3, true)] })
      await later(0)
      it.refusal = reason
      party.takeBack(3)
      it.refusal = undefined
      await later(0)
      expect(party.state.notice).toBe("notTakenBack")
      expect(party.state.taps).toEqual([])
      await later(6000)
      expect(party.state.notice).toBe("notTakenBack")
      it.queue = { on: place(3, true), waiting: [] }
      await later(3000)
      expect(party.state.notice).toBeUndefined()
    }
  )

  test("a lost answer is not a lost tap", async () => {
    const { it, party } = open({ on: null, waiting: [place(3, true)] })
    await later(0)
    it.lost = "away"
    party.takeBack(3)
    await later(0)
    expect(party.state.queue?.waiting).toEqual([])
    expect(party.state.notice).toBeUndefined()
    expect(changes(it.asked)).toHaveLength(1)
  })

  test("says that it was too often", async () => {
    const { it, party } = open({ on: null, waiting: [place(3, true)] })
    await later(0)
    it.refusal = "often"
    party.takeBack(3)
    it.refusal = undefined
    await later(0)
    expect(party.state.notice).toBe("often")
    expect(party.state.taps).toEqual([])
    it.queue = { on: place(3, true), waiting: [] }
    await later(3000)
    expect(party.state.notice).toBeUndefined()
  })
})

describe("a red line goes away", () => {
  async function full() {
    const queue = { on: place(1), waiting: [2, 3, 4].map((id) => place(id)) }
    const { it, party } = open(queue)
    await later(0)
    it.refusal = "songs"
    party.add(7, "Aek")
    it.refusal = undefined
    return { it, party }
  }

  test("when a song that waited does not wait any more", async () => {
    const { it, party } = await full()
    await later(6000)
    expect(party.state.notice).toBe("songs")
    it.queue = { ...it.queue, waiting: [...it.queue.waiting, place(5)] }
    await later(3000)
    expect(party.state.notice).toBe("songs")
    const [on, ...waiting] = it.queue.waiting
    it.queue = { on, waiting }
    await later(3000)
    expect(party.state.notice).toBeUndefined()
  })

  test("but not at once: when one left just then, there can be room", async () => {
    const { it, party } = await full()
    it.queue = { on: place(2), waiting: [place(3), place(4)] }
    await later(0)
    expect(party.state.notice).toBe("notAdded")
    await later(6000)
    expect(party.state.notice).toBe("notAdded")
  })

  test("when the name is a new one", async () => {
    const { it, party } = open()
    await later(0)
    it.refusal = "broken"
    party.add(7, "Aek")
    it.refusal = undefined
    await later(0)
    party.rename()
    expect(party.state.notice).toBeUndefined()
    it.refusal = "not found"
    party.add(7, "Bee")
    it.refusal = undefined
    await later(0)
    party.rename()
    expect(party.state.notice).toBe("gone")
  })
})

const wall: Panel = {
  id: 4,
  name: { th: "กำแพง", en: "Wall" },
  buttons: ["A"],
  write: true,
}
const withWall: Queue = { on: null, waiting: [], panels: [wall] }

describe("what plugins have here", () => {
  test("is there with the queue, and gone with the next look", async () => {
    const { it, party } = open(withWall)
    await later(0)
    expect(party.state.panels).toEqual([wall])
    await later(2999)
    // Somebody ends all of them just after a look.
    it.queue = { on: null, waiting: [] }
    expect(party.state.panels).toEqual([wall])
    await later(1)
    expect(party.state.panels).toEqual([])
  })

  test("is gone in time when no answer comes", async () => {
    const { it, party } = open(withWall)
    await later(0)
    it.isHeld = true
    await later(4499)
    expect(party.state.panels).toEqual([wall])
    await later(1)
    expect(party.state.panels).toEqual([])
    // An answer that took too long is as old as its question.
    await later(3000)
    it.held.splice(0).forEach((go) => go())
    // The next question goes out at once.
    await later(0)
    expect(party.state.panels).toEqual([])
    it.held.splice(0).forEach((go) => go())
    await later(0)
    expect(party.state.panels).toEqual([wall])
  })

  test("stays while each answer takes more than a second", async () => {
    const { it, party } = open(withWall)
    await later(0)
    it.isHeld = true
    await later(3000)
    for (let look = 0; look < 4; look++) {
      await later(1400)
      expect(party.state.panels).toEqual([wall])
      it.held.splice(0).forEach((go) => go())
      // The next question is 3 seconds after this one.
      await later(1600)
      expect(party.state.panels).toEqual([wall])
    }
  })

  test("is gone in time while a look is refused again and again", async () => {
    const { it, party } = open(withWall)
    await later(0)
    it.refusal = "often"
    await later(4500)
    expect(party.state.trouble).toBeUndefined()
    expect(party.state.panels).toEqual([])
  })

  test("is gone in time while a song is on its way", async () => {
    const { it, party } = open(withWall)
    await later(2900)
    it.isHeld = true
    party.add(1, "Aek")
    await later(1600)
    expect(party.state.panels).toEqual([])
    it.held.splice(0).forEach((go) => go())
    await later(0)
    // The answer to the song has them, and its question is not old yet.
    expect(party.state.panels).toEqual([wall])
  })

  test("is gone at once in trouble, and when nobody sees the page", async () => {
    const { it, party } = open(withWall)
    await later(0)
    it.refusal = "away"
    await later(3000)
    expect(party.state.trouble).toBe("away")
    expect(party.state.panels).toEqual([])
    it.refusal = undefined
    await later(3000)
    expect(party.state.panels).toEqual([wall])
    party.show(false)
    expect(party.state.panels).toEqual([])
    it.isHeld = true
    party.show(true)
    await later(0)
    expect(party.state.panels).toEqual([])
  })
})

describe("sending to a plugin", () => {
  const message = { to: 4, name: "Aek", button: "A" }

  test("says that it was sent, for a while", async () => {
    const { it, party } = open(withWall)
    await later(0)
    expect(await party.send(message)).toBe(true)
    expect(it.asked).toContain('send {"to":4,"name":"Aek","button":"A"}')
    expect(party.state.sent).toBe(4)
    await later(4000)
    expect(await party.send(message)).toBe(true)
    await later(4999)
    expect(party.state.sent).toBe(4)
    await later(1)
    expect(party.state.sent).toBeUndefined()
  })

  test("says when to try again until then", async () => {
    const { it, party } = open(withWall)
    await later(0)
    it.unsent = new Refused("wait", 4)
    expect(await party.send(message)).toBe(false)
    expect(party.state).toMatchObject({ notice: "wait", seconds: 4 })
    await later(3999)
    expect(party.state.notice).toBe("wait")
    await later(1)
    expect(party.state.notice).toBeUndefined()
    // The end of an older one takes nothing else away.
    expect(await party.send(message)).toBe(false)
    it.unsent = new Refused("broken")
    expect(await party.send(message)).toBe(false)
    await later(4000)
    expect(party.state.notice).toBe("unread")
  })

  test("says what became of it", async () => {
    const { it, party } = open(withWall)
    await later(0)
    for (const [reason, notice] of [
      ["not found", "closed"],
      ["broken", "unread"],
      ["busy", "notSent"],
      ["away", "notSent"],
      ["often", "notSent"],
    ] as const) {
      it.unsent = new Refused(reason)
      expect(await party.send(message)).toBe(false)
      expect(party.state.notice).toBe(notice)
      expect(party.state.sent).toBeUndefined()
      expect(party.state.sending).toBeUndefined()
    }
  })

  test("goes once, and waits for no song", async () => {
    const { it, party } = open(withWall)
    await later(0)
    it.isHeld = true
    party.add(1, "Aek")
    const sending = party.send(message)
    const other = { ...message, button: "B" }
    expect(await party.send(other)).toBe(false)
    // The page shows which one is on its way.
    expect(party.state.sending).toEqual(message)
    await later(0)
    const sent = () => it.asked.filter((what) => what.startsWith("send "))
    expect(sent()).toHaveLength(1)
    it.held.splice(0).forEach((go) => go())
    expect(await sending).toBe(true)
    expect(party.state.sending).toBeUndefined()
    await later(10_000)
    expect(sent()).toHaveLength(1)
  })
})
