const { defineConfig, devices } = require("@playwright/test");

module.exports = defineConfig({
  testDir: "./tests",
  fullyParallel: false,
  forbidOnly: Boolean(process.env.CI),
  retries: process.env.CI ? 1 : 0,
  workers: 1,
  reporter: [
    ["list"],
    ["html", { outputFolder: "playwright-report", open: "never" }]
  ],
  use: {
    baseURL: "http://127.0.0.1:18765",
    trace: "retain-on-failure",
    screenshot: "only-on-failure",
    video: "retain-on-failure"
  },
  projects: [
    {
      name: "chromium-desktop",
      testMatch: /storefront\\.spec\\.js$/,
      use: { ...devices["Desktop Chrome"], browserName: "chromium" }
    },
    {
      name: "chromium-mobile",
      testMatch: /mobile\\.spec\\.js$/,
      use: { ...devices["iPhone 13"], browserName: "chromium" }
    }
  ],
  webServer: {
    command: "bash ./start-server.sh",
    cwd: __dirname,
    url: "http://127.0.0.1:18765/api/ready",
    timeout: 60000,
    reuseExistingServer: !process.env.CI
  }
});
