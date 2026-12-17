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

test("the storyteller is told about a pair that is chosen, and in play", async ({ page, address }) => {
  await sessionFor(page, address);
  const side = page.getByRole("complementary");
  await showTab(page, "Characters");
  await page.getByRole("button", { name: "Gull Feeder", exact: true }).click();
  await expect(page.getByText("1 of 8 characters chosen")).toBeVisible();
  await expect(side.getByText(RULE)).toHaveCount(0);
  await page.getByRole("button", { name: "Mapmaker", exact: true }).click();
  await expect(side.getByText(RULE)).toBeVisible();
  for (const character of ["Gull Feeder", "Mapmaker"]) {
    await page.getByRole("button", { name: character, exact: true }).click();
  }
  await expect(side.getByText(RULE)).toHaveCount(0);

  await deal(page);
  await showTab(page, "Game");
  const rule = side.getByRole("listitem").filter({ hasText: NAMES });
  await expect(rule).toContainText("In play");
  const other = side.getByRole("listitem").filter({ hasText: "Smuggler and Understudy" });
  await expect(other).toBeVisible();
  await expect(other).not.toContainText("In play");

  const holder = (character: string) => page.locator(`[data-seat][aria-label$=", ${character}"]`);
  const nameOf = async (token: Locator) => (await token.getAttribute("aria-label"))!.split(", ")[0];
  // A seat's popover says it too.
  const about = page.locator(".popover");
  await holder("Mapmaker").click();
  await expect(about.getByText(RULE)).toBeVisible();
  await holder("Cook").click();
  await expect(page.getByRole("region", { name: await nameOf(holder("Cook")), exact: true })).toBeVisible();
  await expect(about.getByText(RULE)).toHaveCount(0);
});

test("the library shows all the pair rules a pack has", async ({ page, address }) => {
  await member(page, address);
  await page.goto("/library");
  await page.getByLabel("Import a rules pack from this device").setInputFiles(PACK);
  await expect(page.getByText("Imported “Lighthouse”")).toBeVisible();
  await page.getByRole("link", { name: "Lighthouse" }).click();
  const rules = page.locator("section", { has: page.getByRole("heading", { name: "Pair rules (3)" }) });
  await expect(rules.getByText("Bosun and Fogsinger")).toBeVisible();
  await expect(rules.getByRole("listitem")).toHaveCount(3);
});
