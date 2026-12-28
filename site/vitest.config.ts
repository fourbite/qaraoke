import { defineConfig } from "vitest/config"

// Without the plugins of the page, so that a test never asks GitHub for a release.
export default defineConfig({
  resolve: { tsconfigPaths: true },
  test: { include: ["tests/**/*.test.{ts,tsx}"] },
})
