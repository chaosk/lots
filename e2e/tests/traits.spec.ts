// Traits on the board (specs/007-traits). The example script's Bellringer allows
// secret votes. Other traits come from a copy of the example pack.
import { readFileSync } from "node:fs";
import { addPlayers, addReminder, choose, createSession, deal, markDead, member, nominate, openVote, PACK, pace, reminder, runVote, SCRIPT, sessionFor, seat, setCharacter, showTab, sitDown, startDay, startNight } from "./board";
import type { Page } from "@playwright/test";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Seat 3", "Dee", "Eli", "Fen", "Gus", "Hal"];

test("in a secret vote only the storyteller sees the hands and the count", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  await startDay(page);
  await pace(page, 1500, false);
  await nominate(page, "Gus", "Hal");
  await page.getByRole("checkbox", { name: "Secret vote" }).check();
  for (const them of [ada, bo]) await expect(them.locator(".aim")).toHaveText("Secret vote. Majority is 4 votes");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await ada.getByRole("button", { name: "Raise hand" }).click();

  // The pointer starts after the nominee, with Ada.
  await expect(ada.getByText("You voted")).toBeVisible({ timeout: 10_000 });
  await expect(seat(ada, "Ada").locator(".vote-mark")).toHaveText("?");
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /voting, locked, vote 1/);
  await expect(seat(page, "Ada").locator(".vote-mark")).toHaveText("1");
  // Bo sees nothing of Ada's hand, and no count.
  await expect(seat(bo, "Ada")).not.toHaveAttribute("aria-label", /voting/);
  await expect(seat(bo, "Ada").locator(".vote-mark")).toHaveCount(0);
  await expect(seat(bo, "Ada").locator(".reverse .count")).toHaveCount(0);
});

/** The example pack, with this trait on one character. */
function packWith(id: string, special: object[]) {
  const pack = JSON.parse(readFileSync(PACK, "utf8"));
  pack.characters.find((one: { id: string }) => one.id === id).special = special;
  return pack;
}

/** A new session with the example script, a pack like this, and these seats. */
async function sessionWith(page: Page, address: string, pack: object): Promise<string> {
  await member(page, address);
  const code = await createSession(page);
  await showTab(page, "Circle");
  await addPlayers(page, SEATS);
  await showTab(page, "Game");
  const buffer = Buffer.from(JSON.stringify(pack));
  await page
    .getByLabel("Import a rules pack from this device")
    .setInputFiles({ name: "changed.json", mimeType: "application/json", buffer });
  await expect(page.getByText("Imported “Lighthouse”")).toBeVisible();
  await page.getByLabel("Import a script from this device").setInputFiles(SCRIPT);
  await expect(page.getByText("Imported “Night at Gull Rock”")).toBeVisible();
  await page.getByRole("button", { name: "Use these files" }).click();
  // The board is drawn again with them, and a click before that would be lost.
  await expect(page.getByRole("heading", { name: "Rules pack and script" })).toBeVisible();
  return code;
}

test("a multiplied hand moves the count by its weight", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionWith(page, address, packWith("lampkeeper", [{ type: "vote", name: "multiplier", value: 3 }]));
  const players = await sitDown(page, code, guest, ["Ada", "Bo", "Cy"], SEATS);
  await startDay(page);
  await addReminder(page, "Cy", "Watched");
  await page.keyboard.press("Escape");
  await pace(page, 1000, true);

  // The pointer starts after the nominee, with Ada, then Bo, then Cy.
  await nominate(page, "Gus", "Hal");
  for (const them of players) await them.getByRole("button", { name: "Raise hand" }).click();
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await expect(seat(page, "Bo").locator(".vote-mark")).toHaveText("2", { timeout: 15_000 });
  await expect(seat(page, "Cy").locator(".vote-mark")).toHaveText("5", { timeout: 15_000 });
  // Everyone sees the count, though not the token.
  const [ada] = players;
  await expect(seat(ada, "Cy").locator(".vote-mark")).toHaveText("5");
  await expect(seat(ada, "Cy")).toHaveAttribute("aria-label", /voting, locked, vote 5/);
});

