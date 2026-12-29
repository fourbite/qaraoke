import { ArrowDownIcon, ArrowLeftIcon, ArrowUpIcon } from "lucide-react"
import { useEffect, useRef, useState } from "react"
import { CommandKey } from "@/components/command-key"
import { Download } from "@/components/download"
import { Room } from "@/components/room"
import { answerTo } from "@/components/screens"
import { SingButton } from "@/components/sing-button"
import { Button } from "@/components/ui/button"
import { Kbd, KbdGroup } from "@/components/ui/kbd"
import { useSong } from "@/components/use-song"
import { paths } from "@/links"
import {
  guideParts,
  ownSound,
  placeAt,
  secondsLeft,
  stageKeys,
  steps,
} from "@/night"
import type { Light, Sound, StageKey, StepName } from "@/night"
import type { Release } from "@/release"
import { speaksEnglish, words } from "@/words"
import type { Language } from "@/words"

/** Where somebody is in the night. It only listens to the scroll, and never holds it. */
function usePlace() {
  const night = useRef<HTMLElement>(null)
  const [part, setPart] = useState(0)
  const [seconds, setSeconds] = useState(secondsLeft(0))
  useEffect(() => {
    const look = () => {
      const { top, height } = night.current!.getBoundingClientRect()
      const place = placeAt(top, height)
      setPart(place.part)
      setSeconds(secondsLeft(place.along))
    }
    look()
    addEventListener("scroll", look, { passive: true })
    addEventListener("resize", look)
    return () => {
      removeEventListener("scroll", look)
      removeEventListener("resize", look)
    }
  }, [])
  return { night, part, seconds }
}

function Keys({ groups }: { groups: Array<Array<React.ReactNode>> }) {
  return (
    <p className="keys">
      {groups.map((group, index) => (
        <KbdGroup key={index}>
          {group.map((key, place) => (
            <Kbd key={place} className="h-9 min-w-9 px-2.5 text-base">
              {key}
            </Kbd>
          ))}
        </KbdGroup>
      ))}
    </p>
  )
}

const stageButtons: Array<[StageKey, React.ReactNode]> = [
  ["up", <ArrowUpIcon />],
  ["down", <ArrowDownIcon />],
  [
    "slower",
    <>
      Shift <ArrowLeftIcon />
    </>,
  ],
  ["guide", "Tab"],
]

function StageKeys({
  language,
  onPress,
  answer,
}: {
  language: Language
  onPress: (key: StageKey) => void
  answer: string | null
}) {
  return (
    <div className="keys">
      {stageButtons.map(([key, sign]) => (
        <Button key={key} variant="outline" onClick={() => onPress(key)}>
          <Kbd aria-hidden>{sign}</Kbd>
          {words[language].night.keys[key]}
        </Button>
      ))}
      {/* The television is a drawing, so a screen reader hears its answer here. */}
      <p role="status" className="sr-only">
        {answer}
      </p>
    </div>
  )
}

/** A tone mark needs something to stand on. */
function onKey(letter: string) {
  return /^\p{M}/u.test(letter) ? `\u25cc${letter}` : letter
}

function keysOf(name: StepName, language: Language) {
  const letters = words[language].screens.typed.map((key) => [onKey(key)])
  const keys: Record<StepName, Array<Array<React.ReactNode>>> = {
    start: [["Enter"]],
    songs: [[<CommandKey />, "O"]],
    find: [...letters, ["Enter"]],
    // These are buttons, see `StageKeys`.
    sing: [],
    break: [["Enter"], ["Space"]],
    count: [[<CommandKey />, "T"]],
    midnight: [],
  }
  return keys[name]
}

/** One step in words, at the side of the television. The last one is on the sofa, with the first button again. */
function Step({
  step,
  language,
  release,
  children,
}: {
  step: (typeof steps)[number]
  language: Language
  release: Release | null
  children: React.ReactNode
}) {
  const { name, clock, guide } = step
  const { inGuide, languageLater, step: texts } = words[language].night
  const { title, text } = texts[name]
  const isLast = name === "midnight"
  const isTooEarly = name === "start" && !speaksEnglish(release)
  const keys = keysOf(name, language)
  return (
    <div className={isLast ? "view on-sofa" : "view at-side"}>
      <p className="clock">{clock}</p>
      <h2>{title}</h2>
      <p className="sentence">
        {text}
        {isTooEarly && languageLater && `. ${languageLater}`}
      </p>
      {keys.length > 0 && <Keys groups={keys} />}
      {children}
      <Button
        asChild
        variant="link"
        size="sm"
        className={isLast ? undefined : "-ml-3"}
      >
        <a href={`${paths.guide[language]}#${guideParts[guide][language]}`}>
          {inGuide}
          <span className="sr-only">: {title}</span>
        </a>
      </Button>
    </div>
  )
}

/** Its place on the page. Somebody who goes on with the keyboard brings up the one that has the focus. */
function Part({
  id,
  isOn,
  light,
  as: Tag,
  children,
}: {
  id: string
  isOn: boolean
  light?: Light
  as: "div" | "li"
  children: React.ReactNode
}) {
  return (
    <Tag
      id={id}
      className="part"
      data-on={isOn}
      data-light={light}
      onFocus={(event: React.FocusEvent) => {
        if (!isOn) event.currentTarget.scrollIntoView()
      }}
    >
      <div className="track">{children}</div>
    </Tag>
  )
}

export function Night({
  language,
  release,
}: {
  language: Language
  release: Release | null
}) {
  const { home, night: text } = words[language]
  const { night, part, seconds } = usePlace()
  const song = useSong(language, part === 0)
  const [sound, setSound] = useState<Sound>(ownSound)
  const [pressed, setPressed] = useState<StageKey | null>(null)
  const answer = pressed && answerTo(pressed, sound, language)
  const press = (key: StageKey) => {
    setSound(stageKeys[key])
    setPressed(key)
  }
  const onStep: Partial<Record<StepName, React.ReactNode>> = {
    sing: <StageKeys language={language} onPress={press} answer={answer} />,
    midnight: <Download language={language} release={release} isShort />,
  }

  return (
    <section ref={night} className="night" aria-label={home.heading}>
      <Room
        language={language}
        part={part}
        song={song}
        answer={answer}
        seconds={seconds}
      />
      <Part as="div" id="first" isOn={part === 0}>
        <div className="view on-sofa">
          <h1 className="sr-only">{home.heading}</h1>
          <p className="sr-only">{home.subheading}</p>
          <Download
            language={language}
            release={release}
            linkFirst={song.hasEnded}
            sing={(variant) => (
              <SingButton language={language} variant={variant} song={song} />
            )}
          />
          <p className="scroll-hint">
            {text.scroll} <ArrowDownIcon aria-hidden />
          </p>
        </div>
      </Part>
      <ol aria-label={text.steps}>
        {steps.map((step, index) => (
          <Part
            key={step.name}
            as="li"
            id={step.name}
            light={step.light}
            isOn={part === index + 1}
          >
            <Step step={step} language={language} release={release}>
              {onStep[step.name]}
            </Step>
          </Part>
        ))}
      </ol>
      <audio ref={song.sound} src={song.address} preload="none" />
    </section>
  )
}
