import { deal, member, PACK, sessionFor, showTab } from "./board";
import { expect, test } from "./support";

const RULE = "The Mapmaker counts a player followed by gulls as a Wrecker.";
const NAMES = "Gull Feeder and Mapmaker";

test("the characters sheet ends with the script's pair rules", async ({ page, address }) => {
  await sessionFor(page, address);
  const sheet = page.getByRole("region", { name: "Characters", exact: true });
  await page.keyboard.press("c");
  await expect(sheet.getByRole("heading", { name: "Pair rules" })).toBeVisible();
  await expect(sheet.getByText(NAMES)).toBeVisible();
  await expect(sheet.getByText(RULE)).toHaveCount(0);
  await page.keyboard.press("c");
  await expect(sheet.getByText(RULE)).toBeVisible();
  // The pack has this one, but one of its characters isn't on the script.
  await expect(sheet.getByText("Bosun and Fogsinger")).toHaveCount(0);

  // Nothing here changes with the game, so players can see it.
  const before = await sheet.innerText();
  await page.keyboard.press("c");
  await expect(sheet).toHaveCount(0);
  await deal(page);
  await page.keyboard.press("c");
  await page.keyboard.press("c");
  await expect(sheet.getByText(RULE)).toBeVisible();
  expect(await sheet.innerText()).toBe(before);
});

test("pair rules are on the characters sheet and nowhere else", async ({ page, address }) => {
  await sessionFor(page, address);
  // Not while choosing characters, even with both of a pair chosen.
  await showTab(page, "Characters");
  for (const character of ["Gull Feeder", "Mapmaker"]) {
    await page.getByRole("button", { name: character, exact: true }).click();
  }
  await expect(page.getByText("2 of 8 characters chosen")).toBeVisible();
  await expect(page.getByText(RULE)).toHaveCount(0);
  await expect(page.getByText(NAMES)).toHaveCount(0);
  for (const character of ["Gull Feeder", "Mapmaker"]) {
    await page.getByRole("button", { name: character, exact: true }).click();
  }

  // Nor in the game's details, or beside a seat, whoever is in play.
  await deal(page);
  await showTab(page, "Game");
  await expect(page.getByText(NAMES)).toHaveCount(0);
  const holder = page.locator('[data-seat][aria-label$=", Mapmaker"]');
  const name = (await holder.getAttribute("aria-label"))!.split(", ")[0];
  await holder.click();
  await expect(page.getByRole("region", { name, exact: true })).toBeVisible();
  await expect(page.locator(".popover").getByText(RULE)).toHaveCount(0);
});

test("the library shows all the pair rules a pack has", async ({ page, address }) => {
  await member(page, address);
  await page.goto("/library");
  await page.getByLabel("Import a rules pack from this device").setInputFiles(PACK);
  await expect(page.getByText("Imported “Lighthouse”")).toBeVisible();
  await page.getByRole("link", { name: "Lighthouse", exact: true }).click();
  const rules = page.locator("section", { has: page.getByRole("heading", { name: "Pair rules (3)" }) });
  await expect(rules.getByText("Bosun and Fogsinger")).toBeVisible();
  await expect(rules.getByRole("listitem")).toHaveCount(3);
});