test("a dead player with the note raises two hands, which count with the storyteller's token", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionWith(page, address, packWith("cook", [{ type: "vote", name: "extra-hands", value: 2 }]));
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await startNight(page);
  await markDead(page, "Ada");
  await page.getByRole("button", { name: "Go to day" }).click();
  await page.getByRole("button", { name: "Announce death: Ada" }).click();
  await addReminder(page, "Ada", "Well fed");
  await page.keyboard.press("Escape");

  // Ada puts the token on her own seat in her notes.
  await choose(ada, "Ada");
  await ada.getByRole("button", { name: "Add a reminder token to Ada" }).click();
  const dialog = ada.getByRole("dialog", { name: "Reminder token" });
  const token = dialog.getByRole("button", { name: "Well fed" });
  if (!(await token.isVisible())) await dialog.getByRole("button", { name: "Others" }).click();
  await token.click();
  await expect(dialog).toBeHidden();
  await ada.keyboard.press("Escape");

  await pace(page, 1000, true);
  await nominate(page, "Gus", "Hal");
  await ada.getByRole("group", { name: "How many hands" }).getByRole("button", { name: "2 hands" }).click();
  await ada.getByRole("button", { name: "Raise hand" }).click();
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /voting, with 2 hands/);
  await expect(seat(page, "Ada").locator(".raised.many").first().locator(".one")).toHaveCount(2);
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await expect(seat(page, "Ada").locator(".vote-mark")).toHaveText("2", { timeout: 15_000 });
  await expect(seat(ada, "Ada").locator(".vote-mark")).toHaveText("2");
});

test("while the holder lives, only the dead vote, and they keep their final vote", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionWith(page, address, packWith("drifter", [{ type: "vote", name: "dead-only" }]));
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  await startNight(page);
  await markDead(page, "Bo");
  await page.getByRole("button", { name: "Go to day" }).click();
  await page.getByRole("button", { name: "Announce death: Bo" }).click();
  await setCharacter(page, "Dee", "Drifter");
  await page.keyboard.press("Escape");
  await pace(page, 500, false);

  await openVote(page, "Gus", "Hal");
  for (const them of [ada, bo]) await expect(them.locator(".aim")).toHaveText("No majority is needed");
  // Ada is alive and has no hand to raise. Bo is dead and has.
  await expect(ada.getByRole("button", { name: "Raise hand" })).toBeDisabled();
  await bo.getByRole("button", { name: "Raise hand" }).click();
  await runVote(page);
  await expect(seat(page, "Bo")).toHaveAttribute("aria-label", /voting, locked, vote 1/);
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await expect(page.getByRole("button", { name: "Reset" })).toHaveCount(0);
  await expect(seat(page, "Bo")).toHaveAttribute("aria-label", /, dead/);
  await expect(seat(page, "Bo")).not.toHaveAttribute("aria-label", /no vote/);
});

test("wreckers point together, nobody else sees it, and the countdown fixes the arrows", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionWith(page, address, packWith("saboteur", [{ type: "ability", name: "pointing", global: "wrecker" }]));
  const [ada, bo, cy] = await sitDown(page, code, guest, ["Ada", "Bo", "Cy"], SEATS);
  await startNight(page);
  for (const [name, character] of [["Ada", "Saboteur"], ["Bo", "Fogsinger"], ["Cy", "Cook"]]) {
    await setCharacter(page, name, character);
    await page.keyboard.press("Escape");
  }
  await page.getByRole("button", { name: "Go to day" }).click();
  await choose(page, "Ada");
  // By day, seats lie over the popover until the pointer is on it, ready for a nomination.
  await page.getByRole("button", { name: "Start pointing" }).press("Enter");
  await expect(page.locator(".pointing-vote h2")).toHaveText("Pointing: Saboteur");

  await seat(ada, "Cy").click();
  await expect(bo.locator(".arrow")).toHaveCount(1);
  await seat(bo, "Cy").click();
  for (const them of [page, ada, bo]) await expect(them.locator(".pointing-vote .most")).toHaveText("Cy: 2 arrows");
  // Cy is crew, and sees nothing of it.
  await expect(cy.locator(".arrow")).toHaveCount(0);
  await expect(cy.locator(".pointing-vote")).toHaveCount(0);

  await page.getByRole("button", { name: "Count down" }).click();
  await expect(ada.locator(".pointing-vote .countdown")).toHaveText("Fixed", { timeout: 10_000 });
  await seat(ada, "Bo").click();
  await ada.waitForTimeout(500);
  await expect(bo.locator(".pointing-vote .most")).toHaveText("Cy: 2 arrows");
  await expect(bo.locator(".arrow")).toHaveCount(2);
  await page.getByRole("button", { name: "End", exact: true }).click();
  await expect(ada.locator(".arrow")).toHaveCount(0);
});

