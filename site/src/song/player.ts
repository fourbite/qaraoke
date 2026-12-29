type Sound = Pick<
  HTMLAudioElement,
  "currentTime" | "error" | "load" | "pause" | "paused" | "play"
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
export class Player {
  readonly #sound: Sound
  readonly #now: () => number
  readonly #end: number
  #askedAt = 0
  #hasStarted = false
  #silentSince: number | null = null

  constructor(sound: Sound, now: () => number, end: number) {
    this.#sound = sound
    this.#now = now
    this.#end = end
  }

  async start() {
    this.#askedAt = this.#now()
    this.#hasStarted = false
    this.#silentSince = null
    if (this.#sound.error) this.#sound.load()
    this.#sound.currentTime = 0
    try {
      await this.#sound.play()
      this.#hasStarted = true
    } catch (error) {
      if (!isStopped(error)) this.#goOnSilently()
    }
  }

  stop() {
    this.#sound.pause()
  }

  time() {
    if (this.#hasStarted && this.#sound.error) this.#goOnSilently()
    return this.#silentSince === null
      ? this.#sound.currentTime
      : (this.#now() - this.#silentSince) / 1000
  }

  /** At the end, and also when the system stopped it, such as for a call. */
  isOver() {
    if (!this.#hasStarted) this.#loseHope()
    const second = this.time()
    if (this.#silentSince !== null) return second >= this.#end
    return this.#hasStarted && this.#sound.paused
  }

  #loseHope() {
    if (this.#now() - this.#askedAt < PATIENCE) return
    // Otherwise it could still start, behind the words.
    this.#sound.pause()
    this.#goOnSilently()
  }

  #goOnSilently() {
    this.#silentSince ??= this.#now() - this.#sound.currentTime * 1000
  }
}
