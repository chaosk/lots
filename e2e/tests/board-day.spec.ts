import { circle, goOn, markDead, nominate, openVote, popover, runVote, sessionFor, seat, setCharacter, setSide, showTab, sitDown, startDay, startNight, startTimer, vote } from "./board";
import { expect, expectAccessible, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];

test("votes are counted, and listed in the vote history", async ({ page, address, guest }) => {
  // The hand goes around three times.
  test.slow();
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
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

  await openVote(page, "Ada", "Bo");
  await expect(page.getByText("Majority is 4")).toBeVisible();
  await runVote(page, [ada, bo]);
  await page.getByRole("button", { name: "Close", exact: true }).click();
  // Tokens can't be pressed until it is closed for everyone.
  await expect(page.getByRole("heading", { name: "Ada nominated Bo" })).toHaveCount(0);
  // The app only counts. Nothing happens to anyone.
  await expect(page.locator(".seat.marked")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "8/8 alive" })).toBeVisible();
  await vote(page, "Cy", "Dee", [bo]);

  // Nominating again needs no question, and closing before the hand starts takes it back.
  await nominate(page, "Ada", "Gus");
  await expect(page.getByRole("heading", { name: "Ada nominated Gus" })).toBeVisible();
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Ada nominated Gus" })).toHaveCount(0);

  // There was a vote today, so this goes on and not back, however soon it is.
  await page.getByRole("button", { name: "Go to night" }).click();
  await expect(page.locator(".standing")).toContainText("Night 2");
  await goOn(page, "Day 2");
  await vote(page, "Ada", "Bo", [ada]);
  await open.click();
  const cells = history.getByRole("row").evaluateAll((rows) =>
    rows.map((row) => [...row.children].map((cell) => cell.textContent!.replace(/^\d\d:\d\d$/, "time"))),
  );
  expect(await cells).toEqual([
    ["Time", "Nominator", "Nominee", "Type", "Votes", "Needed", "Voters"],
    ["Day 2"],
    ["time", "Ada", "Bo", "Execution", "1", "4", "Ada"],
    ["Day 1"],
    ["time", "Ada", "Bo", "Execution", "2", "4", "Ada, Bo"],
    ["time", "Cy", "Dee", "Execution", "1", "4", "Bo"],
  ]);
  await expectAccessible(page);
  await page.keyboard.press("Escape");
  await expect(history).toHaveCount(0);
});

