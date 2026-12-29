type Sound = Pick<
  HTMLAudioElement,
  "currentTime" | "ended" | "error" | "load" | "pause" | "paused" | "play"
>

/** Somebody pressed the button again before the sound was there. */
function isStopped(error: unknown) {
  return error instanceof DOMException && error.name === "AbortError"
}

/** In milliseconds. Some browsers inside of other apps never say that they play nothing. */
const PATIENCE = 8000

/**
 * Plays the song, and says at which second it is. That comes from the sound that was played. Without a sound the words
 * go on by the clock `now`, in milliseconds, until the second `end`.
 */
export function createPlayer(sound: Sound, now: () => number, end: number) {
  let hasStarted = false
  let askedAt = 0
  let silentSince: number | null = null

  const goOnSilently = () => {
    silentSince ??= now() - sound.currentTime * 1000
  }
  const time = () => {
    if (hasStarted && sound.error) goOnSilently()
    return silentSince === null
      ? sound.currentTime
      : (now() - silentSince) / 1000
  }
  return {
    time,
    async start() {
      hasStarted = false
      silentSince = null
      askedAt = now()
      if (sound.error) sound.load()
      sound.currentTime = 0
      try {
        await sound.play()
        hasStarted = true
      } catch (error) {
        if (!isStopped(error)) goOnSilently()
      }
    },
    stop() {
      sound.pause()
    },
    /** At the end, and also when the system stopped it, such as for a call. */
    isOver() {
      if (!hasStarted && now() - askedAt >= PATIENCE) {
        // Otherwise it could still start, behind the words.
        sound.pause()
        goOnSilently()
      }
      const second = time()
      if (silentSince !== null) return second >= end
      return hasStarted && (sound.ended || sound.paused)
    },
  }
}

export type Player = ReturnType<typeof createPlayer>
