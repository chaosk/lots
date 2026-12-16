// Votes with a pointer, on several screens. FR-013 to FR-020 and SC-004 of
// specs/003-remote-sessions.
import type { Page } from "@playwright/test";
import { nominate, sessionFor, seat, showTab, sitDown, startDay } from "./board";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Seat 3", "Dee", "Eli", "Fen", "Gus", "Hal"];

/** The slowest, so that people who are programs have time to act. */
async function slowly(page: Page, countdown = false) {
  await showTab(page, "Game");
  await page.getByLabel("Speed of the pointer").selectOption("3000");
  await page.getByLabel("Count down from 3 first").setChecked(countdown);
  await page.keyboard.press("2");
}

test("hands go up and down until the pointer has passed", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await startDay(page);
  await slowly(page, true);
  await nominate(page, "Gus", "Hal");
  for (const them of [ada, bo, wes]) await expect(them.getByRole("heading", { name: "Gus nominated Hal" })).toBeVisible();
  await expect(ada.getByText("The vote starts soon")).toBeVisible();
  await page.getByRole("button", { name: "Start the pointer" }).click();

  // Everyone counts down together.
  for (const them of [page, ada, wes]) await expect(them.locator(".countdown")).toHaveText(/^[321]$/);
  await ada.getByRole("button", { name: "Raise hand" }).click();
  await bo.keyboard.press("v");
  for (const them of [page, ada, bo, wes]) {
    await expect(seat(them, "Ada")).toHaveAttribute("aria-label", /, voting/);
    await expect(seat(them, "Bo")).toHaveAttribute("aria-label", /, voting/);
  }
  await bo.getByRole("button", { name: "Lower hand" }).click();
  await expect(seat(ada, "Bo")).toHaveAttribute("aria-label", /not voting/);
  // The pointer starts after the nominee, with Ada.
  await expect(ada.getByText("You voted")).toBeVisible({ timeout: 10_000 });
  await expect(ada.getByRole("button", { name: /(Raise|Lower) hand/ })).toHaveCount(0);
  await expect(seat(wes, "Ada")).toHaveAttribute("aria-label", /voting, locked/);

  // A storyteller may still correct anyone, and pause.
  await page.getByRole("button", { name: "Pause", exact: true }).click();
  await seat(page, "Dee").click();
  await seat(page, "Eli").click();
  await expect(wes.getByText("3 of 4")).toBeVisible();
  await page.getByRole("button", { name: "Restart" }).click();
  await expect(wes.getByText("0 of 4")).toBeVisible();
  await page.getByRole("button", { name: "Cancel it" }).click();
  for (const them of [ada, wes]) await expect(them.getByRole("heading", { name: "Gus nominated Hal" })).toHaveCount(0);
});

test("the pointer is at the same player on every screen, and closes the vote", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  await startDay(page);
  await showTab(page, "Game");
  await page.getByLabel("Speed of the pointer").selectOption("1500");
  await page.getByLabel("Count down from 3 first").uncheck();
  await page.keyboard.press("2");
  await nominate(page, "Gus", "Hal");
  await page.getByRole("button", { name: "Start the pointer" }).click();
  await bo.getByRole("button", { name: "Raise hand" }).click();

  // Away from a moment when it moves, all of them agree.
  const turned = (them: Page) =>
    them.locator(".hand").evaluate((hand) => (hand as HTMLElement).style.transform).catch(() => "gone");
  let agreed = 0;
  const seen = new Set<string>();
  for (let look = 0; look < 40; look++) {
    const all = await Promise.all([page, ada, bo].map(turned));
    if (new Set(all).size === 1) agreed++;
    all.forEach((one) => seen.add(one));
    await page.waitForTimeout(150);
  }
  expect(agreed).toBeGreaterThan(34);
  expect(seen.size).toBeGreaterThan(3);

  // It ends by itself, and everyone sees who voted.
  for (const them of [page, ada, bo]) {
    const result = them.locator(".result");
    await expect(result).toContainText("Vote on Hal", { timeout: 15_000 });
    await expect(result).toContainText("1 of 4");
    await expect(result).toContainText("Bo");
  }
});
