import { deal, sessionFor, seat, startNight } from "./board";
import { expect, test } from "./support";

test("C shows the characters on the script, then their text, then hides them", async ({ page, address }) => {
  await sessionFor(page, address);
  const sheet = page.getByRole("region", { name: "Characters", exact: true });
  await expect(sheet).toHaveCount(0);
  await page.keyboard.press("c");
  // Its tab says what it is.
  await expect(sheet.getByRole("heading").first()).toHaveText("Crew");
  await expect(sheet.getByRole("listitem").filter({ hasText: "Lampkeeper" })).toBeVisible();
  await expect(sheet.getByRole("paragraph")).toHaveCount(0);
  await page.keyboard.press("c");
  await expect(sheet.getByRole("paragraph").first()).toBeVisible();
  await page.keyboard.press("c");
  await expect(sheet).toHaveCount(0);

  // The same without a keyboard.
  const tab = page.getByRole("group", { name: "Sheets" }).getByRole("button", { name: "Characters" });
  await tab.click();
  await expect(tab).toHaveAttribute("aria-expanded", "true");
  await sheet.getByText("Lampkeeper").click();
  await expect(sheet.getByRole("paragraph").first()).toBeVisible();
  await expect(sheet.getByRole("button")).toHaveCount(0);
  await sheet.getByText("Lampkeeper").click();
  await expect(sheet).toHaveCount(0);
});

test("a night's sheet names who has each character", async ({ page, address }) => {
  await sessionFor(page, address);
  const tabs = page.getByRole("group", { name: "Sheets" });
  const first = page.getByRole("region", { name: "First night" });
  const fogsinger = first.getByRole("listitem").filter({ hasText: "Fogsinger" });
  await tabs.getByRole("button", { name: "First night" }).click();
  await expect(fogsinger).toHaveClass(/absent/);
  await expect(fogsinger.getByRole("button")).toHaveCount(0);

  await deal(page);
  const name = await fogsinger.getByRole("button").innerText();
  await expect(seat(page, name)).toHaveAttribute("aria-label", `${name}, Fogsinger`);
  await expect(fogsinger).not.toHaveClass(/absent/);
  // There is nothing to tick off before the night.
  await expect(first.getByRole("checkbox")).toHaveCount(0);

  await page.getByRole("button", { name: "Start the first night" }).click();
  // It opens as it was left, with names only, so the second press closes it.
  await tabs.getByRole("button", { name: "First night" }).click();
  await tabs.getByRole("button", { name: "First night" }).click();
  await expect(first).toHaveCount(0);
  await page.keyboard.press("o");
  await expect(first.getByRole("checkbox", { name: "Fogsinger" })).toBeVisible();

  // Looking something up doesn't lose it for the next night.
  await page.keyboard.press("c");
  await expect(first).toHaveCount(0);
  await page.getByRole("button", { name: "Start day 1" }).click();
  await expect(page.getByRole("region", { name: "Characters", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Start night 2" }).click();
  await expect(page.getByRole("region", { name: "Other nights" })).toBeVisible();
});

test("O shows the order of tonight or the next night", async ({ page, address }) => {
  await sessionFor(page, address);
  const first = page.getByRole("region", { name: "First night" });
  const other = page.getByRole("region", { name: "Other nights" });
  await page.keyboard.press("o");
  await expect(first).toBeVisible();
  await expect(first.getByRole("paragraph")).toHaveCount(0);
  await page.keyboard.press("o");
  await expect(first.getByRole("paragraph").first()).toBeVisible();
  await page.keyboard.press("o");
  await expect(first).toHaveCount(0);

  await startNight(page);
  await expect(first).toBeVisible();
  await page.getByRole("button", { name: "Start day 1" }).click();
  await expect(first).toHaveCount(0);
  await page.keyboard.press("o");
  await expect(other).toBeVisible();
  await page.getByRole("button", { name: "Start night 2" }).click();
  await expect(other.getByRole("checkbox").first()).toBeVisible();
});

test("the corner shows how the game stands", async ({ page, address }) => {
  await sessionFor(page, address);
  const alive = page.getByRole("button", { name: "8 of 8 players alive" });
  const usual = page.getByRole("tooltip");
  await expect(usual).toHaveCount(0);
  await expect(page.locator(".standing")).not.toContainText("since");
  await alive.focus();
  await expect(usual).toContainText("Usual characters for 8 players");
  await expect(usual).toContainText(/\d \/ \d/);
  await alive.blur();
  await expect(usual).toHaveCount(0);
  await alive.hover();
  await expect(usual).toBeVisible();
  await startNight(page);
  await expect(page.locator(".standing")).toContainText(/Night 1 \(since \d\d:\d\d\)/);
});