test("a traveller is exiled by everyone, at no cost", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  await startNight(page);
  await markDead(page, "Ada");
  await page.getByRole("button", { name: "Go to day" }).click();
  await page.getByRole("button", { name: "Announce death: Ada" }).click();
  // A crossed hand on the shroud says the vote is gone.
  const final = page.getByRole("img", { name: "Ada has used their final vote" });
  await expect(final).toHaveCount(0);

  // A traveller comes in while the circle is arranged.
  await page.keyboard.press("1");
  await page.getByRole("button", { name: "Add a seat" }).click();
  await seat(page, "Seat 9").click();
  await setCharacter(page, "Seat 9", "Drifter");
  await setSide(page, "Seat 9", "Evil");
  await page.getByRole("textbox", { name: "Name" }).fill("Tess");
  await page.getByRole("button", { name: "Rename" }).click();
  await page.getByRole("combobox", { name: "Sit after" }).selectOption({ label: "Bo" });
  await expect(seat(page, "Tess")).toHaveAttribute("aria-label", "Tess, Drifter, empty, evil");
  await expect.poll(() => circle(page)).toEqual(["Ada", "Bo", "Tess", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"]);
  await page.getByRole("button", { name: "Setup", exact: true }).click();
  await expect(page.getByRole("button", { name: "Add a seat" })).toHaveCount(0);

  await openVote(page, "Cy", "Tess");
  await expect(page.getByRole("heading", { name: "Cy wants to exile Tess" })).toBeVisible();
  await runVote(page, [ada, bo]);
  await page.getByRole("button", { name: "Close", exact: true }).click();
  const history = page.getByRole("dialog", { name: "Vote history" });
  await page.getByRole("button", { name: "Votes", exact: true }).click();
  await expect(history.getByRole("row", { name: "Cy Tess Exile 2" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(final).toHaveCount(0);

  await page.getByRole("button", { name: "Mark dead: Tess" }).click();
  await expect(seat(page, "Tess")).toHaveAttribute("aria-label", /, dead/);

  // In an ordinary vote, the dead have one vote left, and voting uses it.
  await vote(page, "Bo", "Cy", [ada]);
  await expect(final).toBeVisible();
  await openVote(page, "Dee", "Eli");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await expect(ada.getByText("You have used your final vote")).toBeVisible();
  await expect(ada.getByRole("button", { name: "Raise hand" })).toBeDisabled();
  await page.getByRole("button", { name: "Close", exact: true }).click();
  // Coming back to life gives it back; dying again, it is there to use.
  await page.getByRole("button", { name: "Bring back to life: Ada" }).click();
  await expect(final).toHaveCount(0);
  await page.getByRole("button", { name: "Mark dead: Ada" }).click();
  await expect(final).toHaveCount(0);
  // In the town square, pressing a dead player's token takes their vote.
  const town = page.getByRole("button", { name: "Town square" });
  await town.click();
  await expect(town).toHaveAttribute("aria-pressed", "true");
  await seat(page, "Ada").click();
  await town.click();
  await expect(final).toBeVisible();
  await page.getByRole("button", { name: "Bring back to life: Ada" }).click();
  await expect(page.getByRole("button", { name: "Bring back to life: Ada" })).toHaveCount(0);

  // Leaving is for the arranged circle.
  await page.keyboard.press("1");
  await page.getByRole("button", { name: "Remove Tess" }).click();
  await expect(seat(page, "Tess")).toHaveCount(0);
  await page.getByRole("button", { name: "Votes", exact: true }).click();
  await expect(history.getByRole("row", { name: "Cy Tess Exile" })).toBeVisible();
});

test("a traveller's character makes a seat a traveller's, before and after assigning", async ({ page, address }) => {
  await sessionFor(page, address);
  await page.getByRole("button", { name: "Add a seat" }).click();
  await showTab(page, "Characters");
  await expect(page.getByText("0 of 9 characters chosen.")).toBeVisible();
  await page.keyboard.press("Escape");
  await seat(page, "Seat 9").click();
  await page.getByRole("button", { name: "Choose a character", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Choose a character" });
  await expect(dialog.getByText(/Players get their characters when you assign them/)).toBeVisible();
  await expect(dialog.getByRole("button", { name: "Cook" })).toHaveCount(0);
  await dialog.getByRole("button", { name: "Drifter" }).click();
  await expect(seat(page, "Seat 9")).toHaveAttribute("aria-label", /^Seat 9, Drifter/);
  await page.keyboard.press("Escape");
  await expect(page.getByText("0 of 8 characters chosen.")).toBeVisible();

  // A mistake is put right the same way.
  await setCharacter(page, "Seat 9", null);
  await expect(seat(page, "Seat 9")).not.toHaveAttribute("aria-label", /Drifter/);
  await setCharacter(page, "Seat 9", "Drifter");
  await page.keyboard.press("Escape");

  await startNight(page);
  await expect(seat(page, "Seat 9")).toHaveAttribute("aria-label", /^Seat 9, Drifter/);
  await setCharacter(page, "Ada", "Drifter");
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /^Ada, Drifter/);
  await setCharacter(page, "Ada", "Cook");
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /^Ada, Cook/);
});

test("the timer counts down, pauses and changes nothing at zero", async ({ page, address }) => {
  await page.clock.install();
  await sessionFor(page, address, ["Ada", "Bo"]);
  await startTimer(page, "3 s");
  await expect(page.getByRole("timer")).toHaveText("0:03");
  await page.getByRole("button", { name: "Stop" }).click();
  await startTimer(page, "2 min");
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
  await expect(page.getByRole("heading", { name: "Between games" })).toBeVisible();
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(page.getByRole("button", { name: "Timer", exact: true })).toBeVisible();
});

test("characters and sides are corrected apart, and mutators come and go", async ({ page, address }) => {
  await sessionFor(page, address);
  await startDay(page);
  await setCharacter(page, "Ada", "Smuggler");
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /^Ada, Smuggler/);
  await setSide(page, "Ada", "Good");
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /^Ada, Smuggler, good/);
  await page.keyboard.press("Escape");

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

test("a character is chosen with its usual side, or with another", async ({ page, address }) => {
  await sessionFor(page, address, SEATS);
  await startNight(page);
  const dialog = page.getByRole("dialog", { name: "Choose a character" });
  const side = (name: string) => dialog.getByRole("button", { name, exact: true });
  const open = async () => {
    await page.getByRole("button", { name: "Change character" }).click();
    await expect(dialog.getByRole("heading")).toHaveText("Select a regular character for Cy");
  };
  const pick = async (character: string) => {
    await dialog.getByRole("button", { name: new RegExp(`^${character}( In play)?$`) }).click();
    await expect(dialog).toBeHidden();
  };
  const pressed = (name: string) => page.getByRole("group", { name: "Alignment" }).getByRole("button", { name, exact: true });

  await seat(page, "Cy").click();
  await open();
  await pick("Smuggler");
  await expect(pressed("Evil")).toHaveAttribute("aria-pressed", "true");
  // An evil player who becomes a good character is good.
  await open();
  await pick("Cook");
  await expect(pressed("Good")).toHaveAttribute("aria-pressed", "true");
  await open();
  await side("regular").click();
  await side("Good").click();
  await expect(dialog.getByRole("heading")).toHaveText("Select an Evil character for Cy");
  await pick("Cook");
  await expect(pressed("Evil")).toHaveAttribute("aria-pressed", "true");
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /^Cy, Cook, evil/);
  // The empty token is last, and stands for nobody.
  await open();
  await expect(dialog.locator(".tile:visible").last()).toHaveAccessibleName("No character");
  await dialog.getByRole("searchbox").fill("nobody by this name");
  await expect(dialog.getByText("Nobody to choose from here.")).toBeVisible();
  await side("Available Characters").click();
  await side("No character").click();
  await expect(seat(page, "Cy")).not.toHaveAttribute("aria-label", /Cook/);
});