test("a mutator's token offers a pointing vote for everyone, beside changing it", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionWith(page, address, packWith("heavyfog", [{ type: "ability", name: "pointing" }]));
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  await startDay(page);
  await showTab(page, "Mutators");
  await page.getByRole("button", { name: /^Heavy Fog / }).click();
  await page.keyboard.press("Escape");
  await page.getByRole("group", { name: "This game" }).getByRole("button", { name: "Mutators", exact: true }).click();
  const tray = page.getByRole("region", { name: "Mutators" });
  await tray.getByRole("button", { name: "Heavy Fog, what it does" }).click();
  await expect(tray.getByRole("button", { name: /^Change / })).toBeVisible();
  await tray.getByRole("button", { name: "Start pointing" }).click();
  await expect(page.locator(".pointing-vote h2")).toHaveText("Pointing: Heavy Fog");

  await seat(ada, "Bo").click();
  for (const them of [page, ada, bo]) await expect(them.locator(".pointing-vote .most")).toHaveText("Bo: 1 arrow");
  await page.getByRole("button", { name: "End", exact: true }).click();
  await expect(page.locator(".pointing-vote")).toHaveCount(0);
});

test("a storyteller's own character offers a pointing vote, beside changing it", async ({ page, address }) => {
  test.slow();
  await sessionWith(page, address, packWith("cook", [{ type: "ability", name: "pointing" }]));
  await startDay(page);
  const robin = page.getByRole("list", { name: "Storytellers" }).getByRole("listitem");
  await robin.hover();
  await page.getByRole("button", { name: "Choose a character for Robin" }).click();
  const dialog = page.getByRole("dialog", { name: "Choose a character" });
  await dialog.getByRole("searchbox").fill("Cook");
  await dialog.getByRole("button", { name: /^Cook( In play)?$/ }).click();
  await expect(dialog).toBeHidden();
  await page.getByRole("button", { name: "Robin's character: Cook. Change it" }).click();
  await expect(page.getByRole("button", { name: "Change character" })).toBeVisible();
  await page.getByRole("button", { name: "Start pointing" }).click();
  await expect(page.locator(".pointing-vote h2")).toHaveText("Pointing: Cook");
});

test("a public token is on its seat for everyone, and other tokens never are", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionWith(page, address, packWith("ferrier", [{ type: "reminder", name: "public" }]));
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await startNight(page);
  // Found by searching, whether or not their characters are in play.
  for (const [search, token] of [["watched", /Watched Lampkeeper$/], ["boat", /In the boat Ferrier$/]] as const) {
    await choose(page, "Dee");
    await page.getByRole("button", { name: "Add a reminder token to Dee" }).click();
    const dialog = page.getByRole("dialog", { name: "Reminder token" });
    await dialog.getByLabel("Search every reminder token").fill(search);
    await dialog.getByRole("button", { name: token }).click();
    await expect(dialog).toBeHidden();
  }
  await page.keyboard.press("Escape");
  // The storyteller sees which of their tokens everyone sees.
  await expect(page.getByRole("button", { name: "In the boat, Ferrier, everyone sees it" })).toBeVisible();

  const dee = ada.getByRole("list", { name: "Reminder tokens of Dee" });
  await expect(dee.getByRole("button", { name: "In the boat, Ferrier", exact: true })).toBeVisible();
  await expect(dee.getByRole("button")).toHaveCount(1);
  // It is the storytellers' to change.
  await dee.getByRole("button", { name: "In the boat, Ferrier", exact: true }).click();
  await expect(ada.getByRole("button", { name: "Remove In the boat" })).toHaveCount(0);

  await reminder(page, "In the boat, Ferrier, everyone sees it");
  await page.getByRole("button", { name: "Turn In the boat upside down" }).click();
  await expect(dee.getByRole("button", { name: "In the boat, Ferrier, upside down" })).toBeVisible();
  await page.getByRole("button", { name: "Remove In the boat" }).click();
  await expect(dee.getByRole("button")).toHaveCount(0);
  await expect(ada.getByText("Watched")).toHaveCount(0);
});

