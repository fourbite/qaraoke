import { useEffect, useState } from "react"

export function wantsStillness() {
  return matchMedia("(prefers-reduced-motion: reduce)").matches
}

/** Counts from 0 to `last` once, one each `every` milliseconds. Someone who wants no motion gets the last at once. */
export function useCount(last: number, every: number) {
  const [count, setCount] = useState(() => (wantsStillness() ? last : 0))
  useEffect(() => {
    if (count === last) return
    const timer = setTimeout(() => setCount(count + 1), every)
    return () => clearTimeout(timer)
  }, [count, last, every])
  return count
}
