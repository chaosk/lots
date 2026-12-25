import { randomUUID } from "node:crypto";
import { constants, cpSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig } from "@playwright/test";

// `scripts/check` builds LOTS first. The development database and mail catcher
// must be running: docker compose up -d
const main = "http://127.0.0.1:4100";
// Has no Discord set up, and belongs to the admin tests, which pause sign-ups.
const quiet = "http://127.0.0.1:4101";
// Has voice, with the LiveKit of development.
const voiced = "http://127.0.0.1:4102";
// Every process reads this file, so they share the choice through the environment.
const admin = (process.env.LOTS_E2E_ADMIN ??= `admin-${randomUUID()}@example.test`);

// The tests have a copy of the build, because `cargo leptos watch` may replace
// the original while they run.
const build = (process.env.LOTS_E2E_BUILD ??= (() => {
  const target = fileURLToPath(new URL("../target", import.meta.url));
  const copy = `${target}/e2e`;
  rmSync(copy, { recursive: true, force: true });
  const mode = constants.COPYFILE_FICLONE;
  cpSync(`${target}/site`, `${copy}/site`, { recursive: true, mode });
  cpSync(`${target}/debug/lots`, `${copy}/lots`, { mode });
  return copy;
})());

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
    LEPTOS_SITE_ROOT: `${build}/site`,
    // Empty settings keep .env out of the tests.
    LOTS_DISCORD_CLIENT_ID: "",
    LOTS_DISCORD_CLIENT_SECRET: "",
    LOTS_GUESTS: "",
    LOTS_LIVEKIT_URL: "",
    LOTS_LIVEKIT_API: "",
    LOTS_LIVEKIT_KEY: "",
    LOTS_LIVEKIT_SECRET: "",
    // Links in the tests lead to servers of their own, on this computer.
    LOTS_PRIVATE_LINKS: "true",
    ...settings,
  },
});

const remote = /(sessions|joining|playing|voting|coming-back|notes|storytellers|reveal|spectators|text|messages|pictures)\.spec\.ts$/;

export default defineConfig({
  testDir: "tests",
  globalSetup: "./first-admin.ts",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  // Shared runners are slower than a desk, and several people in one test can
  // miss a beat there. A test that passes on a second go is listed as flaky.
  retries: process.env.CI ? 2 : 0,
  reporter: "list",
  use: {
    baseURL: main,
    trace: "retain-on-failure",
    // Nothing slides or fades, except in the tests about that.
    contextOptions: { reducedMotion: "reduce" },
  },
  projects: [
    {
      name: "desktop",
      use: { browserName: "chromium", viewport: { width: 1280, height: 800 }, launchOptions: { args: ["--mute-audio"] } },
      testIgnore: /voice\//,
    },
    {
      name: "phone",
      use: {
        browserName: "chromium",
        viewport: { width: 375, height: 740 },
        hasTouch: true,
        launchOptions: { args: ["--mute-audio"] },
      },
      testIgnore: [/admin/, /voice\//],
    },
    {
      name: "voice",
      // They speak with made-up microphones and cameras, which only Chromium has.
      use: {
        browserName: "chromium",
        baseURL: voiced,
        viewport: { width: 1280, height: 800 },
        launchOptions: {
          args: [
            "--use-fake-device-for-media-stream",
            "--use-fake-ui-for-media-stream",
            // Sound goes on without the computer's own, which may be asleep. On
            // Linux, Chromium's stand-in fails once someone is in two
            // conversations, so there it needs a sound server, as CI has.
            ...(process.platform === "linux" ? [] : ["--disable-audio-output"]),
            "--mute-audio",
          ],
        },
      },
      testMatch: /voice\/.*\.spec\.ts$/,
      // Each person is a browser that sends and receives sound and pictures.
      workers: 2,
      timeout: 90_000,
    },
    {
      name: "webkit",
      // Recording a trace breaks the pages' security policy in WebKit.
      use: { browserName: "webkit", viewport: { width: 1180, height: 820 }, hasTouch: true, trace: "off" },
      testMatch: [/(board-.*|library)\.spec\.ts$/, remote],
      // Several people at once in these browsers take longer than the default.
      timeout: 60_000,
    },
    {
      name: "firefox",
      use: {
        browserName: "firefox",
        viewport: { width: 1280, height: 800 },
        launchOptions: { firefoxUserPrefs: { "media.volume_scale": "0.0" } },
      },
      testMatch: remote,
      timeout: 60_000,
    },
    // The README's pictures, only when scripts/readme-pictures asks for them.
    ...(process.env.LOTS_README_PICTURES
      ? [
          {
            name: "readme",
            testDir: "readme",
            use: { browserName: "chromium" as const, contextOptions: { reducedMotion: "no-preference" as const } },
            timeout: 240_000,
          },
        ]
      : []),
  ],
  webServer: [
    { command: "node fake-discord.mjs", url: "http://127.0.0.1:4199", reuseExistingServer: false },
    lots(main, "lots_e2e", {
      LOTS_DISCORD_CLIENT_ID: "lots-e2e",
      LOTS_DISCORD_CLIENT_SECRET: "not-a-secret",
      LOTS_DISCORD_URL: "http://127.0.0.1:4199",
    }),
    lots(quiet, "lots_e2e_quiet", {}),
    lots(voiced, "lots_e2e_voice", {
      LOTS_LIVEKIT_URL: "ws://127.0.0.1:7880",
      LOTS_LIVEKIT_API: "http://127.0.0.1:7880",
      LOTS_LIVEKIT_KEY: "lots",
      LOTS_LIVEKIT_SECRET: "only-for-development-not-a-secret",
    }),
  ],
});

export { admin, main, quiet, voiced };
