import { createFileRoute } from "@tanstack/react-router"
import { Home } from "@/components/home"
import { headOf } from "@/head"

export const Route = createFileRoute("/")({
  head: () => headOf("home", "th"),
  component: () => <Home language="th" release={__RELEASE__} />,
})
