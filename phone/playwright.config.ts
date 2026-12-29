import { defineConfig } from "@playwright/test"

export default defineConfig({
  testDir: "tests",
  testMatch: "*.spec.ts",
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  use: { viewport: { width: 320, height: 640 }, locale: "en-US" },
  projects: [
    // The browser that is there already, on a computer and on the machines of GitHub.
    {
      name: "chrome",
      use: { channel: "chrome", isMobile: true, hasTouch: true },
    },
    {
      name: "webkit",
      use: { browserName: "webkit", isMobile: true, hasTouch: true },
    },
  ],
})
