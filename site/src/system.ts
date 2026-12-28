export type System = "mac" | "windows" | "linux" | "phone"

/**
 * Goes into the head of the page as text, so that the right button is there before the first paint. It can use
 * nothing from outside of itself.
 */
export function systemOf(userAgent: string, touchPoints: number): System {
  if (/Android|iPhone|iPad|iPod/.test(userAgent)) return "phone"
  // An iPad says that it is a Mac, but no Mac has a touch screen.
  if (/Macintosh/.test(userAgent) && touchPoints > 1) return "phone"
  if (/Windows/.test(userAgent)) return "windows"
  if (/Linux|CrOS/.test(userAgent)) return "linux"
  return "mac"
}
