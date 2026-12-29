import { expect, test, vi } from "vitest"
import { Player } from "../src/song/player"

function made(play: () => Promise<void> = () => Promise.resolve()) {
  let clock = 5000
  const sound = {
    currentTime: 7,
    paused: true,
    error: null as MediaError | null,
    load: vi.fn(),
    pause: vi.fn(() => void (sound.paused = true)),
    play: vi.fn(() => {
      sound.paused = false
      return play()
    }),
  }
  return {
    sound,
    player: new Player(sound, () => clock, 24),
    wait: (seconds: number) => void (clock += seconds * 1000),
  }
}

const refused = (name: string) => () =>
  Promise.reject(new DOMException("no", name))

test("the words follow the sound that was played, not the clock", async () => {
  const { sound, player, wait } = made()
  await player.start()
  expect(sound.load).not.toHaveBeenCalled()
  expect(player.time()).toBe(0)
  wait(3)
  expect(player.time()).toBe(0)
  sound.currentTime = 2.5
  expect(player.time()).toBe(2.5)
  expect(player.isOver()).toBe(false)
  wait(60)
  expect(player.isOver()).toBe(false)
  // As a browser does at the end.
  sound.paused = true
  expect(player.isOver()).toBe(true)
})

test("while the sound is on its way, the words wait", async () => {
  let arrives = () => {}
  const { player, wait } = made(() => new Promise((done) => (arrives = done)))
  const started = player.start()
  wait(7)
  expect(player.isOver()).toBe(false)
  wait(0.9)
  expect(player.time()).toBe(0)
  arrives()
  await started
  wait(60)
  expect(player.isOver()).toBe(false)
  expect(player.time()).toBe(0)
})

test("a sound that never answers does not hold the words back", () => {
  const { sound, player, wait } = made(() => new Promise(() => {}))
  void player.start()
  wait(8)
  expect(player.isOver()).toBe(false)
  expect(sound.pause).toHaveBeenCalled()
  wait(3)
  expect(player.time()).toBe(3)
  wait(21)
  expect(player.isOver()).toBe(true)
})

test("it is over when the system stops the sound", async () => {
  const { sound, player } = made()
  await player.start()
  sound.paused = true
  expect(player.isOver()).toBe(true)
})

test("without a sound, the words go on by the clock", async () => {
  const { player, wait } = made(refused("NotAllowedError"))
  await player.start()
  expect(player.time()).toBe(0)
  wait(23.9)
  expect(player.time()).toBeCloseTo(23.9)
  expect(player.isOver()).toBe(false)
  wait(0.1)
  expect(player.isOver()).toBe(true)
  await player.start()
  expect(player.time()).toBe(0)
})

test("a sound that breaks off leaves the words where they are, and they go on", async () => {
  const { sound, player, wait } = made()
  await player.start()
  sound.currentTime = 10
  sound.error = {} as MediaError
  sound.paused = true
  expect(player.isOver()).toBe(false)
  expect(player.time()).toBe(10)
  wait(2)
  expect(player.time()).toBe(12)
  await player.start()
  expect(sound.load).toHaveBeenCalledOnce()
})

test("somebody who stops before the sound is there gets no silent song", async () => {
  const { sound, player, wait } = made(refused("AbortError"))
  const started = player.start()
  player.stop()
  await started
  expect(sound.pause).toHaveBeenCalled()
  wait(5)
  expect(player.time()).toBe(0)
})
