// The final reveal on everyone's screen, and the next game. FR-034 and FR-035 of
// specs/003-remote-sessions.
import { addReminder, sessionFor, seat, sitDown, startDay, startNight } from "./board";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];

test("everyone watches the reveal, and plays again", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await startDay(page);
  const hals = (await seat(page, "Hal").getAttribute("aria-label"))!.split(", ")[1];
  await addReminder(ada, "Hal", "Odd", { custom: true });
  await expect(seat(ada, "Hal")).toHaveAttribute("aria-label", /reminder tokens: Odd/);
  await ada.keyboard.press("Escape");
  await page.getByRole("button", { name: "End game" }).click();
  await page.getByRole("button", { name: "Good won" }).click();
  for (const them of [ada, wes]) {
    await expect(them.getByRole("heading", { name: "The final reveal" })).toBeVisible();
    await expect(them.getByRole("button", { name: /^(Raise|Lower) hand/ })).toHaveCount(0);
    await expect(seat(them, "Hal")).toHaveAttribute("aria-label", "Hal, not revealed yet");
    await expect(them.getByRole("button", { name: /Reveal|reveal the winner|Cancel/ })).toHaveCount(0);
    // Pressing a token does nothing for them, so it doesn't look as if it would.
    await expect(seat(them, "Hal")).toHaveCSS("cursor", "default");
    await expect(seat(them, "Hal")).toHaveText("Hal", { useInnerText: true });
  }
  await expect(page.getByRole("button", { name: "Reveal Hal" })).toHaveCSS("cursor", "pointer");
  await page.getByRole("button", { name: "Reveal Hal" }).click();
  for (const them of [ada, wes]) await expect(seat(them, "Hal")).toHaveAttribute("aria-label", `Hal, ${hals}`);
  // Nothing says who won yet.
  for (const them of [ada, wes]) await expect(them.getByText("has won")).toHaveCount(0);
  await page.getByRole("button", { name: "Reveal the winner" }).click();
  for (const them of [ada, wes]) await expect(them.getByText("has won")).toBeVisible();
  await page.getByRole("button", { name: "End game" }).click();
  await expect(seat(wes, "Cy")).toHaveAttribute("aria-label", /^Cy, \w+/);
  // Everyone is back at the board, now with every character, and their own notes.
  for (const them of [page, ada, wes]) {
    await expect(them.getByRole("region", { name: "The circle" })).toBeVisible();
    await expect(them.getByRole("heading", { name: "In between games" })).toBeVisible();
    await expect(them.getByText("has won")).toBeVisible();
  }
  await expect(seat(ada, "Hal")).toHaveAttribute("aria-label", `Hal, ${hals}, empty, reminder tokens: Odd`);
  await seat(ada, "Hal").click();
  await expect(seat(ada, "Hal")).toHaveAttribute("aria-pressed", "true");
  await expect(ada.getByLabel("Character", { exact: true })).toHaveCount(0);
  // With nothing to do about a seat, nothing opens beside it. The deal is random,
  // and a character that goes with another in play still has its rules shown.
  await seat(ada, "Dee").click();
  await expect(seat(ada, "Dee")).toHaveAttribute("aria-pressed", "true");
  await expect(ada.locator(".popover:visible:not(:has(.pair-notes))")).toHaveCount(0);
  await expect(ada.locator(".popover:not(:has(.pair-notes)) + .popover-tip:visible")).toHaveCount(0);
  await expect(wes.getByRole("button", { name: "Ask to see the board" })).toHaveCount(0);

  // Another game is set up over this one, which stays until it is cleared.
  await page.getByRole("button", { name: "Start another game" }).click();
  await expect(page.getByRole("heading", { name: "Characters in play" })).toBeVisible();
  await expect(seat(page, "Hal")).not.toHaveAttribute("aria-label", /no character/);
  await page.getByRole("button", { name: "Circle", exact: true }).click();
  await page.getByRole("button", { name: "Clear the board" }).click();
  await page.getByRole("button", { name: "Do it anyway" }).click();
  for (const them of [page, ada, wes]) await expect(them.getByRole("heading", { name: "Between games" })).toBeVisible();
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", "Ada, your seat");
  await expect(seat(page, "Hal")).toHaveAttribute("aria-label", "Hal, no character, empty");
});

test("someone who really was another character is revealed as that one", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await startNight(page);
  const played = (await seat(page, "Bo").getAttribute("aria-label"))!.split(", ")[1];
  await addReminder(page, "Bo", /^Is the Understudy/, { others: true });
  await page.keyboard.press("Escape");
  await expect(seat(page, "Bo")).toHaveAttribute("aria-label", new RegExp(`^Bo, ${played}`));
  await page.getByRole("button", { name: "End game" }).click();
  await page.getByRole("button", { name: "Good won" }).click();
  await page.getByRole("button", { name: "Reveal Bo" }).click();
  for (const them of [page, wes]) {
    await expect(seat(them, "Bo")).toHaveAttribute("aria-label", `Bo, Understudy, played as ${played}`);
    await expect(them.getByText(`Played as ${played}`)).toBeVisible();
  }
  await page.getByRole("button", { name: "End game" }).click();
  for (const them of [page, wes]) {
    await expect(them.getByRole("heading", { name: "In between games" })).toBeVisible();
    await expect(seat(them, "Bo")).toHaveAttribute("aria-label", /^Bo, Understudy/);
  }
});
