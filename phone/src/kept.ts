/** What this phone keeps: its key and the name of its guest. */

const keyName = "qaraoke-phone"
const nameName = "qaraoke-name"

/** The longest name that the server takes. */
export const longestName = 40

/** Whoever has the key can take back the songs of this phone, so it never shows. */
export function phoneKey(): string {
  const kept = read(keyName)
  if (kept && /^[0-9a-f]{32}$/.test(kept)) return kept
  const bytes = crypto.getRandomValues(new Uint8Array(16))
  const key = Array.from(bytes, (byte) =>
    byte.toString(16).padStart(2, "0")
  ).join("")
  write(keyName, key)
  return key
}

export function keptName(): string {
  return read(nameName) ?? ""
}

export function keepName(name: string) {
  write(nameName, name)
}

// A browser can forbid to keep anything. Then the page still works until it is closed.
function read(name: string): string | null {
  try {
    return localStorage.getItem(name)
  } catch {
    return null
  }
}

function write(name: string, value: string) {
  try {
    localStorage.setItem(name, value)
  } catch {
    // Nothing to do about it.
  }
}
