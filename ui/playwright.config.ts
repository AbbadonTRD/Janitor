import { defineConfig } from '@playwright/test';

// No web server: the tests load the built files directly, see tests/helpers.ts.
export default defineConfig({
  testDir: 'tests',
  fullyParallel: true,
  forbidOnly: true,
  timeout: 20_000,
  workers: Number(process.env.WORKERS ?? 4),
  reporter: 'line',
  use: { channel: 'msedge', viewport: { width: 1240, height: 780 } },
});
