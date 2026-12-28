import { createFileRoute } from "@tanstack/react-router"
import { Guide } from "@/components/guide"
import { headOf } from "@/head"

export const Route = createFileRoute("/en/guide")({
  head: () => headOf("guide", "en"),
  component: () => <Guide language="en" />,
})
