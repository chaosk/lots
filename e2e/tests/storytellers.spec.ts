// Several storytellers. FR-031 to FR-033 of specs/003-remote-sessions.
import type { Page } from "@playwright/test";
import { markDead, seat, sessionFor, sitDown, startNight } from "./board";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];

async function session(page: Page) {
  await page.getByRole("button", { name: /^Session,/ }).click();
  return page.getByRole("dialog", { name: "This session" });
}

test("a storyteller invites another, and steps down", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await startNight(page);
  let people = await session(page);
  await people.getByRole("button", { name: "Invite as storyteller: Ada" }).click();
  await expect(people.getByText("Player, invited to be a storyteller")).toBeVisible();
  await ada.getByRole("button", { name: "Become a storyteller" }).click();
  await expect(people.getByText("Storyteller", { exact: true })).toBeVisible();
  await page.keyboard.press("Escape");

  // Both have the same board, and either can change it.
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", /^Ada, (?!your seat)/);
  const hal = await seat(page, "Hal").getAttribute("aria-label");
  await expect(seat(ada, "Hal")).toHaveAttribute("aria-label", hal!);
  await markDead(ada, "Cy");
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /death not announced/);

  people = await session(page);
  await people.getByRole("button", { name: "Step down: Robin" }).click();
  await expect(page.getByRole("button", { name: "Setup", exact: true })).toHaveCount(0);
  // What they saw stays in front of them.
  await expect(seat(page, "Hal")).toHaveAttribute("aria-label", hal!);
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /death not announced/);
});

test("the only storyteller steps down, and a player takes it on", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  // A storyteller steps down from their own token.
  const tellers = page.getByRole("list", { name: "Storytellers" });
  await tellers.getByRole("button", { name: "You, the storyteller" }).click();
  await tellers.getByRole("button", { name: "Step down" }).click();
  await expect(page.getByRole("button", { name: "Setup", exact: true })).toHaveCount(0);
  // Anyone may take it on, from the outline in their place.
  const become = (them: Page) => them.getByRole("button", { name: "Become the storyteller" });
  await expect(become(page)).toBeVisible();
  await become(ada).click();
  await expect(ada.getByRole("button", { name: "Setup", exact: true })).toBeVisible();
  await expect(become(page)).toHaveCount(0);
});

test("a storyteller who is disconnected doesn't keep others from taking it on", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  const become = ada.getByRole("button", { name: "Become the storyteller" });
  await expect(become).toHaveCount(0);
  await page.close();
  await become.click();
  await expect(ada.getByRole("button", { name: "Setup", exact: true })).toBeVisible();
});

test("an invitation can be turned down", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  const people = await session(page);
  await people.getByRole("button", { name: "Invite as storyteller: Ada" }).click();
  await ada.getByRole("button", { name: "No, thanks" }).click();
  await expect(people.getByRole("button", { name: "Invite as storyteller" })).toBeVisible();
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", /your seat/);
});
