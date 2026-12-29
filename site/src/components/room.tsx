import { useEffect, useState } from "react"
import { People } from "@/components/people"
import { Screen } from "@/components/screens"
import type { SongState } from "@/components/use-song"
import { wantsStillness } from "@/components/use-count"
import { fireworkAt, fireworks, roomLights, steps } from "@/night"
import type { Light } from "@/night"
import { words } from "@/words"
import type { Language } from "@/words"

/** Hung by hand: the bows are not the same, and one bulb is broken. */
const bows = [
  { from: -30, to: 402, sag: 58, count: 6 },
  { from: 402, to: 930, sag: 40, count: 7 },
  { from: 930, to: 1470, sag: 52, count: 8 },
]
const BROKEN = 9

const bulbs = bows
  .flatMap(({ from, to, sag, count }) =>
    Array.from({ length: count }, (_, place) => {
      const part = (place + 0.5) / count
      return {
        x: from + (to - from) * part,
        y: 8 + 4 * sag * part * (1 - part),
      }
    })
  )
  .map((place, index) => ({
    ...place,
    turn: ((index * 37) % 26) - 13,
    light: index === BROKEN ? undefined : roomLights[index % 3],
  }))

function Lights() {
  return (
    <svg
      className="lights"
      viewBox="0 0 1440 96"
      preserveAspectRatio="xMidYMin slice"
    >
      {bows.map(({ from, to, sag }) => (
        <path
          key={from}
          className="wire"
          d={`M${from} 8Q${(from + to) / 2} ${8 + sag * 2} ${to} 8`}
        />
      ))}
      {bulbs.map(({ x, y, turn, light }) => (
        <g key={x} transform={`translate(${x} ${y}) rotate(${turn})`}>
          <rect className="socket" x="-3" width="6" height="7" />
          <ellipse
            className="bulb"
            data-light={light}
            cy="14"
            rx="6"
            ry="8.5"
          />
        </g>
      ))}
    </svg>
  )
}

/** The light of the screen on the wall: flat shapes with sharp edges, as if cut out of paper. */
function WallLight({ light }: { light: Light }) {
  return (
    <svg
      className="wall-light"
      data-light={light}
      viewBox="0 0 1000 640"
      preserveAspectRatio="none"
    >
      <path
        className="far"
        d="M38 118 226 14 520 30 806 4 968 132 992 330 948 520 760 632 480 604 214 640 54 540 6 316Z"
      />
      <path
        className="middle"
        d="M96 150 262 66 500 78 742 58 902 156 928 336 890 494 730 580 486 562 250 584 108 506 70 322Z"
      />
      <path
        className="close"
        d="M140 172 300 104 508 112 706 98 860 178 880 334 850 474 704 540 490 526 286 544 146 478 118 326Z"
      />
    </svg>
  )
}

/** The calendar that hangs in every home here. Its last page of the year comes off at midnight. */
function Calendar({
  language,
  isNewYear,
}: {
  language: Language
  isNewYear: boolean
}) {
  const { december, january } = words[language].night
  const day = isNewYear ? 1 : 31
  return (
    <svg className="calendar" viewBox="0 0 120 168">
      <circle className="nail" cx="60" cy="6" r="4" />
      <path className="string" d="M60 8 34 26M60 8l26 18" />
      <path className="cover" d="M6 24h108v138H6z" />
      <path className="paper" d="M12 52h96v104H12z" />
      <path className="paper-edge" d="M12 156h96l-3 5H15z" />
      <text className="month" x="60" y="44">
        {isNewYear ? january : december}
      </text>
      <text key={day} className="day" x="60" y="124">
        {day}
      </text>
      <path className="small-print" d="M30 140h60M40 148h40" />
    </svg>
  )
}

