import { circle, goOn, nominate, openVote, sessionFor, seat, showTab, startDay, startNight, vote } from "./board";
import { expect, expectAccessible, test } from "./support";

test("votes are counted, and listed in the vote history", async ({ page, address }) => {
  await sessionFor(page, address);
  await startDay(page);
  const history = page.getByRole("dialog", { name: "Vote history" });
  const open = page.getByRole("button", { name: "Votes", exact: true });
  await open.click();
  await expect(history).toContainText("No nominations yet.");
  // Pressing beside it closes it, and pressing in it doesn't.
  await history.getByRole("heading").click();
  await expect(history).toBeVisible();
  await page.mouse.click(3, 3);
  await expect(history).toBeHidden();

  // Everything at the top fits on one line.
  const top = await page.locator(".bar").boundingBox();
  if (page.viewportSize()!.width >= 1280) expect(top!.height).toBeLessThan(60);

  await vote(page, "Ada", "Bo", ["Ada", "Cy", "Dee", "Eli"]);
  // The app only counts. Nothing is suggested, and nothing happens to anyone.
  await expect(page.locator(".middle, .side")).toHaveText([""]);
  await expect(page.getByText("8 of 8 players alive")).toBeVisible();
  await vote(page, "Cy", "Dee", ["Bo"]);

  // Breaking a usual rule takes one more tap.
  await nominate(page, "Ada", "Gus");
  await expect(page.getByText("Ada has already nominated today.")).toBeVisible();
  await page.getByRole("button", { name: "Do it anyway" }).click();
  await expect(page.getByRole("heading", { name: "Ada nominated Gus" })).toBeVisible();
  await page.getByRole("button", { name: "Cancel it" }).click();

  // There was a vote today, so this goes on and not back, however soon it is.
  await page.getByRole("button", { name: "Go to night" }).click();
  await expect(page.locator(".standing")).toContainText("Night 2");
  await goOn(page, "Day 2");
  await vote(page, "Ada", "Bo", ["Hal"]);
  await open.click();
  const cells = history.getByRole("row").evaluateAll((rows) =>
    rows.map((row) => [...row.children].map((cell) => cell.textContent!.replace(/^\d\d:\d\d$/, "time"))),
  );
  expect(await cells).toEqual([
    ["Time", "Nominator", "Nominee", "Type", "Votes", "Needed", "Voters"],
    ["Day 2"],
    ["time", "Ada", "Bo", "Execution", "1", "4", "Hal"],
    ["Day 1"],
    ["time", "Ada", "Bo", "Execution", "4", "4 ✓", "Ada, Cy, Dee, Eli"],
    ["time", "Cy", "Dee", "Execution", "1", "4", "Bo"],
  ]);
  await expectAccessible(page);
  await page.keyboard.press("Escape");
  await expect(history).toHaveCount(0);
});

