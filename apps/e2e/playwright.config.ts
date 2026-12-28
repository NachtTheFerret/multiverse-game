import { defineConfig } from "@playwright/test";

const root = "../..";

// A browser already installed can be named instead of the one Playwright downloads.
const executablePath = process.env.CHROMIUM_PATH;

// Playwright reads its configuration from a default export.
export default defineConfig({
  testDir: "tests",
  forbidOnly: Boolean(process.env.CI),
  use: {
    baseURL: "http://localhost:5173",
    launchOptions: executablePath ? { executablePath } : {},
  },
  webServer: [
    {
      command: "just import && just serve",
      cwd: root,
      port: 4000,
      // The first build of the server takes a while.
      timeout: 600_000,
    },
    { command: "pnpm --filter @multiverse/web dev", cwd: root, port: 5173 },
  ],
});
