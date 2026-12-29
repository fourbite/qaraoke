import { useEffect, useLayoutEffect, useRef, useState } from "react"
import { CommandKey } from "@/components/command-key"
import { useCount, wantsStillness } from "@/components/use-count"
import type { SongState } from "@/components/use-song"
import { fillsScreen, nextYear, timeOf } from "@/night"
import type { Sound, StageKey, StepName } from "@/night"
import { dotsAt, filledAt, lineAt, startOf, textOf } from "@/song/lyric"
import type { Line } from "@/song/lyric"
import { songs } from "@/song/song"
import { words } from "@/words"
import type { Language } from "@/words"

/** What the app says about a key of the stage, for a moment at the top. */
export function answerTo(key: StageKey, sound: Sound, language: Language) {
  const { screens } = words[language]
  if (key === "guide") return screens.guide(sound.hasGuide)
  if (key === "slower") return screens.speed(sound.speed)
  return screens.key(sound.key > 0 ? `+${sound.key}` : String(sound.key))
}

/** Each part of a line where a syllable ends, from 0 to 1. */
function measure(line: Line, element: HTMLElement) {
  const text = element.firstChild!
  const { left, width } = element.getBoundingClientRect()
  const range = document.createRange()
  range.setStart(text, 0)
  let length = 0
  return [
    0,
    ...line.map(([, syllable]) => {
      range.setEnd(text, (length += syllable.length))
      return (range.getBoundingClientRect().right - left) / width
    }),
  ]
}

/**
 * A line that fills from the left, whole letters with their marks. The colour of what is sung is a second line in a box
 * that cuts it off. The box moves one way and the line in it the other, so the letters stay in their place.
 */
function Sung({
  text,
  box,
  inside,
  whole,
}: {
  text: string
  box?: React.Ref<HTMLSpanElement>
  inside?: React.Ref<HTMLSpanElement>
  whole?: React.Ref<HTMLSpanElement>
}) {
  return (
    <span className="line" data-fits data-line>
      <span ref={whole}>{text}</span>
      <span ref={box} className="sung-box" data-filled>
        <span ref={inside} className="sung-line" data-text={text} />
      </span>
    </span>
  )
}

function SungWith({ line, time }: { line: Line; time: () => number }) {
  const whole = useRef<HTMLSpanElement>(null)
  const box = useRef<HTMLSpanElement>(null)
  const inside = useRef<HTMLSpanElement>(null)
  useLayoutEffect(() => {
    let edges = measure(line, whole.current!)
    const again = () => (edges = measure(line, whole.current!))
    let frame = 0
    const draw = () => {
      const left = (1 - filledAt(line, edges, time())) * 100
      box.current!.style.transform = `translateX(${-left}%)`
      inside.current!.style.transform = `translateX(${left}%)`
      frame = requestAnimationFrame(draw)
    }
    draw()
    void document.fonts.ready.then(() => whole.current && again())
    addEventListener("resize", again)
    return () => {
      cancelAnimationFrame(frame)
      removeEventListener("resize", again)
    }
  }, [line, time])
  return <Sung text={textOf(line)} whole={whole} box={box} inside={inside} />
}

function Dots({ count }: { count?: number }) {
  return (
    <p className="dots" data-count={count}>
      <i />
      <i />
      <i />
    </p>
  )
}

/** The first thing that anybody sees. It moves without the script, which comes later. */
function Title({
  language,
  hasCounted,
}: {
  language: Language
  hasCounted: boolean
}) {
  const { heading, subheading } = words[language].home
  return (
    <div className="screen stage title" data-still={hasCounted}>
      <Dots />
      <p className="large">
        <Sung text={heading} />
      </p>
      <p className="next">
        <Sung text={subheading} />
      </p>
    </div>
  )
}

function Song({ language, song }: { language: Language; song: SongState }) {
  const { title, lines, beat } = songs[language]
  const time = useRef(song.time)
  const [at, setAt] = useState({ line: 0, dots: 3 })
  useEffect(() => {
    const look = setInterval(() => {
      const now = time.current()
      const line = lineAt(lines, now)
      const dots = dotsAt(startOf(lines[0]), beat, now)
      setAt((before) =>
        before.line === line && before.dots === dots ? before : { line, dots }
      )
    }, 50)
    return () => clearInterval(look)
  }, [lines, beat])
  const next = lines.slice(at.line + 1, at.line + 2).map(textOf)
  return (
    <div className="screen stage song">
      <p className="top">{title}</p>
      <Dots count={at.dots} />
      <p key={at.line} className="now">
        <SungWith line={lines[at.line]} time={time.current} />
      </p>
      <p className="next">
        <span data-fits>{next}</span>
      </p>
    </div>
  )
}

function Search({ language, typed }: { language: Language; typed?: string }) {
  return (
    <p className="search">
      {typed}
      <i className="caret" />
      {!typed && (
        <span className="quiet">{words[language].screens.search}</span>
      )}
    </p>
  )
}

function Queue({
  language,
  titles,
}: {
  language: Language
  titles: Array<string>
}) {
  const { queue, emptyQueue } = words[language].screens
  return (
    <ol className="queue">
      <li className="quiet">{queue}</li>
      {titles.length === 0 && <li className="quiet">{emptyQueue}</li>}
      {titles.map((title, index) => (
        <li key={title} className="arrives">
          <span className="quiet">{index + 1}</span> {title}
        </li>
      ))}
    </ol>
  )
}

