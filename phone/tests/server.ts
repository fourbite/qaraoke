// The real server with made-up songs: `cargo build -p qaraoke-remote --example party` makes it.
import { spawn } from "node:child_process"
import { once } from "node:events"
import { createInterface } from "node:readline"
import { fileURLToPath } from "node:url"
import { test as base } from "@playwright/test"

const program = fileURLToPath(
  new URL("../../target/debug/examples/party", import.meta.url)
)

type Party = {
  /** What a phone opens. */
  address: string
  /** The song on the stage is over. */
  endSong: () => void
  /** Turns the plugins of the party on, and off again. */
  togglePlugin: () => void
  /** The computer sleeps: it takes connections and never answers. */
  sleep: () => void
  wake: () => void
  close: () => void
}

/** Each test has a party of its own. */
export const test = base.extend<{ party: Party }>({
  party: async ({ context: _ }, use) => {
    const server = spawn(program, ["--alone"], {
      stdio: ["pipe", "pipe", "inherit"],
    })
    const lines = createInterface(server.stdout)
    const [address] = (await once(lines, "line")) as [string]
    // What it goes on writing has to go somewhere.
    lines.on("line", () => {})
    await use({
      address,
      endSong: () => server.stdin.write("\n"),
      togglePlugin: () => server.stdin.write("plugin\n"),
      sleep: () => server.kill("SIGSTOP"),
      wake: () => server.kill("SIGCONT"),
      close: () => server.kill("SIGKILL"),
    })
    server.kill("SIGKILL")
  },
})
