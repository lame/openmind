import { defineConfig, devices } from '@playwright/test';

// The journeys of docs/design/17-journeys.md in the engines of Chrome, Safari and Firefox, on a
// computer and on a phone. Firefox has no phone of its own here, so it gets the size and the touch.
const PHONE = { viewport: { width: 390, height: 664 }, hasTouch: true };

export default defineConfig({
  testDir: '.',
  testMatch: '*.test.ts',
  outputDir: 'results',
  // One studio for each engine and size. Its tests follow each other, the engines run side by side.
  fullyParallel: false,
  workers: 2,
  forbidOnly: true,
  // A test that passes only the second time has found something.
  retries: 0,
  timeout: 90_000,
  expect: { timeout: 15_000 },
  reporter: [['list']],
  use: {
    ignoreHTTPSErrors: true,
    locale: 'en-US',
    timezoneId: 'America/New_York',
    actionTimeout: 15_000,
    screenshot: 'only-on-failure',
  },
  projects: [
    { name: 'chromium', use: devices['Desktop Chrome'] },
    { name: 'chromium-phone', use: devices['Pixel 7'] },
    { name: 'webkit', use: devices['Desktop Safari'] },
    { name: 'webkit-phone', use: devices['iPhone 15'] },
    { name: 'firefox', use: devices['Desktop Firefox'] },
    { name: 'firefox-phone', use: { ...devices['Desktop Firefox'], ...PHONE } },
  ],
});
