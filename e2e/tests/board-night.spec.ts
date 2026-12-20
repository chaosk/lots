import { addReminder, choose, deal, goOn, markDead, popover, reminder, sessionFor, seat, setCharacter, showTab, startNight } from "./board";
import { expect, test } from "./support";

test("the night is run in the order of the files", async ({ page, address }) => {
  await sessionFor(page, address);
  // So that the test knows who is who.
  await showTab(page, "Mutators");
  await page.getByRole("button", { name: /^Calm Seas / }).click();
  await deal(page, { sends: true });
  await setCharacter(page, "Ada", "Lampkeeper");
  await setCharacter(page, "Bo", "Fogsinger");
  await page.keyboard.press("Escape");
  await showTab(page, "Characters");
  await page.getByRole("button", { name: "Assign again" }).click();
  await expect(seat(page, "Bo")).toHaveAttribute("aria-label", "Bo, Fogsinger");
  await page.getByRole("button", { name: "Go to night" }).click();

  // Tonight's order stays closed until someone opens it.
  await expect(page.locator(".standing")).toContainText("Night 1");
  const first = page.getByRole("region", { name: "First night" });
  await expect(first).toHaveCount(0);
  await page.keyboard.press("o");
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
  // Characters that nobody has are listed too. It is a list to read, with nothing to tick.
  await expect(first.getByRole("checkbox")).toHaveCount(0);
  await steps.filter({ hasText: "Lampkeeper" }).getByRole("button", { name: "Ada" }).click();
  await expect(popover(page, "Ada")).toBeVisible();
  await page.keyboard.press("Escape");
  // The wide sheet lies over part of the circle.
  await markDead(page, "Ada", { keyboard: true });
  await expect(steps.filter({ hasText: "Lampkeeper" })).toContainText("Died, secret");

  // Whoever has it open keeps it by day, and then sees the order of the next night.
  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(page.locator(".standing")).toContainText("Day 1");
  await expect(first).toBeVisible();
  await goOn(page, "Night 2");
  const other = page.getByRole("region", { name: "Other nights" });
  await expect(other.getByRole("listitem").filter({ hasText: "Saboteur" })).toBeVisible();
  await expect(first).toHaveCount(0);
});

test("reminder tokens are added, turned, rewritten and removed", async ({ page, address }) => {
  await sessionFor(page, address);
  await startNight(page);
  await addReminder(page, "Cy", /Watched Lampkeeper$/);
  await addReminder(page, "Cy", "Asked twice", { custom: true });
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /reminder tokens: Watched, Asked twice$/);
  await page.keyboard.press("Escape");
  // Upside down, it doesn't count for now.
  await reminder(page, "Watched, Lampkeeper");
  await page.getByRole("button", { name: "Turn Watched upside down" }).click();
  await expect(page.getByRole("button", { name: "Watched, Lampkeeper, upside down" })).toBeVisible();
  // Words of one's own can be put right.
  await reminder(page, "Asked twice");
  await page.getByRole("button", { name: "Edit Asked twice" }).click();
  const dialog = page.getByRole("dialog", { name: "Reminder token" });
  await dialog.getByLabel("What it says").fill("Asked three times");
  await dialog.getByRole("button", { name: "Save" }).click();
  await reminder(page, "Asked three times");
  await page.getByRole("button", { name: "Remove Asked three times" }).click();
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /reminder tokens: Watched$/);
  // Also from a character that nobody has, or found by searching.
  await addReminder(page, "Dee", /Bell rung Bellringer$/, { others: true });
  await expect(seat(page, "Dee")).toHaveAttribute("aria-label", /reminder tokens: Bell rung$/);
  await choose(page, "Eli");
  await page.getByRole("button", { name: "Add a reminder token to Eli" }).click();
  await dialog.getByLabel("Search every reminder token").fill("bell");
  await expect(dialog.getByRole("button", { name: /Watched/ })).toHaveCount(0);
  await dialog.getByRole("button", { name: /Bell rung Bellringer$/ }).click();
  // There is one of it, so it moves.
  await expect(seat(page, "Eli")).toHaveAttribute("aria-label", /reminder tokens: Bell rung$/);
  await expect(seat(page, "Dee")).not.toHaveAttribute("aria-label", /reminder tokens/);

  // Unless the storyteller wants it in several places.
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Settings" }).click();
  const settings = page.getByRole("dialog", { name: "Settings" });
  await settings.getByRole("tab", { name: "Game" }).click();
  await settings.getByLabel("The same reminder token in several places").check();
  await page.keyboard.press("Escape");
  await expect(settings).toBeHidden();
  await addReminder(page, "Dee", /Bell rung Bellringer$/, { others: true });
  await expect(seat(page, "Dee")).toHaveAttribute("aria-label", /reminder tokens: Bell rung$/);
  await expect(seat(page, "Eli")).toHaveAttribute("aria-label", /reminder tokens: Bell rung$/);
});

test("deaths at night stay secret until they are announced", async ({ page, address }) => {
  await sessionFor(page, address);
  await startNight(page);
  const secret = /death not announced/;
  await page.getByRole("button", { name: "Mark dead: Cy" }).click();
  const cause = page.getByRole("region", { name: "Cause of death" });
  await cause.getByRole("button", { name: /Lost Saboteur$/ }).click();
  await expect(cause).toHaveCount(0);
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /death not announced, reminder tokens: Lost$/);

  await page.getByRole("button", { name: "Mark dead: Dee" }).click();
  await cause.getByRole("button", { name: "Skip" }).click();
  await page.getByRole("button", { name: "Take the death back: Dee" }).click();
  await expect(seat(page, "Dee")).not.toHaveAttribute("aria-label", secret);
  const alive = page.locator(".standing");
  await expect(alive).toContainText("8/8 alive");

  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", secret);
  await expect(alive).toContainText("8/8 alive");
  // Announcing it takes the reminder token of its cause away.
  await page.getByRole("button", { name: "Announce death: Cy" }).click();
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /, dead/);
  await expect(seat(page, "Cy")).not.toHaveAttribute("aria-label", /reminder tokens/);
  await expect(alive).toContainText("7/8 alive");

  // By day everyone sees it at once.
  await page.getByRole("button", { name: "Mark dead: Eli" }).click();
  await expect(alive).toContainText("6/8 alive");
  await expect(seat(page, "Eli")).not.toHaveAttribute("aria-label", secret);
});

test("the way back is open for half a minute, unless something has happened since", async ({ page, address }) => {
  await page.clock.install();
  await sessionFor(page, address);
  await startNight(page);
  const standing = page.locator(".standing");
  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(standing).toContainText("Day 1");
  // Too soon for a day to have passed, so it is the same night as before.
  await page.getByRole("button", { name: "Go to night" }).click();
  await expect(standing).toContainText("Night 1");

  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(standing).toContainText("Day 1");
  await page.clock.fastForward(31_000);
  await page.getByRole("button", { name: "Go to night" }).click();
  await expect(standing).toContainText("Night 2");
});
