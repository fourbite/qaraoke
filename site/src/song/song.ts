import english from "./en.json"
import englishSound from "./en.m4a"
import type { Line } from "./lyric"
import thai from "./th.json"
import thaiSound from "./th.m4a"
import type { Language } from "@/words"

export type Song = {
  title: string
  sound: string
  /** The seconds between two beats, as in `night.css`. */
  beat: number
  lines: Array<Line>
}

/** The same tune in both, played by the app. `THIRD_PARTY.md` says where the words are from. */
export const songs: Record<Language, Song> = {
  th: {
    title: "สามัคคีชุมนุม",
    sound: thaiSound,
    beat: 60 / 92,
    lines: thai as Array<Line>,
  },
  en: {
    title: "Auld Lang Syne",
    sound: englishSound,
    beat: 60 / 96,
    lines: english as Array<Line>,
  },
}
