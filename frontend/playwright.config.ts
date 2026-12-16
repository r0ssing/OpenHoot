import { defineConfig, devices } from '@playwright/test';

const deployedOrigin = process.env.OPENHOOT_BASE_URL;

export default defineConfig({
  testDir: './tests',
  fullyParallel: false,
  timeout: 60_000,
  reporter: [['list'], ['html', { open: 'never' }]],
  use: {
    baseURL: deployedOrigin ?? 'http://127.0.0.1:8080',
    trace: 'retain-on-failure',
  },
  projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
  webServer: deployedOrigin
    ? undefined
    : {
        command: 'cargo run --locked -p openhoot',
        cwd: '..',
        url: 'http://127.0.0.1:8080/health/ready',
        reuseExistingServer: !process.env.CI,
        timeout: 120_000,
      },
});
