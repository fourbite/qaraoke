/** The syllables of a line, each with the second at which it starts. A letter and its marks are never apart. */
export type Line = Array<[start: number, text: string]>

/** How long the last syllable of a line takes. */
const LAST = 0.55

export function textOf(line: Line) {
  return line.map(([, text]) => text).join("")
}

export function startOf(line: Line) {
  return line[0][0]
}

export function endOf(line: Line) {
  return line[line.length - 1][0] + LAST
}

/** How much of a line is sung, in the unit of `edges`: where each syllable ends, after a 0 for the start. */
export function filledAt(line: Line, edges: Array<number>, time: number) {
  const next = line.findIndex(([start]) => start > time)
  if (next === 0) return edges[0]
  const at = next === -1 ? line.length - 1 : next - 1
  const from = line[at][0]
  const to = next === -1 ? endOf(line) : line[next][0]
  const part = Math.min(1, (time - from) / (to - from))
  return edges[at] + part * (edges[at + 1] - edges[at])
}

/** The next line moves up a second before it is sung, or halfway through a shorter gap, as in the app. */
export function lineAt(lines: Array<Line>, time: number) {
  const next = lines.findIndex((line, index) => {
    if (index === 0) return false
    const start = startOf(line)
    return time < Math.max(start - 1, (endOf(lines[index - 1]) + start) / 2)
  })
  return (next === -1 ? lines.length : next) - 1
}

/** The dots that count in, three at first. One goes out with each beat. */
export function dotsAt(start: number, beat: number, time: number) {
  const beats = Math.ceil((start - time) / beat - 0.01)
  return Math.min(3, Math.max(0, beats - 1))
}
