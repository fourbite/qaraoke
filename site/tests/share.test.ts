import { expect, test, vi } from "vitest"
import { sendLink } from "../src/share"

const link = { title: "Qaraoke", url: "https://qaraoke.fourbite.dev/" }

test("the share sheet opens with the link", async () => {
  const share = vi.fn(() => Promise.resolve())
  const copy = vi.fn(() => Promise.resolve())
  expect(await sendLink(link, { share, copy })).toBe("shared")
  expect(share).toHaveBeenCalledWith(link)
  expect(copy).not.toHaveBeenCalled()
})

test("somebody who closes the share sheet gets no message", async () => {
  const share = () => Promise.reject(new DOMException("closed", "AbortError"))
  const copy = vi.fn(() => Promise.resolve())
  expect(await sendLink(link, { share, copy })).toBe("shared")
  expect(copy).not.toHaveBeenCalled()
})

test("a browser without a share sheet copies the link", async () => {
  const copy = vi.fn(() => Promise.resolve())
  expect(await sendLink(link, { copy })).toBe("copied")
  expect(copy).toHaveBeenCalledWith(link.url)
})

test("a share sheet that does not open copies the link", async () => {
  const share = () => Promise.reject(new DOMException("no", "NotAllowedError"))
  const copy = vi.fn(() => Promise.resolve())
  expect(await sendLink(link, { share, copy })).toBe("copied")
})

test("when nothing works, the page says the address", async () => {
  const copy = () => Promise.reject(new DOMException("no", "NotAllowedError"))
  expect(await sendLink(link, { copy })).toBe("failed")
})
