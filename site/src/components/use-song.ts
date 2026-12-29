import { useEffect, useRef, useState } from "react"
import { endOf } from "@/song/lyric"
import { createPlayer } from "@/song/player"
import type { Player } from "@/song/player"
import { songs } from "@/song/song"
import type { Language } from "@/words"

/** The last sound fades out after the last syllable, in seconds. */
const FADE = 2

type AudioSession = { type: "playback" }

/** An iPhone in silent mode plays only what says that it is there to be heard. */
function askToBeHeard() {
  const { audioSession } = navigator as { audioSession?: AudioSession }
  if (audioSession) audioSession.type = "playback"
}

export function useSong(language: Language, isHere: boolean) {
  const { sound: address, lines } = songs[language]
  const sound = useRef<HTMLAudioElement>(null)
  const player = useRef<Player>(null)
  const [isOn, setIsOn] = useState(false)
  const [hasEnded, setHasEnded] = useState(false)

  const stop = () => {
    player.current?.stop()
    setIsOn(false)
  }
  const start = () => {
    askToBeHeard()
    player.current ??= createPlayer(
      sound.current!,
      () => performance.now(),
      endOf(lines[lines.length - 1]) + FADE
    )
    // Nothing may come between the tap and this, or an iPhone does not play.
    void player.current.start()
    setIsOn(true)
  }

  useEffect(() => {
    if (!isHere) stop()
  }, [isHere])

  useEffect(() => {
    if (!isOn) return
    const look = setInterval(() => {
      if (!player.current!.isOver()) return
      stop()
      setHasEnded(true)
    }, 100)
    return () => {
      clearInterval(look)
      player.current!.stop()
    }
  }, [isOn])

  return {
    sound,
    address,
    isOn,
    hasEnded,
    start,
    stop,
    /** The second of the song that is heard now. */
    time: () => player.current?.time() ?? 0,
  }
}

export type SongState = ReturnType<typeof useSong>
