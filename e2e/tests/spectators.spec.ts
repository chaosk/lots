// What spectators have: the board, if a storyteller agrees. FR-043 to FR-046 of
// specs/003-remote-sessions. Their chat is in text.spec.ts.
import { sessionFor, seat, sitDown, startNight } from "./board";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];

test("a spectator sees the board once a storyteller agrees, and can't change it", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await startNight(page);
  await wes.getByRole("button", { name: "Ask to see the board" }).click();
  await expect(wes.getByText("Waiting for a storyteller")).toBeVisible();
  await wes.getByRole("button", { name: "Stop asking" }).click();
  await expect(page.getByRole("button", { name: "Show it" })).toHaveCount(0);
  await wes.getByRole("button", { name: "Ask to see the board" }).click();
  await page.getByRole("button", { name: "Show it" }).click();

  const board = await seat(page, "Hal").getAttribute("aria-label");
  await expect(seat(wes, "Hal")).toHaveAttribute("aria-label", board!);
  await seat(page, "Hal").click();
  await page.getByRole("button", { name: "Mark dead" }).click();
  await expect(seat(wes, "Hal")).toHaveAttribute("aria-label", /death not announced/);
  await seat(wes, "Hal").click();
  for (const name of ["Setup", "Mark dead", "Bring back to life", "Take the death back", "Go to day", "Remove"]) {
    await expect(wes.getByRole("button", { name, exact: true })).toHaveCount(0);
  }
  await wes.getByRole("button", { name: "Close", exact: true }).click();
  await wes.keyboard.press("t");
  await expect(wes.getByText("Others here can't see the board")).toBeVisible();

  // After that they can't play, even without it.
  await page.getByRole("button", { name: "Session", exact: true }).click();
  const session = page.getByRole("dialog", { name: "This session" });
  await session.getByText("Wes", { exact: true }).click();
  await session.getByRole("button", { name: "Stop showing the board" }).click();
  await expect(seat(wes, "Hal")).toHaveAttribute("aria-label", "Hal, sit here");
  await seat(wes, "Hal").click();
  await expect(wes.getByText("you can't play until the next game")).toBeVisible();
});
