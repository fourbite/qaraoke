import { useState } from "react"
import type { RefObject } from "react"
import { Button } from "@/components/ui/button"
import {
  Drawer,
  DrawerClose,
  DrawerContent,
  DrawerDescription,
  DrawerFooter,
  DrawerHeader,
  DrawerTitle,
} from "@/components/ui/drawer"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { longestName } from "@/kept"
import type { Words } from "@/words"

type Props = {
  isOpen: boolean
  name: string
  /** What happens once the name is there. */
  next: "add" | "send" | "save"
  words: Words
  /** It has the focus again after the drawer. */
  opener: RefObject<HTMLElement | null>
  onClose: () => void
  onName: (name: string) => void
}

export function NameDrawer(props: Props) {
  const { isOpen, next, words, opener, onClose } = props
  return (
    <Drawer open={isOpen} onOpenChange={(open) => !open && onClose()} autoFocus>
      <DrawerContent
        onCloseAutoFocus={(event) => {
          event.preventDefault()
          opener.current?.focus()
        }}
      >
        {/* With large text on a small phone, it is higher than the screen. */}
        <div className="overflow-y-auto">
          <DrawerHeader>
            <DrawerTitle>{words.name.question}</DrawerTitle>
            <DrawerDescription>
              {next === "send" ? words.name.whyToSend : words.name.why}
            </DrawerDescription>
          </DrawerHeader>
          <NameForm {...props} />
        </div>
      </DrawerContent>
    </Drawer>
  )
}

function NameForm({ name, next, words, onName }: Props) {
  const { addAndSing, send, save } = words.name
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
          {{ add: addAndSing, send, save }[next]}
        </Button>
        <DrawerClose asChild>
          <Button type="button" variant="outline" size="lg">
            {words.name.cancel}
          </Button>
        </DrawerClose>
      </DrawerFooter>
    </form>
  )
}
