// What spectators have: a chat that players don't know about, and the board if
// a storyteller agrees. FR-036, FR-037 and FR-043 to FR-046 of
// specs/003-remote-sessions.
import { sessionFor, seat, sitDown, startNight } from "./board";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];

test("spectators and storytellers write to each other, and players know nothing of it", async ({
  page,
  address,
  guest,
}) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await expect(page.getByRole("button", { name: /^Spectators/ })).toHaveCount(0);
  const [wes, xan] = [await guest("Wes"), await guest("Xan")];
  for (const them of [wes, xan]) {
    await them.goto(`/sessions/${code}`);
    await expect(seat(them, "Ada")).toBeVisible();
    await them.keyboard.press("s");
  }
  await wes.getByRole("textbox", { name: "Message" }).fill("Who do you <b>trust</b>?");
  await wes.keyboard.press("Enter");
  for (const them of [wes, xan]) await expect(them.getByRole("log")).toContainText("Who do you <b>trust</b>?");
  await expect(page.getByRole("button", { name: "Spectators 1 new" })).toBeVisible();
  await page.keyboard.press("s");
  await expect(page.getByRole("log")).toContainText("Wes");
  await expect(page.getByRole("button", { name: "Spectators", exact: true })).toBeVisible();
  await page.getByRole("textbox", { name: "Message" }).fill("Not me");
  await page.getByRole("button", { name: "Send", exact: true }).click();
  await expect(xan.getByRole("log")).toContainText("Not me");
  await expect(ada.getByRole("button", { name: /^Spectators/ })).toHaveCount(0);
  await ada.keyboard.press("s");
  await expect(ada.getByRole("log")).toHaveCount(0);

  // Sitting down closes it.
  await seat(wes, "Seat 2").click();
  await expect(seat(wes, "Wes")).toHaveAttribute("aria-label", /your seat/);
  await expect(wes.getByRole("log")).toHaveCount(0);
  await expect(wes.getByRole("button", { name: /^Spectators/ })).toHaveCount(0);
  await seat(wes, "Wes").click();
  await wes.getByRole("button", { name: "Leave your seat" }).click();
  await wes.getByRole("button", { name: /^Spectators/ }).click();
  await expect(wes.getByRole("log")).toContainText("Not me");
});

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
  for (const name of ["Setup", "Mark dead", "Bring back to life", "Take the death back", "Start day 1", "Remove"]) {
    await expect(wes.getByRole("button", { name, exact: true })).toHaveCount(0);
  }
  await wes.getByRole("button", { name: "Close", exact: true }).click();
  await wes.keyboard.press("s");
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