function Songs({
  songs: list,
  chosen,
}: {
  songs: Array<[title: string, artist: string]>
  chosen?: number
}) {
  return (
    <ul className="songs">
      {list.map(([title, artist], index) => (
        <li key={title} className="arrives" data-chosen={index === chosen}>
          <span>{title}</span>
          <span className="quiet">{artist}</span>
        </li>
      ))}
    </ul>
  )
}

function FirstStart({ language }: { language: Language }) {
  const { noSongs, tryDemo, addFolder } = words[language].screens
  return (
    <div className="screen picker">
      <Search language={language} />
      <div className="columns">
        <div className="invitation">
          <p>{noSongs}</p>
          <p className="demo">Enter {tryDemo}</p>
          <p>
            <CommandKey />
            +O <span className="quiet">{addFolder}</span>
          </p>
        </div>
        <Queue language={language} titles={[]} />
      </div>
    </div>
  )
}

const ALL_SONGS = 320

function AddSongs({ language }: { language: Language }) {
  const { scanning, added, chosen, others } = words[language].screens
  const all = [...others, chosen]
  const parts = 32
  const count = useCount(parts, 70)
  const found = Math.ceil((count / parts) * all.length)
  const isDone = count === parts
  return (
    <div className="screen picker">
      <Search language={language} />
      <div className="columns">
        <Songs songs={all.slice(0, found)} />
        <Queue language={language} titles={[]} />
      </div>
      <p className="bar">
        {isDone ? added(ALL_SONGS) : scanning((count / parts) * ALL_SONGS)}
      </p>
    </div>
  )
}

function Find({ language }: { language: Language }) {
  const { typed, chosen, others } = words[language].screens
  // Each letter, then down to the second song, and then Enter.
  const count = useCount(typed.length + 2, 420)
  const text = typed.slice(0, count).join("")
  const isDown = count > typed.length
  const isAdded = count > typed.length + 1
  const waiting = [others[4][0], others[2][0]]
  return (
    <div className="screen picker">
      <Search language={language} typed={text} />
      <div className="columns">
        <Songs
          songs={text ? [others[0], chosen] : others}
          chosen={isDown ? 1 : 0}
        />
        <Queue
          language={language}
          titles={isAdded ? [...waiting, chosen[0]] : waiting}
        />
      </div>
      <p className="bar" data-plays>
        {others[5][0]} <span className="quiet">1:03 / 3:20</span>
      </p>
    </div>
  )
}

function Stage({
  language,
  answer,
}: {
  language: Language
  answer: string | null
}) {
  const [now, next] = words[language].screens.stage
  return (
    <div className="screen stage">
      <p key={answer} className="top">
        {answer ?? words[language].screens.others[1][0]}
      </p>
      <p className="now sweeps">
        <Sung text={now} />
      </p>
      <p className="next">
        <span data-fits>{next}</span>
      </p>
    </div>
  )
}

function Break({ language }: { language: Language }) {
  const { nextSong, startNow, wait, chosen } = words[language].screens
  const left = 10 - useCount(9, 1000)
  return (
    <div className="screen stage">
      <p className="quiet">{nextSong}</p>
      <p className="now">
        <span data-fits>{chosen[0]}</span>
      </p>
      <p className="quiet">{chosen[1]}</p>
      <p key={left} className="number">
        {left}
      </p>
      <p className="hints">
        Enter <span className="quiet">{startNow}</span> Space{" "}
        <span className="quiet">{wait}</span>
      </p>
    </div>
  )
}

function Countdown({
  language,
  seconds,
}: {
  language: Language
  seconds: number
}) {
  const [now, next] = words[language].screens.stage
  const left = wantsStillness() ? 1 : seconds
  if (fillsScreen(left)) {
    return (
      <div className="screen stage">
        <p key={left} className="huge">
          {left}
        </p>
      </div>
    )
  }
  return (
    <div className="screen stage">
      <p className="corner">{timeOf(left)}</p>
      <p className="now">
        <Sung text={now} />
      </p>
      <p className="next">
        <span data-fits>{next}</span>
      </p>
    </div>
  )
}

function Greeting({ language }: { language: Language }) {
  return (
    <div className="screen stage title">
      <p className="large">
        <span data-fits>{words[language].screens.happyNewYear}</span>
      </p>
      <p className="large">{nextYear(new Date(), language)}</p>
    </div>
  )
}

/** What the television shows: the words of the first screen, the song, or the app in one of the steps. */
export function Screen({
  language,
  step,
  song,
  answer,
  seconds,
}: {
  language: Language
  step: StepName | null
  song: SongState
  answer: string | null
  seconds: number
}) {
  const [hasCounted, setHasCounted] = useState(false)
  const isTitle = step === null && !song.isOn
  useEffect(() => {
    if (!isTitle) setHasCounted(true)
  }, [isTitle])
  switch (step) {
    case "start":
      return <FirstStart language={language} />
    case "songs":
      return <AddSongs language={language} />
    case "find":
      return <Find language={language} />
    case "sing":
      return <Stage language={language} answer={answer} />
    case "break":
      return <Break language={language} />
    case "count":
      return <Countdown language={language} seconds={seconds} />
    case "midnight":
      return <Greeting language={language} />
    default:
      return song.isOn ? (
        <Song language={language} song={song} />
      ) : (
        <Title language={language} hasCounted={hasCounted} />
      )
  }
}
