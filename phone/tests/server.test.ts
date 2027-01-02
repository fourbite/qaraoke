import { afterEach, beforeEach, expect, test, vi } from "vitest"
import { Refused, connect } from "@/server"

const key = "0123456789abcdef0123456789abcdef"
const answer = (status: number, body: unknown) =>
  new Response(JSON.stringify(body), { status })
const later = (time: number) => vi.advanceTimersByTimeAsync(time)
const never = new AbortController().signal

let ask: ReturnType<typeof vi.fn<typeof fetch>>

beforeEach(() => {
  vi.useFakeTimers()
  ask = vi.fn<typeof fetch>()
  vi.stubGlobal("fetch", ask)
})
afterEach(() => {
  vi.useRealTimers()
  vi.unstubAllGlobals()
})

test("asks as the server expects it", async () => {
  const server = connect(key)
  const queue = { on: null, waiting: [] }
  ask.mockImplementation(() => Promise.resolve(answer(200, queue)))
  await server.search("a&b ที่", never)
  await server.queue(never)
  expect(await server.add(7, "พี่เอ")).toEqual(queue)
  await server.takeBack(3)
  const lines = ask.mock.calls.map(([path, init]) => {
    expect(init?.headers).toEqual({ "Qaraoke-Phone": key })
    return [init?.method, path, init?.body].filter(Boolean)
  })
  expect(lines).toEqual([
    ["api/songs?search=a%26b%20%E0%B8%97%E0%B8%B5%E0%B9%88"],
    ["api/queue"],
    ["POST", "api/queue", '{"song":7,"singer":"พี่เอ"}'],
    ["DELETE", "api/queue/3"],
  ])
})

test("tries again only when it was too often, and not without an end", async () => {
  const server = connect(key)
  ask.mockImplementation(() => Promise.resolve(answer(429, { error: "often" })))
  const adding = expect(server.add(7, "Aek")).rejects.toThrow("often")
  await later(999)
  expect(ask).toHaveBeenCalledTimes(1)
  await later(60_000)
  await adding
  expect(ask).toHaveBeenCalledTimes(5)

  ask.mockReset().mockResolvedValueOnce(answer(409, { error: "songs" }))
  await expect(server.add(7, "Aek")).rejects.toThrow("songs")
  ask.mockReset().mockRejectedValueOnce(new TypeError("no network"))
  await expect(server.add(7, "Aek")).rejects.toThrow("away")
  ask.mockReset().mockResolvedValueOnce(new Response("<html>"))
  await expect(server.add(7, "Aek")).rejects.toThrow("away")
  expect(ask).toHaveBeenCalledTimes(1)
})

test("does not wait for a computer that sleeps, or for what nobody wants", async () => {
  const server = connect(key)
  ask.mockImplementation(
    (_, init) =>
      new Promise((_done, fail) => {
        const { signal } = init!
        if (signal!.aborted) fail(new Error("stopped"))
        signal!.addEventListener("abort", () => fail(new Error("stopped")))
      })
  )
  const isOver = vi.fn()
  const looking = server.queue(never).catch(isOver)
  await later(5999)
  expect(isOver).not.toHaveBeenCalled()
  await later(1)
  await looking
  expect(isOver).toHaveBeenCalled()

  const control = new AbortController()
  const searching = expect(server.search("a", control.signal)).rejects.toThrow(
    "away"
  )
  control.abort()
  await searching
  await expect(server.queue(control.signal)).rejects.toThrow("away")

  // It stops while it waits for the next try, too.
  const second = new AbortController()
  ask
    .mockReset()
    .mockImplementation(() => Promise.resolve(answer(429, { error: "often" })))
  const trying = expect(server.search("a", second.signal)).rejects.toThrow()
  await later(0)
  second.abort()
  await later(60_000)
  await trying
  expect(ask).toHaveBeenCalledTimes(1)
})

test("a message goes once, and brings back when to try again", async () => {
  const server = connect(key)
  const message = { to: 4, name: "พี่เอ", text: "a" }
  ask.mockResolvedValueOnce(answer(200, {}))
  await server.send(message)
  const [path, init] = ask.mock.calls[0]
  expect([init?.method, path, init?.body]).toEqual([
    "POST",
    "api/messages",
    '{"to":4,"name":"พี่เอ","text":"a"}',
  ])
  const refusals: Array<[object, Refused]> = [
    [{ error: "wait", seconds: 4 }, new Refused("wait", 4)],
    [{ error: "often" }, new Refused("often")],
  ]
  for (const [body, refused] of refusals) {
    ask.mockReset().mockResolvedValueOnce(answer(429, body))
    const error = await server.send(message).catch((it: unknown) => it)
    expect(error).toEqual(refused)
    expect((error as Refused).seconds).toBe(refused.seconds)
    await later(60_000)
    expect(ask).toHaveBeenCalledTimes(1)
  }
})