/** Lives behind the television, and runs away when the song starts. */
function Gecko() {
  return (
    <svg className="gecko" viewBox="0 0 60 120">
      <path d="M30 6c8 0 11 8 9 15-1 4-4 6-4 10 0 8 4 14 3 24-1 9-5 14-5 24 0 12 6 18 2 36-6-12-10-20-10-34 0-10-4-16-4-27 0-10 3-15 3-23 0-4-3-6-4-10C18 14 22 6 30 6Z" />
      <path
        d="M23 36 8 26M8 26l-5-3M8 26l-6 3M37 38l14-8M51 30l5-3M51 30l5 4M22 66 8 74M8 74l-6-1M8 74l-3 6M38 66l14 10M52 76l6-1M52 76l3 6"
        fill="none"
        strokeWidth="4"
        strokeLinecap="round"
      />
    </svg>
  )
}

const rays = Array.from({ length: 24 }, (_, index) => {
  const angle = (index / 24) * Math.PI * 2
  const at = (far: number) =>
    `${(Math.cos(angle) * far).toFixed(1)} ${(Math.sin(angle) * far).toFixed(1)}`
  const far = index % 2 ? 92 : 100
  return `M${at(far - 13)}L${at(far)}M${at(far * 0.5)}L${at(far * 0.62)}`
}).join("")

/** When the last one started. Somebody who comes back to midnight has to wait for the next one too. */
let lastFirework = -Infinity

/** The newest of the fireworks, or -1. */
function useFireworks(isMidnight: boolean) {
  const { every, count } = fireworks
  const last = count - 1
  const [latest, setLatest] = useState(-1)
  useEffect(() => {
    if (!isMidnight) {
      setLatest(-1)
      return
    }
    if (latest === last) return
    if (wantsStillness()) {
      setLatest(last)
      return
    }
    const next = () => {
      lastFirework = performance.now()
      setLatest(latest + 1)
    }
    const wait = Math.max(0, lastFirework + every - performance.now())
    const timer = setTimeout(next, wait)
    return () => clearTimeout(timer)
  }, [every, isMidnight, last, latest])
  return latest
}

function Fireworks({ latest }: { latest: number }) {
  const { count, atOnce } = fireworks
  // The last ones stay, as a still picture.
  const firstToStay = count - atOnce
  const shown = Array.from({ length: atOnce }, (_, index) => latest - index)
  return (
    <svg className="fireworks">
      {shown
        .filter((index) => index >= 0)
        .map((index) => {
          const { x, y, light } = fireworkAt(index)
          return (
            <svg
              key={index}
              data-firework
              data-light={light}
              x={`${x}%`}
              y={`${y}%`}
              overflow="visible"
            >
              <path
                className="firework"
                data-stays={index >= firstToStay}
                d={rays}
              />
            </svg>
          )
        })}
    </svg>
  )
}

/** The living room. It only shows what the page says in words too, so a screen reader leaves it out. */
export function Room({
  language,
  part,
  song,
  answer,
  seconds,
}: {
  language: Language
  part: number
  song: SongState
  answer: string | null
  seconds: number
}) {
  const { name = null, light = "amber" } = steps[part - 1] ?? {}
  const isMidnight = name === "midnight"
  const latest = useFireworks(isMidnight)
  const isParty = song.isOn || (isMidnight && latest < fireworks.count - 1)
  return (
    <div
      className="room"
      aria-hidden
      data-room
      data-view={part === 0 || isMidnight ? "room" : "screen"}
      data-light={light}
      data-party={isParty}
      data-singing={song.isOn}
    >
      <Calendar language={language} isNewYear={isMidnight} />
      <Gecko />
      <div className="television" data-television>
        {roomLights.map((colour) => (
          <WallLight key={colour} light={colour} />
        ))}
        <div className="glass" data-screen>
          <Screen
            language={language}
            step={name}
            song={song}
            answer={answer}
            seconds={seconds}
          />
        </div>
      </div>
      <Lights />
      {isMidnight && <Fireworks latest={latest} />}
      <People />
    </div>
  )
}
