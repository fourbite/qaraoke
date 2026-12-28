import { expect, test } from "vitest"
import { latestRelease, readRelease } from "../build/release"

const files = "https://github.com/fourbite/qaraoke/releases/download/v0.2.0/"

function asset(name: string, size: number) {
  return { name, size, browser_download_url: files + name }
}

const mac = asset("Qaraoke-0.2.0-macos-arm64.zip", 48_000_000)
const setup = asset("Qaraoke-0.2.0-windows-x64-setup.exe", 51_000_000)
const rest = [
  asset("Qaraoke-0.2.0-macos.sha256", 300),
  asset("dev.fourbite.qaraoke-0.2.0-osx-full.nupkg", 47_000_000),
  asset("releases.osx.json", 500),
]

test("a release has its version and the files for people", () => {
  const release = { tag_name: "v0.2.0", assets: [...rest, setup, mac] }
  expect(readRelease(release)).toEqual({
    version: "0.2.0",
    mac: { url: files + mac.name, size: 48_000_000 },
    windows: { url: files + setup.name, size: 51_000_000 },
  })
})

test("a release without a setup has nothing for Windows", () => {
  expect(readRelease({ tag_name: "v0.2.0", assets: [mac] }).windows).toBeNull()
})

test("an app that Apple has not checked is never offered", () => {
  const unsigned = asset("Qaraoke-0.2.0-macos-arm64-unsigned.zip", 1)
  const release = { tag_name: "v0.2.0", assets: [unsigned, setup] }
  expect(() => readRelease(release)).toThrow("Qaraoke-0.2.0-macos-arm64.zip")
})

test("a file that lies somewhere else is refused", () => {
  const elsewhere = { ...mac, browser_download_url: "https://example.com/a" }
  expect(() =>
    readRelease({ tag_name: "v0.2.0", assets: [elsewhere] })
  ).toThrow("https://example.com/a")
})

test.each([
  null,
  {},
  { tag_name: "nightly", assets: [mac] },
  { tag_name: "v0.2.0" },
  { tag_name: "v0.2.0", assets: [{ ...mac, size: "big" }] },
  { tag_name: "v0.2.0", assets: [{ ...mac, size: 0 }] },
])("an answer that is not a release is an error: %j", (answer) => {
  expect(() => readRelease(answer)).toThrow()
})

function github(status: number, body: unknown) {
  const asked: Array<Request> = []
  const ask: typeof fetch = (input, init) => {
    asked.push(new Request(input, init))
    return Promise.resolve(Response.json(body, { status }))
  }
  return { ask, asked }
}

test("the latest release is asked for once, with the token when there is one", async () => {
  const { ask, asked } = github(200, { tag_name: "v0.2.0", assets: [mac] })
  expect((await latestRelease(ask, "secret"))?.version).toBe("0.2.0")
  expect(asked.map((request) => request.url)).toEqual([
    "https://api.github.com/repos/fourbite/qaraoke/releases/latest",
  ])
  expect(asked[0].headers.get("authorization")).toBe("Bearer secret")
})

test("without a token none is sent", async () => {
  const { ask, asked } = github(404, {})
  await latestRelease(ask, undefined)
  expect(asked[0].headers.has("authorization")).toBe(false)
})

test("404 means that there is no release yet", async () => {
  expect(await latestRelease(github(404, {}).ask, undefined)).toBeNull()
})

test("any other answer ends the build", async () => {
  await expect(latestRelease(github(403, {}).ask, undefined)).rejects.toThrow(
    "403"
  )
})
