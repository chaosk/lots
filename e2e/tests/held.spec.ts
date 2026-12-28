// What storytellers hold: a character of their own, which some abilities give
// them, and reminder tokens. Players note their own guesses about it.
import type { Page } from "@playwright/test";
import { sessionFor, sitDown, startNight } from "./board";
import { expect, expectAccessible, test } from "./support";

// Eight, for the eight characters that `startNight` deals.
const SEATS = ["Seat 1", "Bo", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];

const robin = (page: Page) => page.getByRole("list", { name: "Storytellers" }).getByRole("listitem").first();

async function hold(page: Page, character: string) {
  await robin(page).hover();
  await page.getByRole("button", { name: /^(Choose a character for Robin|Robin's character: .*)$/ }).click();
  const dialog = page.getByRole("dialog", { name: "Choose a character" });
  await expect(dialog.getByRole("heading")).toHaveText("Select a character for Robin");
  await dialog.getByRole("searchbox").fill(character);
  await dialog.getByRole("button", { name: new RegExp(`^${character}( In play)?$`) }).click();
  await expect(dialog).toBeHidden();
}

async function remind(page: Page, text: string) {
  await robin(page).hover();
  await page.getByRole("button", { name: "Add a reminder token to Robin" }).click();
  const dialog = page.getByRole("dialog", { name: "Reminder token" });
  await dialog.getByRole("button", { name: "Custom" }).click();
  await dialog.getByLabel("What it says").fill(text);
  await dialog.getByRole("button", { name: "Add", exact: true }).click();
  await expect(dialog).toBeHidden();
}

test("a storyteller holds a character and reminder tokens, and players note their own", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await startNight(page);

  await hold(page, "Cook");
  await expect(page.getByRole("button", { name: "Robin's character: Cook. Change it" })).toBeVisible();
  await remind(page, "Took it");
  const tokens = (them: Page) => them.getByRole("list", { name: "Reminder tokens of Robin" }).getByRole("button");
  await expect(tokens(page)).toHaveAccessibleName("Took it");
  await expectAccessible(page);

  // Players see none of it, and keep their own notes.
  await expect(ada.getByRole("button", { name: /^Robin's character/ })).toHaveCount(0);
  await expect(tokens(ada)).toHaveCount(0);
  await hold(ada, "Mapmaker");
  await expect(ada.getByRole("button", { name: "Robin's character: Mapmaker. Change it" })).toBeVisible();
  await remind(ada, "Maybe");
  await expect(tokens(ada)).toHaveAccessibleName("Maybe");
  await expectAccessible(ada);
  await expect(page.getByRole("button", { name: "Robin's character: Cook. Change it" })).toBeVisible();
  await expect(tokens(page)).toHaveAccessibleName("Took it");
});

test("a storyteller's reminder tokens go on past the trays below", async ({ page, address }) => {
  // Short enough that the trays come up to just below the storyteller.
  await page.setViewportSize({ width: 1400, height: 560 });
  await sessionFor(page, address, SEATS);
  await startNight(page);
  for (const text of ["One", "Two", "Three", "Four"]) await remind(page, text);
  const tokens = page.getByRole("list", { name: "Reminder tokens of Robin" }).getByRole("button");
  await expect(tokens).toHaveCount(4);
});

