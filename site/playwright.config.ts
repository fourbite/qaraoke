import { defineConfig } from "@playwright/test"

export default defineConfig({
  testDir: "tests",
  testMatch: "*.spec.ts",
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  // The browser that is there already, on a computer and on the machines of GitHub.
  use: { channel: "chrome", baseURL: "http://localhost:4186" },
  webServer: {
    command: "node build/serve.ts",
    url: "http://localhost:4186",
    reuseExistingServer: !process.env.CI,
  },
})
