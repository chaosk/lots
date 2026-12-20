// Votes with a pointer, on several screens. FR-013 to FR-020 and SC-004 of
// specs/003-remote-sessions.
import type { Page } from "@playwright/test";
import { nominate, pace, sessionFor, seat, sitDown, startDay } from "./board";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Seat 3", "Dee", "Eli", "Fen", "Gus", "Hal"];

/** The slowest, so that people who are programs have time to act. */
async function slowly(page: Page, countdown = false) {
  await pace(page, 3000, countdown);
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
  await expect(wes.getByRole("heading", { name: "Gus nominated Hal" })).toBeVisible();
  // Players see only how many it takes, and their hand. It can go up before the vote starts.
  for (const them of [ada, bo]) await expect(them.getByRole("heading", { name: "Gus nominated Hal" })).toHaveCount(0);
  await expect(ada.locator(".aim")).toHaveText("Majority is 4 votes");
  await ada.getByRole("button", { name: "Raise hand" }).click();
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /, voting/);
  await page.getByRole("button", { name: "Start", exact: true }).click();

  // Everyone else counts down together.
  for (const them of [page, wes]) await expect(them.locator(".countdown")).toHaveText(/^[321]$/);
  await expect(ada.locator(".countdown")).toHaveCount(0);
  await bo.keyboard.press("Space");
  for (const them of [page, ada, bo, wes]) {
    await expect(seat(them, "Ada")).toHaveAttribute("aria-label", /, voting/);
    await expect(seat(them, "Bo")).toHaveAttribute("aria-label", /, voting/);
  }
  await bo.getByRole("button", { name: "Lower hand" }).click();
  await expect(seat(ada, "Bo")).toHaveAttribute("aria-label", /not voting/);
  // The pointer starts after the nominee, with Ada.
  await expect(ada.getByText("You voted")).toBeVisible({ timeout: 10_000 });
  for (const name of ["Raise hand", "Lower hand"]) await expect(ada.getByRole("button", { name })).toBeDisabled();
  await expect(seat(wes, "Ada")).toHaveAttribute("aria-label", /voting, locked/);
  // Ada's token counts her vote as the hand passes it.
  await expect(seat(wes, "Ada").locator(".reverse")).toContainText("1");

  // A storyteller can pause, and start again from nothing.
  await page.getByRole("button", { name: "Pause", exact: true }).click();
  await page.getByRole("button", { name: "Reset" }).click();
  await expect(seat(wes, "Ada")).toHaveAttribute("aria-label", /not voting/);
  await expect(page.getByRole("button", { name: "Start", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Close", exact: true }).click();
  for (const them of [ada, wes]) await expect(them.getByRole("heading", { name: "Gus nominated Hal" })).toHaveCount(0);
});

test("the pointer is at the same player on every screen, and closes the vote", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  await startDay(page);
  await pace(page, 1500, false);
  await nominate(page, "Gus", "Hal");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await bo.getByRole("button", { name: "Raise hand" }).click();

  // Away from a moment when it moves, all of them agree.
  const turned = (them: Page) =>
    them.locator(".hand.main").evaluate((hand) => (hand as HTMLElement).style.transform).catch(() => "gone");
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

  // Once everyone has been asked it waits for the storyteller, and then everyone sees who voted.
  await expect(page.getByRole("button", { name: "Pause", exact: true })).toHaveCount(0, { timeout: 15_000 });
  await expect(page.getByRole("heading", { name: "Gus nominated Hal" })).toBeVisible();
  await page.getByRole("button", { name: "Close", exact: true }).click();
  // Once closed, nothing about it stays in the middle.
  for (const them of [page, ada, bo]) await expect(them.getByRole("heading", { name: "Gus nominated Hal" })).toHaveCount(0);
  // Only the storyteller can look back at all of them.
  await expect(page.getByRole("button", { name: "Votes", exact: true })).toBeVisible();
  for (const them of [ada, bo]) await expect(them.getByRole("button", { name: "Votes", exact: true })).toHaveCount(0);
});

test("a raised hand can show a sign, which nobody learns before it is up", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  await startDay(page);
  const signs = ada.getByRole("button", { name: /^Sign to show/ });
  await signs.click();
  await ada.getByRole("list", { name: "Signs" }).getByRole("button", { name: "Rock" }).click();
  await expect(signs).toHaveAccessibleName("Sign to show: Rock");
  // Chosen, it is still only Ada's.
  await expect(seat(page, "Ada")).not.toHaveAttribute("aria-label", /hand up/);

  await ada.getByRole("button", { name: "Raise hand" }).click();
  for (const them of [page, bo, ada]) await expect(seat(them, "Ada")).toHaveAttribute("aria-label", /hand up showing rock/);
  // Another one, while it is up, is for the next time.
  await signs.click();
  await ada.getByRole("list", { name: "Signs" }).getByRole("button", { name: "Scissors" }).click();
  await expect(seat(bo, "Ada")).toHaveAttribute("aria-label", /hand up showing rock/);
  await ada.getByRole("button", { name: "Lower hand" }).click();
  await expect(seat(bo, "Ada")).not.toHaveAttribute("aria-label", /hand up/);
  await ada.getByRole("button", { name: "Raise hand" }).click();
  await expect(seat(bo, "Ada")).toHaveAttribute("aria-label", /hand up showing scissors/);
});
