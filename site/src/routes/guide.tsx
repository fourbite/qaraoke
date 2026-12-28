import { createFileRoute } from "@tanstack/react-router"
import { Guide } from "@/components/guide"
import { headOf } from "@/head"

export const Route = createFileRoute("/guide")({
  head: () => headOf("guide", "th"),
  component: () => <Guide language="th" />,
})
