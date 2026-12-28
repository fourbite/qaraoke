import type { Download, Release } from "../src/release.ts"

const repository = "fourbite/qaraoke"

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null
}

function findFile(assets: Array<unknown>, name: string): Download | null {
  const asset = assets.filter(isRecord).find((file) => file.name === name)
  if (!asset) return null
  const { browser_download_url: url, size } = asset
  if (
    typeof url !== "string" ||
    !url.startsWith(`https://github.com/${repository}/releases/download/`)
  ) {
    throw new Error(`${name} has an address that is not ours: ${String(url)}`)
  }
  if (typeof size !== "number" || size <= 0) {
    throw new Error(`${name} has no size`)
  }
  return { url, size }
}

/** Reads the answer of GitHub, and throws when a page made from it would be wrong. */
export function readRelease(answer: unknown): Release {
  const { tag_name: tag, assets } = isRecord(answer) ? answer : {}
  if (typeof tag !== "string" || !/^v\d+\.\d+\.\d+$/.test(tag)) {
    throw new Error(`The latest release has no version: ${String(tag)}`)
  }
  if (!Array.isArray(assets)) throw new Error(`${tag} has no files`)

  const version = tag.slice(1)
  // The page says that Apple has checked the app, so the unsigned one, which has another name, is not enough.
  const name = `Qaraoke-${version}-macos-arm64.zip`
  const mac = findFile(assets, name)
  if (!mac) throw new Error(`${tag} has no ${name}`)
  return {
    version,
    mac,
    windows: findFile(assets, `Qaraoke-${version}-windows-x64-setup.exe`),
  }
}

/** The token is only there against the limit of GitHub for each address. Everything here is public. */
export async function latestRelease(
  ask: typeof fetch,
  token: string | undefined
): Promise<Release | null> {
  const answer = await ask(
    `https://api.github.com/repos/${repository}/releases/latest`,
    { headers: token ? { authorization: `Bearer ${token}` } : {} }
  )
  if (answer.status === 404) return null
  // Any other answer ends the build. A page without the download would be worse than the one from before.
  if (!answer.ok) {
    throw new Error(`GitHub answered ${answer.status} for the latest release`)
  }
  return readRelease(await answer.json())
}
