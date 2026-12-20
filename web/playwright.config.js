import { defineConfig, devices } from "@playwright/test";

const url = process.env.PROVA_URL ?? "http://localhost:8932/";
export default defineConfig({
  testDir: ".",
  testMatch: "*.spec.js",
  timeout: 90_000,
  retries: process.env.CI ? 1 : 0,
  use: { baseURL: url, channel: process.env.CI ? undefined : "chrome" },
  projects: [
    { name: "desktop", use: { viewport: { width: 1440, height: 900 } } },
    { name: "phone", testMatch: "site.spec.js", use: { ...devices["Pixel 7"], channel: process.env.CI ? undefined : "chrome" } },
  ],
  webServer: process.env.PROVA_URL ? undefined : { command: "python3 -m http.server 8932 --bind 127.0.0.1 -d ../site", url, reuseExistingServer: true },
});
