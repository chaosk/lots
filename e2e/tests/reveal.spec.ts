// The final reveal on everyone's screen, and the next game. FR-034 and FR-035 of
// specs/003-remote-sessions.
import { sessionFor, seat, sitDown, startDay } from "./board";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];

test("everyone watches the reveal, and plays again", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await startDay(page);
  const hals = (await seat(page, "Hal").getAttribute("aria-label"))!.split(", ")[1];
  await seat(ada, "Hal").click();
  await ada.getByLabel("A marker of your own").fill("Odd");
  await ada.getByRole("button", { name: "Add", exact: true }).click();
  await expect(seat(ada, "Hal")).toHaveAttribute("aria-label", /markers: Odd/);
  await ada.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("button", { name: "End game" }).click();
  await page.getByRole("button", { name: "Good won" }).click();
  for (const them of [ada, wes]) {
    await expect(them.getByRole("heading", { name: "The final reveal" })).toBeVisible();
    await expect(seat(them, "Hal")).toHaveAttribute("aria-label", "Hal, not revealed yet");
    await expect(them.getByRole("button", { name: /Reveal|reveal the winner|Cancel/ })).toHaveCount(0);
  }
  await page.getByRole("button", { name: "Reveal Hal" }).click();
  for (const them of [ada, wes]) await expect(seat(them, "Hal")).toHaveAttribute("aria-label", `Hal, ${hals}`);
  // Nothing says who won yet.
  for (const them of [ada, wes]) await expect(them.getByText("has won")).toHaveCount(0);
  await page.getByRole("button", { name: "Reveal the winner" }).click();
  for (const them of [ada, wes]) await expect(them.getByText("has won")).toBeVisible();
  await page.getByRole("button", { name: "Show everything and end the game" }).click();
  await expect(seat(wes, "Cy")).toHaveAttribute("aria-label", /^Cy, \w+/);
  // Everyone is back at the board, now with every character, and their own notes.
  for (const them of [page, ada, wes]) {
    await expect(them.getByRole("region", { name: "The circle" })).toBeVisible();
    await expect(them.getByRole("heading", { name: "The game has ended" })).toBeVisible();
    await expect(them.getByText("has won")).toBeVisible();
  }
  await expect(seat(ada, "Hal")).toHaveAttribute("aria-label", `Hal, ${hals}, empty, markers: Odd`);
  await seat(ada, "Hal").click();
  await expect(ada.getByRole("heading", { name: "Hal", exact: true })).toBeVisible();
  await expect(ada.getByLabel("Character", { exact: true })).toHaveCount(0);
  await expect(wes.getByRole("button", { name: "Ask to see the board" })).toHaveCount(0);

  await page.getByRole("button", { name: "Start another game" }).click();
  await page.getByRole("button", { name: "Do it anyway" }).click();
  for (const them of [page, ada, wes]) await expect(them.getByRole("heading", { name: "Setting up" })).toBeVisible();
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", "Ada, your seat");
  await expect(seat(page, "Hal")).toHaveAttribute("aria-label", "Hal, no character, empty");
});