test("a traveller is exiled by everyone, at no cost", async ({ page, address }) => {
  await sessionFor(page, address);
  await startNight(page);
  await seat(page, "Cy").click();
  await page.getByRole("button", { name: "Mark dead" }).click();
  await page.getByRole("button", { name: "Go to day" }).click();
  await page.getByRole("button", { name: "Announce Cy" }).click();

  // Circle editing went off at night.
  await page.keyboard.press("1");
  await page.getByRole("button", { name: "Add a seat" }).click();
  await seat(page, "Seat 1").click();
  await page.getByRole("combobox", { name: "Character" }).selectOption({ label: "Drifter" });
  await page.getByRole("combobox", { name: "Side" }).selectOption("evil");
  await page.getByRole("textbox", { name: "Name" }).fill("Tess");
  await page.getByRole("button", { name: "Rename" }).click();
  await page.getByRole("combobox", { name: "Sit after" }).selectOption({ label: "Bo" });
  await expect(seat(page, "Tess")).toHaveAttribute("aria-label", "Tess, Drifter, evil");
  await expect.poll(() => circle(page)).toEqual(["Ada", "Bo", "Tess", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"]);
  await page.getByRole("button", { name: "Close", exact: true }).click();

  await nominate(page, "Cy", "Tess");
  await expect(page.getByRole("heading", { name: "Cy wants to exile Tess" })).toBeVisible();
  for (const name of ["Ada", "Bo", "Cy", "Dee", "Eli"]) await seat(page, name).click();
  await expect(page.getByText("5 of 5 votes needed")).toBeVisible();
  await page.getByRole("button", { name: "Close the vote" }).click();
  const history = page.getByRole("dialog", { name: "Vote history" });
  await page.getByRole("button", { name: "Votes", exact: true }).click();
  await expect(history.getByRole("row", { name: "Cy Tess Exile" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(seat(page, "Cy")).not.toContainText("no vote");

  await seat(page, "Tess").click();
  await page.getByRole("button", { name: "Mark dead" }).click();
  await expect(seat(page, "Tess")).toHaveAttribute("aria-label", /, dead/);
  await page.getByRole("button", { name: "Close", exact: true }).click();

  // In an ordinary vote, the dead have one vote left.
  await vote(page, "Ada", "Bo", ["Cy"]);
  await expect(seat(page, "Cy")).toContainText("Dead, no vote");
  await openVote(page, "Dee", "Eli");
  await seat(page, "Cy").click();
  await expect(page.getByText("Cy is dead and has used their final vote.")).toBeVisible();
  await page.getByRole("button", { name: "Do it anyway" }).click();
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /, voting/);
  await page.getByRole("button", { name: "Cancel it" }).click();
  await expect(page.getByRole("button", { name: "Cancel it" })).toHaveCount(0);

  await seat(page, "Tess").click();
  await page.getByRole("button", { name: "Leaves the game" }).click();
  await expect(seat(page, "Tess")).toHaveCount(0);
  await page.getByRole("button", { name: "Votes", exact: true }).click();
  await expect(history.getByRole("row", { name: "Cy Tess Exile" })).toBeVisible();
});

test("a traveller's character makes a seat a traveller's, before and after assigning", async ({ page, address }) => {
  await sessionFor(page, address);
  await page.getByRole("button", { name: "Add a seat" }).click();
  await showTab(page, "Characters");
  await expect(page.getByText("0 of 9 characters chosen.")).toBeVisible();
  await page.getByRole("button", { name: "Show the circle" }).click();
  await seat(page, "Seat 1").click();
  const character = page.getByRole("combobox", { name: "Character" });
  await expect(page.getByText("Players get their characters when you assign them.")).toBeVisible();
  await expect(character.getByRole("option", { name: "Cook" })).toHaveCount(0);
  await character.selectOption({ label: "Drifter" });
  await expect(seat(page, "Seat 1")).toHaveAttribute("aria-label", /^Seat 1, Drifter/);
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await expect(page.getByText("0 of 8 characters chosen.")).toBeVisible();

  // A mistake is put right the same way.
  await seat(page, "Seat 1").click();
  await character.selectOption({ label: "None" });
  await expect(seat(page, "Seat 1")).not.toHaveAttribute("aria-label", /Drifter/);
  await character.selectOption({ label: "Drifter" });
  await page.getByRole("button", { name: "Close", exact: true }).click();

  await startNight(page);
  await expect(seat(page, "Seat 1")).toHaveAttribute("aria-label", /^Seat 1, Drifter/);
  await seat(page, "Ada").click();
  await page.getByText("Character, side and final vote").click();
  await character.selectOption({ label: "Drifter" });
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", "Ada, Drifter");
  await character.selectOption({ label: "Cook" });
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", "Ada, Cook");
});

test("the timer counts down, pauses and changes nothing at zero", async ({ page, address }) => {
  await page.clock.install();
  await sessionFor(page, address, ["Ada", "Bo"]);
  await page.getByLabel("Start a timer").selectOption({ label: "3 s" });
  await expect(page.getByRole("timer")).toHaveText("0:03");
  await page.getByRole("button", { name: "Stop" }).click();
  await page.getByLabel("Start a timer").selectOption({ label: "2 min" });
  const left = page.getByRole("timer");
  await expect(left).toHaveText(/^(2:00|1:5\d)$/);
  await page.getByRole("button", { name: "+1 min" }).click();
  await expect(left).toHaveText(/^(3:00|2:5\d)$/);
  await page.getByRole("button", { name: "Pause" }).click();
  await expect(page.getByRole("button", { name: "Resume" })).toBeVisible();
  const paused = await left.innerText();
  await page.clock.fastForward(5_000);
  await expect(left).toHaveText(paused);
  await page.getByRole("button", { name: "Resume" }).click();
  await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
  await page.clock.fastForward(200_000);
  await expect(left).toHaveText("0:00");
  await expect(page.getByRole("heading", { name: "Setting up" })).toBeVisible();
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(page.getByLabel("Start a timer")).toBeVisible();
});

test("characters and sides are corrected apart, and mutators come and go", async ({ page, address }) => {
  await sessionFor(page, address);
  await startDay(page);
  await seat(page, "Ada").click();
  await page.getByText("Character, side and final vote").click();
  const before = (await seat(page, "Ada").getAttribute("aria-label"))!.split(", ")[1];
  await page.getByRole("combobox", { name: "Character" }).selectOption({ label: "Smuggler" });
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /^Ada, Smuggler/);
  await expect(page.getByText(`started as ${before}`)).toBeVisible();
  await page.getByRole("combobox", { name: "Side" }).selectOption("good");
  await expect(seat(page, "Ada").getByText("Good", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Close", exact: true }).click();

  await showTab(page, "Mutators");
  await page.getByRole("button", { name: /^Heavy Fog / }).click();
  await page.getByRole("button", { name: /^Spring Tide / }).click();
  // Those in play have a tray like the one for bluffs, and both can be open.
  const left = page.getByRole("group", { name: "This game" });
  const tab = left.getByRole("button", { name: "Mutators", exact: true });
  const sheet = page.getByRole("region", { name: "Mutators" });
  await tab.click();
  await expect(sheet.getByRole("listitem")).toHaveText(["Heavy Fog", "Spring Tide"]);
  await expect(sheet.getByRole("button", { name: "Spring Tide" })).toHaveAttribute(
    "title",
    "Tides: Every second night, two players are lost instead of one.",
  );
  const bluffs = left.getByRole("button", { name: "Bluffs", exact: true });
  if ((await bluffs.getAttribute("aria-expanded")) === "false") await bluffs.click();
  await expect(page.getByRole("region", { name: "Bluffs", exact: true })).toBeVisible();
  await expect(sheet).toBeVisible();
  await expectAccessible(page);
  // Selecting one opens what changes them.
  await page.getByRole("button", { name: "Setup", exact: true }).click();
  await expect(page.getByRole("complementary", { name: "Controls" })).toHaveCount(0);
  await sheet.getByRole("button", { name: "Spring Tide" }).click();
  await page.getByRole("button", { name: /^Heavy Fog / }).click();
  await expect(sheet.getByRole("listitem")).toHaveCount(1);
  await page.getByRole("button", { name: /^Spring Tide / }).click();
  await expect(sheet).toHaveCount(0);
  await expect(tab).toHaveCount(0);
});
