import { randomUUID } from "node:crypto";
import { defineConfig } from "@playwright/test";

// `scripts/check` builds LOTS first. The development database and mail catcher
// must be running: docker compose up -d
const main = "http://127.0.0.1:4100";
// Has no Discord set up, and belongs to the admin tests, which pause sign-ups.
const quiet = "http://127.0.0.1:4101";
// Every process reads this file, so they share the choice through the environment.
const admin = (process.env.LOTS_E2E_ADMIN ??= `admin-${randomUUID()}@example.test`);

const lots = (address: string, database: string, settings: Record<string, string>) => ({
  command: `./serve ${database}`,
  url: `${address}/readyz`,
  reuseExistingServer: false,
  env: {
    LOTS_PUBLIC_URL: address,
    LOTS_LISTEN: new URL(address).host,
    LOTS_SMTP_URL: "smtp://127.0.0.1:1025",
    LOTS_MAIL_FROM: "LOTS <lots@localhost>",
    // Each test pretends to be a different caller, so limits don't collide.
    LOTS_TRUSTED_PROXIES: "127.0.0.0/8",
    LEPTOS_OUTPUT_NAME: "lots",
    LEPTOS_SITE_ROOT: "target/site",
    // Empty settings keep .env out of the tests.
    LOTS_DISCORD_CLIENT_ID: "",
    LOTS_DISCORD_CLIENT_SECRET: "",
    ...settings,
  },
});

export default defineConfig({
  testDir: "tests",
  globalSetup: "./first-admin.ts",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  reporter: "list",
  use: { baseURL: main, trace: "retain-on-failure" },
  projects: [
    { name: "desktop", use: { browserName: "chromium", viewport: { width: 1280, height: 800 } } },
    {
      name: "phone",
      use: { browserName: "chromium", viewport: { width: 375, height: 740 }, hasTouch: true },
      testIgnore: /admin/,
    },
  ],
  webServer: [
    { command: "node fake-discord.mjs", url: "http://127.0.0.1:4199", reuseExistingServer: false },
    lots(main, "lots_e2e", {
      LOTS_DISCORD_CLIENT_ID: "lots-e2e",
      LOTS_DISCORD_CLIENT_SECRET: "not-a-secret",
      LOTS_DISCORD_URL: "http://127.0.0.1:4199",
    }),
    lots(quiet, "lots_e2e_quiet", {}),
  ],
});

export { admin, main, quiet };
