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
import type { Sound, StageKey, StepName } from "@/night"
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
  switch (name) {
    case "start":
      return [["Enter"]]
    case "songs":
      return [[<CommandKey />, "O"]]
    case "find":
      return [
        ...words[language].screens.typed.map((key) => [onKey(key)]),
        ["Enter"],
      ]
    case "break":
      return [["Enter"], ["Space"]]
    case "count":
      return [[<CommandKey />, "T"]]
    default:
      return []
  }
}

export function Night({
  language,
  release,
}: {
  language: Language
  release: Release | null
}) {
  const text = words[language]
  const { night, part, seconds } = usePlace()
  const song = useSong(language, part === 0)
  const [sound, setSound] = useState<Sound>(ownSound)
  const [pressed, setPressed] = useState<StageKey | null>(null)
  const answer = pressed && answerTo(pressed, sound, language)

  const press = (key: StageKey) => {
    setSound(stageKeys[key])
    setPressed(key)
  }
  /** Somebody who goes on with the keyboard comes to the step that has the focus. */
  const bringUp = (index: number) => (event: React.FocusEvent) => {
    if (index !== part) event.currentTarget.scrollIntoView()
  }

  return (
    <section ref={night} className="night" aria-label={text.home.heading}>
      <Room
        language={language}
        part={part}
        song={song}
        answer={answer}
        seconds={seconds}
      />
      <div
        id="first"
        className="part"
        data-on={part === 0}
        onFocus={bringUp(0)}
      >
        <div className="track">
          <div className="view on-sofa">
            <h1 className="sr-only">{text.home.heading}</h1>
            <p className="sr-only">{text.home.subheading}</p>
            <Download
              language={language}
              release={release}
              linkFirst={song.hasEnded}
              sing={(variant) => (
                <SingButton language={language} variant={variant} song={song} />
              )}
            />
            <p className="scroll-hint">
              {text.night.scroll} <ArrowDownIcon aria-hidden />
            </p>
          </div>
        </div>
      </div>
      <ol aria-label={text.night.steps}>
        {steps.map(({ name, clock, light, guide }, index) => {
          const { title, text: sentence } = text.night.step[name]
          const isLast = name === "midnight"
          const keys = keysOf(name, language)
          const languageLater =
            name === "start" && !speaksEnglish(release)
              ? text.night.languageLater
              : null
          return (
            <li
              key={name}
              id={name}
              className="part"
              data-on={part === index + 1}
              data-light={light}
              onFocus={bringUp(index + 1)}
            >
              <div className="track">
                <div className={isLast ? "view on-sofa" : "view at-side"}>
                  <p className="clock">{clock}</p>
                  <h2>{title}</h2>
                  <p className="sentence">
                    {sentence}
                    {languageLater && `. ${languageLater}`}
                  </p>
                  {keys.length > 0 && <Keys groups={keys} />}
                  {name === "sing" && (
                    <StageKeys
                      language={language}
                      onPress={press}
                      answer={answer}
                    />
                  )}
                  {isLast && (
                    <Download language={language} release={release} isShort />
                  )}
                  <Button
                    asChild
                    variant="link"
                    size="sm"
                    className={isLast ? undefined : "-ml-3"}
                  >
                    <a
                      href={`${paths.guide[language]}#${guideParts[guide][language]}`}
                    >
                      {text.night.inGuide}
                      <span className="sr-only">: {title}</span>
                    </a>
                  </Button>
                </div>
              </div>
            </li>
          )
        })}
      </ol>
      <audio ref={song.sound} src={song.address} preload="none" />
    </section>
  )
}
