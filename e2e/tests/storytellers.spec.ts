// Several storytellers. FR-031 to FR-033 of specs/003-remote-sessions.
import type { Page } from "@playwright/test";
import { sessionFor, seat, sitDown, startNight } from "./board";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];

async function session(page: Page) {
  await page.getByRole("button", { name: "Session", exact: true }).click();
  return page.getByRole("dialog", { name: "This session" });
}

test("a storyteller invites another, and steps down", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await startNight(page);
  let people = await session(page);
  // Nobody else could run the game yet.
  await expect(people.getByRole("button", { name: "Step down" })).toHaveCount(0);
  await people.getByText("Ada", { exact: true }).click();
  await people.getByRole("button", { name: "Invite as storyteller" }).click();
  await expect(people.getByText("Player, invited to be a storyteller")).toBeVisible();
  await ada.getByRole("button", { name: "Become a storyteller" }).click();
  await expect(people.getByText("Storyteller", { exact: true })).toBeVisible();
  await page.keyboard.press("Escape");

  // Both have the same board, and either can change it.
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", /^Ada, (?!your seat)/);
  const hal = await seat(page, "Hal").getAttribute("aria-label");
  await expect(seat(ada, "Hal")).toHaveAttribute("aria-label", hal!);
  await seat(ada, "Cy").click();
  await ada.getByRole("button", { name: "Mark dead" }).click();
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /death not announced/);

  people = await session(page);
  await people.getByText("Robin", { exact: true }).click();
  await people.getByRole("button", { name: "Step down" }).click();
  await expect(page.getByRole("button", { name: "Setup", exact: true })).toHaveCount(0);
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", "Cy, sit here");
});

test("an invitation can be turned down", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  const people = await session(page);
  await people.getByText("Ada", { exact: true }).click();
  await people.getByRole("button", { name: "Invite as storyteller" }).click();
  await ada.getByRole("button", { name: "No, thanks" }).click();
  await expect(people.getByRole("button", { name: "Invite as storyteller" })).toBeVisible();
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", /your seat/);
});