test("a token wakes its character at the step of the seat it lies on", async ({ page, address }) => {
  await sessionWith(page, address, packWith("ferrier", [{ type: "reminder", name: "takes-turn", value: "In the boat" }]));
  await startNight(page);
  await setCharacter(page, "Dee", "Cook");
  await page.keyboard.press("Escape");
  await choose(page, "Dee");
  await page.getByRole("button", { name: "Add a reminder token to Dee" }).click();
  const dialog = page.getByRole("dialog", { name: "Reminder token" });
  await dialog.getByLabel("Search every reminder token").fill("boat");
  await dialog.getByRole("button", { name: /In the boat Ferrier$/ }).click();
  await expect(dialog).toBeHidden();
  await page.keyboard.press("Escape");

  await page.keyboard.press("o");
  const steps = page.getByRole("region", { name: "First night" }).getByRole("listitem");
  const turn = steps.filter({ hasText: "At Dee's step" });
  await expect(turn).toContainText("Ferrier");
  // Right after the Cook's step, which is Dee's, and anyone else's dealt the Cook.
  const names = await steps.locator("strong").allInnerTexts();
  const cook = names.lastIndexOf("Cook");
  expect(names[cook + 1]).toBe("Ferrier");

  await reminder(page, "In the boat, Ferrier");
  await page.getByRole("button", { name: "Turn In the boat upside down" }).click();
  await expect(turn).toHaveCount(0);
});

test("a mutator gives every dead player their final vote back, by day", async ({ page, address }) => {
  await sessionWith(page, address, packWith("heavyfog", [{ type: "ability", name: "ghost-votes", time: "day" }]));
  await startNight(page);
  for (const name of ["Dee", "Eli"]) await markDead(page, name);
  await showTab(page, "Mutators");
  await page.getByRole("button", { name: /^Heavy Fog / }).click();
  await page.keyboard.press("Escape");
  const tray = page.getByRole("region", { name: "Mutators" });
  const fog = tray.getByRole("button", { name: "Heavy Fog, what it does" });
  const open = async () => {
    // The tray may still be open.
    if (!(await fog.isVisible())) await page.getByRole("group", { name: "This game" }).getByRole("button", { name: "Mutators", exact: true }).click();
    if (!(await tray.getByRole("button", { name: /^Change / }).isVisible())) await fog.click();
  };
  const give = tray.getByRole("button", { name: "Give the dead their final votes back" });
  // Not at night.
  await open();
  await expect(tray.getByRole("button", { name: /^Change / })).toBeVisible();
  await expect(give).toHaveCount(0);
  await page.keyboard.press("Escape");

  await page.getByRole("button", { name: "Go to day" }).click();
  for (const name of ["Dee", "Eli"]) await page.getByRole("button", { name: `Announce death: ${name}` }).click();
  // In the town square, a storyteller takes each one's vote.
  await page.getByRole("button", { name: "Town square" }).click();
  for (const name of ["Dee", "Eli"]) {
    await seat(page, name).click();
    await expect(seat(page, name)).toHaveAttribute("aria-label", /dead, no vote/);
  }
  await page.getByRole("button", { name: "Town square" }).click();
  await open();
  await give.click();
  for (const name of ["Dee", "Eli"]) await expect(seat(page, name)).not.toHaveAttribute("aria-label", /no vote/);
});

test("with chosen assignments, characters reach players only when sent out", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await showTab(page, "Mutators");
  await page.getByRole("button", { name: /^Calm Seas / }).click();
  await page.keyboard.press("Escape");
  // Set by hand before assigning, it is only on the board.
  await setCharacter(page, "Ada", "Lampkeeper");
  await page.keyboard.press("Escape");
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /Lampkeeper/);
  await expect(seat(ada, "Ada")).not.toHaveAttribute("aria-label", /Lampkeeper/);

  await showTab(page, "Characters");
  await expect(page.getByText("1 character on the board isn't sent out yet.")).toBeVisible();
  await page.getByRole("button", { name: "Send out characters" }).click();
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", /Lampkeeper/);
  // The controls make way for the circle.
  await expect(page.getByRole("button", { name: "Setup", exact: true })).toHaveAttribute("aria-expanded", "false");
  await showTab(page, "Characters");
  await expect(page.getByText(/isn't sent out yet|aren't sent out yet/)).toHaveCount(0);
  // Until there is something new to send.
  await expect(page.getByRole("button", { name: "Characters sent out" })).toBeDisabled();
});

test("a mutator keeps players from their characters, showing itself for a moment as they arrive", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionWith(page, address, packWith("heavyfog", [{ type: "selection", name: "characters-unknown" }]));
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await showTab(page, "Mutators");
  await page.getByRole("button", { name: /^Heavy Fog / }).click();
  await page.keyboard.press("Escape");
  await deal(page);

  // Ada's token spins in as the mutator, then goes blank.
  const token = seat(ada, "Ada").locator(".flip.arrives");
  await expect(token).toContainText("Heavy Fog");
  await expect(token).toHaveCount(0);
  await expect(seat(ada, "Ada")).not.toContainText("Heavy Fog");
  // The storyteller still sees what Ada is.
  await expect(seat(page, "Ada").locator(".disc")).not.toHaveText("");
});
