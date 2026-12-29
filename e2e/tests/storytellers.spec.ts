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

  // The circle isn't drawn again.
  await seat(page, "Cy").evaluate((element) => Object.assign(element, { kept: true }));
  people = await session(page);
  await people.getByRole("button", { name: "Step down: Robin" }).click();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: "Setup", exact: true })).toHaveCount(0);
  // What they saw stays in front of them.
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /death not announced/);
  expect(await seat(page, "Cy").evaluate((element) => "kept" in element)).toBe(true);
  // A free seat can be taken, though they saw its token.
  await seat(page, "Seat 2").click();
  await expect(seat(page, "Robin")).toHaveAttribute("aria-label", /your seat/);
});

test("the only storyteller steps down, and a player takes it on", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  // A storyteller steps down from their own token.
  const tellers = page.getByRole("list", { name: "Storytellers" });
  // The token doesn't reach over their name, where its marks are.
  await tellers.locator(".player").scrollIntoViewIfNeeded();
  const covered = await tellers.locator(".player").evaluate((plate) => {
    const box = plate.getBoundingClientRect();
    const top = document.elementFromPoint(box.left + box.width / 2, box.top + 1);
    return !plate.contains(top);
  });
  expect(covered).toBe(false);
  // Setting up, the seats can be moved around.
  await expect(page.locator(".ring.editing")).toHaveCount(1);
  await tellers.getByRole("button", { name: "You, the storyteller" }).click();
  await tellers.getByRole("button", { name: "Step down" }).click();
  await expect(page.getByRole("button", { name: "Setup", exact: true })).toHaveCount(0);
  // The controls close with it, and the seats stay where they are.
  await expect(page.getByRole("group", { name: "Show" }).locator('[aria-pressed="true"]')).toHaveCount(0);
  await expect(page.locator(".ring.editing")).toHaveCount(0);
  // Anyone may take it on, from the outline in their place.
  const outline = (them: Page) => them.getByRole("button", { name: "Nobody is the storyteller" });
  const become = (them: Page) => them.getByRole("button", { name: "Become the storyteller" });
  await expect(outline(page)).toBeVisible();
  await outline(ada).click();
  await become(ada).click();
  await expect(ada.getByRole("button", { name: "Setup", exact: true })).toBeVisible();
  await expect(outline(page)).toHaveCount(0);
});

test("a storyteller who is disconnected doesn't keep others from taking it on", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  const outline = ada.getByRole("button", { name: "Nobody is the storyteller" });
  await expect(outline).toHaveCount(0);
  await page.close();
  await outline.click();
  await ada.getByRole("button", { name: "Become the storyteller" }).click();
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
