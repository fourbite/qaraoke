import type { Queue } from "@/server"
import type { Words } from "@/words"

/** The place of a song in the queue, 1 for the next one. 0 is on the stage, and `undefined` is in neither. */
export function placeOf(queue: Queue, id: number): number | undefined {
  if (queue.on?.id === id) return 0
  const index = queue.waiting.findIndex((place) => place.id === id)
  return index < 0 ? undefined : index + 1
}

/** What a guest wants to know most: when their next song is. */
export function turn(queue: Queue, words: Words): string | undefined {
  if (queue.on?.mine) return words.yourTurn
  const before = queue.waiting.findIndex((place) => place.mine)
  if (before < 0) return undefined
  // The one on the stage is before all that wait.
  const songs = before + (queue.on ? 1 : 0)
  if (songs === 0) return words.youAreNext
  if (songs === 1) return words.yourTurnSoon
  return words.yourPlace(before + 1)
}
