// The pictures in the README, all from one game with the example pack.
// Not a test: `scripts/readme-pictures` runs it, and it writes to docs/pictures.
import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { mkdirSync, rmSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { Page } from "@playwright/test";
import { addReminder, EIGHT, goOn, markDead, openVote, seat, sessionFor, sitDown, startNight } from "../tests/board";
import { close, wake, write } from "../tests/night";
import { chooseName, expect, signIn, test } from "../tests/support";

const pictures = fileURLToPath(new URL("../../docs/pictures/", import.meta.url));
const film = `${pictures}film`;

/** Saves the page as a WebP, which keeps a sharp picture small. */
async function picture(page: Page, name: string) {
  // No outline or tooltip of what was used last.
  await page.mouse.move(0, 0);
  await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
  // Until nothing slides or fades.
  await page.waitForTimeout(1500);
  const png = `${pictures}${name}.png`;
  await page.screenshot({ path: png });
  execFileSync("magick", [png, "-quality", "86", `${pictures}${name}.webp`]);
  rmSync(png);
}

test.use({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, colorScheme: "dark" });

test("a game", async ({ page, address, browser, baseURL, guest }) => {
  mkdirSync(pictures, { recursive: true });
  const code = await sessionFor(page, address);
  const phone = await browser.newContext({
    baseURL,
    viewport: { width: 390, height: 844 },
    deviceScaleFactor: 2,
    hasTouch: true,
    isMobile: true,
    colorScheme: "dark",
    extraHTTPHeaders: { "X-Forwarded-For": "10.9.9.9" },
  });
  const arrives = async (name: string) => {
    if (name !== "Hal") return guest(name);
    const hal = await phone.newPage();
    await signIn(hal, `phone-${randomUUID()}@example.test`);
    await chooseName(hal, name);
    return hal;
  };
  const people = await sitDown(page, code, arrives, EIGHT, EIGHT);

  await startNight(page);
  await wake(page, "Bo");
  await write(page, "The lamp at the north window went out twice.");
  await picture(page, "night-message");
  await close(page);
  await addReminder(page, "Cy", /^Watched/);
  await addReminder(page, "Fen", /^Followed by gulls/);
  await page.keyboard.press("Escape");
  await page.keyboard.press("o");
  await picture(page, "night");
  // Wide, then away.
  await page.keyboard.press("o");
  await page.keyboard.press("o");

  await goOn(page, "Day 1");
  await markDead(page, "Eli");
  await page.keyboard.press("Escape");
  await picture(people[7], "phone");

  // The storyteller's second window, which is filmed.
  const filmed = await browser.newContext({
    baseURL,
    viewport: { width: 1280, height: 800 },
    colorScheme: "dark",
    storageState: await page.context().storageState(),
    recordVideo: { dir: film, size: { width: 1280, height: 800 } },
  });
  const board = await filmed.newPage();
  const began = Date.now();
  await board.goto(`/sessions/${code}`);
  await expect(seat(board, "Gus")).toBeVisible();
  await board.waitForTimeout(2000);
  const from = (Date.now() - began) / 1000;
  await openVote(board, "Bo", "Fen");
  await board.waitForTimeout(700);
  await board.getByRole("button", { name: "Start", exact: true }).click();
  // Ada, Cy, Dee and Gus.
  for (const at of [0, 2, 3, 6]) await people[at].getByRole("button", { name: "Raise hand" }).click();
  await expect(board.getByRole("button", { name: /^(Pause|Resume)$/ })).toHaveCount(0, { timeout: 30_000 });
  await board.waitForTimeout(2000);
  await filmed.close();
  await phone.close();
  // A GIF, because GitHub doesn't play a video from the repository.
  const look = "fps=12,scale=960:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=128:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle";
  execFileSync("ffmpeg", ["-y", "-loglevel", "error", "-ss", String(from), "-i", await board.video()!.path(), "-vf", look, `${pictures}vote.gif`]);
  rmSync(film, { recursive: true });
});
