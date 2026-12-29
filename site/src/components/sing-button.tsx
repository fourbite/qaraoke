import { PlayIcon, SquareIcon } from "lucide-react"
import type { SongState } from "@/components/use-song"
import { Button } from "@/components/ui/button"
import { words } from "@/words"
import type { Language } from "@/words"

export type SingVariant = "default" | "secondary"

export function SingButton({
  language,
  variant,
  song,
}: {
  language: Language
  variant: SingVariant
  song: SongState
}) {
  const { sing, stop } = words[language].night
  return (
    <Button
      size="lg"
      variant={variant}
      data-needs-script
      onClick={song.isOn ? song.stop : song.start}
    >
      {song.isOn ? <SquareIcon aria-hidden /> : <PlayIcon aria-hidden />}
      {song.isOn ? stop : sing}
    </Button>
  )
}
