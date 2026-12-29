import { useEffect, useState } from "react"
import { Screen } from "@/components/screens"
import type { SongState } from "@/components/use-song"
import { wantsStillness } from "@/components/use-count"
import { fireworkAt, fireworks, lights, steps } from "@/night"
import type { Language } from "@/words"

/** The string of lights hangs in three arcs. */
const bulbs = Array.from({ length: 22 }, (_, index) => {
  const x = 20 + index * 66.6
  const arc = ((x % 480) / 480) * Math.PI
  return { x, y: 21 + Math.sin(arc) * 46, light: lights[index % 4] }
})

function Lights() {
  return (
    <svg
      className="lights"
      viewBox="0 0 1440 90"
      preserveAspectRatio="xMidYMin slice"
    >
      <path
        className="wire"
        d="M0 14Q240 106 480 14Q720 106 960 14Q1200 106 1440 14"
      />
      {bulbs.map(({ x, y, light }) => (
        <g key={x} className="bulb" data-light={light}>
          <circle cx={x} cy={y} r="13" opacity=".22" />
          <circle cx={x} cy={y} r="5" />
        </g>
      ))}
    </svg>
  )
}

/** Drawn twice: a line of light, and the dark shape a little lower, so that the light comes from the television. */
function Lit({ children }: { children: React.ReactNode }) {
  return (
    <>
      <g className="halo">{children}</g>
      <g className="edge">{children}</g>
      <g className="solid">{children}</g>
    </>
  )
}

function Person({
  x,
  y,
  children,
}: {
  x: number
  y: number
  children: React.ReactNode
}) {
  return (
    <g transform={`translate(${x} ${y})`}>
      <g className="person">
        <Lit>{children}</Lit>
      </g>
    </g>
  )
}

const sitting = (
  <>
    <path d="M-92 130C-92 74-58 58-22 50V24H22V50C58 58 92 74 92 130Z" />
    <ellipse cy="-8" rx="36" ry="42" />
  </>
)

function People() {
  return (
    <svg
      className="people"
      viewBox="0 0 1440 420"
      preserveAspectRatio="xMidYMax meet"
    >
      <Person x={212} y={96}>
        <path d="M-78 800V150C-78 104-48 88-18 80V56H22V80C56 88 80 106 80 152V800Z" />
        <ellipse cx="2" cy="24" rx="35" ry="41" />
        <path d="M-36 20C-42-34 46-36 40 22L36 36 28 22C8 30-12 28-28 16Z" />
        <path className="arm" d="M58 128 104 70 96 6" />
        <g transform="translate(96 -10) rotate(14)">
          <rect x="-7" y="-10" width="14" height="46" rx="6" />
          <circle cy="-20" r="15" />
        </g>
      </Person>
      <Person x={1236} y={112}>
        <path d="M-66 800V146C-66 104-40 88-16 82V60H18V82C46 88 68 106 68 148V800Z" />
        <ellipse cx="1" cy="28" rx="32" ry="38" />
        <path d="M-34 26C-38-26 40-26 36 26L46 70H-46Z" />
        <path className="arm" d="M-48 122-92 62-78-14" />
        <path className="arm" d="M50 122 96 66 88-10" />
      </Person>
      <Person x={500} y={150}>
        {sitting}
        <path d="M-40-10C-44-62 44-62 40-10 40 18 46 42 52 56H-52C-46 42-40 18-40-10Z" />
      </Person>
      <Person x={716} y={150}>
        {sitting}
        <path d="M-38-14C-42-64 42-64 38-14L32-4H-32Z" />
      </Person>
      <Person x={932} y={150}>
        {sitting}
        <circle cx="4" cy="-58" r="18" />
      </Person>
      <g className="sofa">
        <Lit>
          <path d="M336 262C336 236 354 220 380 220H1060C1086 220 1104 236 1104 262V1200H336Z" />
          <path d="M292 300C292 276 306 266 324 266S358 276 358 300V1200H292ZM1082 300C1082 276 1098 266 1116 266S1148 276 1148 300V1200H1082Z" />
          <g transform="translate(1012 186)">
            <path d="M-34 38C-40 6-20-4 0-4S40 6 34 38Z" />
            <ellipse cy="-14" rx="19" ry="16" />
            <path d="M-18-20-16-42-4-28ZM18-20 16-42 4-28Z" />
            <path className="tail" d="M32 32C62 38 66 14 56-2" />
          </g>
        </Lit>
      </g>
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

function Fireworks() {
  const { every, count, atOnce } = fireworks
  // The last ones stay, as a still picture.
  const firstToStay = count - atOnce
  const isStill = wantsStillness()
  const [latest, setLatest] = useState(isStill ? count - 1 : -1)
  const isOver = latest === count - 1
  useEffect(() => {
    if (isOver) return
    const next = () => {
      lastFirework = performance.now()
      setLatest(latest + 1)
    }
    const wait = Math.max(0, lastFirework + every - performance.now())
    const timer = setTimeout(next, wait)
    return () => clearTimeout(timer)
  }, [every, isOver, latest])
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
  const step = part === 0 ? null : steps[part - 1]
  const isWhole = step === null || step.name === "midnight"
  return (
    <div
      className="room"
      aria-hidden
      data-room
      data-view={isWhole ? "room" : "screen"}
      data-light={step?.light ?? "amber"}
      data-singing={song.isOn}
    >
      <Lights />
      <div className="television" data-television>
        {lights.map((light) => (
          <span key={light} className="glow" data-light={light} />
        ))}
        <div className="glass" data-screen>
          <Screen
            language={language}
            step={step?.name ?? null}
            song={song}
            answer={answer}
            seconds={seconds}
          />
        </div>
      </div>
      {step?.name === "midnight" && <Fireworks />}
      <People />
    </div>
  )
}
