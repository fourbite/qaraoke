import { createFileRoute } from "@tanstack/react-router"
import { Home } from "@/components/home"
import { headOf } from "@/head"

export const Route = createFileRoute("/en/")({
  head: () => headOf("home", "en"),
  component: () => <Home language="en" release={__RELEASE__} />,
})
