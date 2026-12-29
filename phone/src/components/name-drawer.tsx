import { useState } from "react"
import { Button } from "@/components/ui/button"
import {
  Drawer,
  DrawerContent,
  DrawerDescription,
  DrawerFooter,
  DrawerHeader,
  DrawerTitle,
} from "@/components/ui/drawer"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { longestName } from "@/kept"
import type { Song } from "@/server"
import type { Words } from "@/words"

type Props = {
  isOpen: boolean
  name: string
  /** The song that is added after the name is there. */
  song?: Song
  words: Words
  onClose: () => void
  onName: (name: string) => void
}

export function NameDrawer(props: Props) {
  const { isOpen, words, onClose } = props
  return (
    <Drawer open={isOpen} onOpenChange={(open) => !open && onClose()} autoFocus>
      <DrawerContent>
        {/* With large text on a small phone, it is higher than the screen. */}
        <div className="overflow-y-auto">
          <DrawerHeader>
            <DrawerTitle>{words.name.question}</DrawerTitle>
            <DrawerDescription>{words.name.why}</DrawerDescription>
          </DrawerHeader>
          <NameForm {...props} />
        </div>
      </DrawerContent>
    </Drawer>
  )
}

function NameForm({ name, song, words, onName }: Props) {
  const [text, setText] = useState(name)
  const newName = text.trim()
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault()
        if (newName) onName(newName)
      }}
    >
      <div className="flex flex-col gap-2 px-4">
        <Label htmlFor="name">{words.name.label}</Label>
        <Input
          id="name"
          autoComplete="nickname"
          enterKeyHint="done"
          maxLength={longestName}
          value={text}
          onChange={(event) => setText(event.target.value)}
        />
      </div>
      <DrawerFooter>
        <Button type="submit" size="lg" disabled={!newName}>
          {song ? words.name.addAndSing : words.name.save}
        </Button>
      </DrawerFooter>
    </form>
  )
}
