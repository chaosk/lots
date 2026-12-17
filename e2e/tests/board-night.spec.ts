import { deal, goOn, sessionFor, seat, showTab, startNight } from "./board";
import { expect, test } from "./support";

test("the night is run in the order of the files", async ({ page, address }) => {
  await sessionFor(page, address);
  // So that the test knows who is who.
  await showTab(page, "Mutators");
  await page.getByRole("button", { name: /^Calm Seas / }).click();
  await deal(page);
  await page.getByRole("combobox", { name: "Ada" }).selectOption({ label: "Lampkeeper" });
  await page.getByRole("combobox", { name: "Bo" }).selectOption({ label: "Fogsinger" });
  await page.getByRole("button", { name: "Assign again" }).click();
  await expect(seat(page, "Bo")).toHaveAttribute("aria-label", "Bo, Fogsinger");
  await page.getByRole("button", { name: "Go to night" }).click();

  // Tonight's sheet opens by itself.
  const first = page.getByRole("region", { name: "First night" });
  const steps = first.getByRole("listitem");
  await expect(steps.first()).toBeVisible();
  const names = await steps.locator("strong").allInnerTexts();
  expect(names.indexOf("Fogsinger")).toBeGreaterThan(-1);
  expect(names.indexOf("Fogsinger")).toBeLessThan(names.indexOf("Lampkeeper"));
  // The Saboteur does nothing on the first night.
  expect(names).not.toContain("Saboteur");
  const fogsinger = steps.filter({ hasText: "Fogsinger" });
  await expect(fogsinger).toContainText("Bo");
  await expect(page.getByText("The Fogsinger picks a player.")).toHaveCount(0);
  await first.locator(".absent").first().click();
  await expect(fogsinger).toContainText("The Fogsinger picks a player.");
  // Characters that nobody has are listed too, with nothing to tick.
  const due = await steps.getByRole("checkbox").count();
  expect(due).toBeLessThan(names.length);

  // Ticking a step isn't a press on the sheet, which would close it.
  await page.getByRole("checkbox", { name: "Fogsinger" }).check();
  await expect(first).toBeVisible();
  await expect(first.getByRole("checkbox", { checked: false })).toHaveCount(due - 1);
  await page.reload();
  await expect(page.getByRole("checkbox", { name: "Fogsinger" })).toBeChecked();
  await steps.filter({ hasText: "Lampkeeper" }).getByRole("button", { name: "Ada" }).click();
  await expect(page.getByRole("heading", { name: "Ada" })).toBeVisible();

  await page.getByRole("button", { name: "Close" }).click();
  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(first).toHaveCount(0);
  await goOn(page, "Night 2");
  await expect(page.getByRole("checkbox", { name: "Fogsinger" })).not.toBeChecked();
  const other = page.getByRole("region", { name: "Other nights" });
  await expect(other.getByRole("listitem").filter({ hasText: "Saboteur" })).toBeVisible();
});

test("markers are added, moved and removed", async ({ page, address }) => {
  await sessionFor(page, address);
  await startNight(page);
  await seat(page, "Cy").click();
  await page.getByRole("button", { name: "Watched Lampkeeper" }).click();
  await page.getByRole("textbox", { name: "A marker of your own" }).fill("Asked twice");
  await page.getByRole("button", { name: "Add", exact: true }).click();
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /markers: Watched, Asked twice$/);
  await page.getByLabel("Move Watched to").selectOption({ label: "Dee" });
  await expect(seat(page, "Dee")).toHaveAttribute("aria-label", /markers: Watched$/);
  await page.getByRole("button", { name: "Remove Asked twice" }).click();
  await expect(seat(page, "Cy")).not.toHaveAttribute("aria-label", /markers/);
  // Also from a character that nobody has.
  await page.getByText("Markers of characters not in play").click();
  await page.getByRole("button", { name: "Bell rung Bellringer" }).click();
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /markers: Bell rung$/);
});

test("deaths at night stay secret until they are announced", async ({ page, address }) => {
  await sessionFor(page, address);
  await startNight(page);
  const secret = /death not announced/;
  await seat(page, "Cy").click();
  await page.getByRole("button", { name: "Mark dead" }).click();
  const cause = page.getByRole("region", { name: "Cause of death" });
  await cause.getByRole("button", { name: "Lost Saboteur" }).click();
  await expect(cause).toHaveCount(0);
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /death not announced, markers: Lost$/);

  await page.getByRole("button", { name: "Close" }).click();
  await seat(page, "Dee").click();
  await page.getByRole("button", { name: "Mark dead" }).click();
  await cause.getByRole("button", { name: "Skip" }).click();
  await page.getByRole("button", { name: "Take the death back" }).click();
  await expect(seat(page, "Dee")).not.toHaveAttribute("aria-label", secret);
  await expect(page.getByText("8 of 8 players alive")).toBeVisible();

  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", secret);
  await expect(page.getByText("8 of 8 players alive")).toBeVisible();
  await page.getByRole("button", { name: "Announce Cy" }).click();
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /, dead/);
  await expect(page.getByText("7 of 8 players alive")).toBeVisible();

  // By day everyone sees it at once.
  await seat(page, "Eli").click();
  await page.getByRole("button", { name: "Mark dead" }).click();
  await expect(page.getByText("6 of 8 players alive")).toBeVisible();
  await expect(seat(page, "Eli")).not.toHaveAttribute("aria-label", secret);
});

test("the way back is open for half a minute, unless something has happened since", async ({ page, address }) => {
  await page.clock.install();
  await sessionFor(page, address);
  await startNight(page);
  const standing = page.locator(".standing");
  const step = page.getByRole("checkbox", { name: "Fogsinger" });
  await step.check();
  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(standing).toContainText("Day 1");
  // Too soon for a day to have passed, so it is the same night as before.
  await page.getByRole("button", { name: "Go to night" }).click();
  await expect(standing).toContainText("Night 1");
  await expect(step).toBeChecked();

  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(standing).toContainText("Day 1");
  await page.clock.fastForward(31_000);
  await page.getByRole("button", { name: "Go to night" }).click();
  await expect(standing).toContainText("Night 2");
  await expect(step).not.toBeChecked();
});
