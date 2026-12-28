export type Download = { url: string; size: number }

/** What the page knows of the latest release. `null` in its place means that there is none yet. */
export type Release = {
  version: string
  mac: Download
  /** The setup came with 0.2. */
  windows: Download | null
}

declare global {
  /** Read once from GitHub when the page is built, see `vite.config.ts`. */
  const __RELEASE__: Release | null
}
