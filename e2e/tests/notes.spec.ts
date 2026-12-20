// A player's own screen. FR-028 to FR-030 and FR-048 of
// specs/003-remote-sessions.
import type { Page } from "@playwright/test";
import { addReminder, reminder, sessionFor, seat, setCharacter, showTab, sitDown, startNight } from "./board";
import { expect, expectAccessible, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];

test("players note what they think, and nobody else sees it", async ({ page, address, guest, browser }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  await startNight(page);
  const before = await seat(page, "Bo").getAttribute("aria-label");

  await setCharacter(ada, "Bo", "Saboteur");
  await expect(seat(ada, "Bo")).toHaveAttribute("aria-label", "Bo, Saboteur");
  await addReminder(ada, "Bo", "Lied about the cook", { custom: true });
  await expect(seat(ada, "Bo")).toHaveAttribute("aria-label", "Bo, Saboteur, reminder tokens: Lied about the cook");

  // The same on another device, and nothing anywhere else.
  const context = await browser.newContext({ storageState: await ada.context().storageState() });
  const phone = await context.newPage();
  await phone.goto(new URL(`/sessions/${code}`, ada.url()).href);
  await expect(seat(phone, "Bo")).toHaveAttribute("aria-label", "Bo, Saboteur, reminder tokens: Lied about the cook");
  await expect(seat(bo, "Bo")).toHaveAttribute("aria-label", /^Bo, your seat, [A-Z][A-Za-z ]+$/);
  expect(await seat(page, "Bo").getAttribute("aria-label")).toBe(before);

  // They follow the seat, and can go again.
  await page.getByRole("button", { name: "Setup", exact: true }).click();
  await page.getByRole("button", { name: "Shuffle the seats" }).click();
  await page.getByRole("button", { name: "Do it anyway" }).click();
  await expect(seat(phone, "Bo")).toHaveAttribute("aria-label", /Saboteur, reminder tokens: Lied/);
  await ada.keyboard.press("Escape");
  await reminder(ada, "Lied about the cook");
  await ada.getByRole("button", { name: "Remove Lied about the cook" }).click();
  await setCharacter(ada, "Bo", null);
  for (const them of [ada, phone]) await expect(seat(them, "Bo")).toHaveAttribute("aria-label", "Bo");
  await context.close();
});

test("a player who asks for it has a list for bluffs, whatever their character", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await startNight(page);
  await setCharacter(ada, "Ada", "Cook");
  // The side they were sent stays, if it is another.
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", /^Ada, your seat, Cook(, evil)?$/);
  await ada.keyboard.press("Escape");
  await expect(ada.getByRole("button", { name: "Bluffs", exact: true })).toHaveCount(0);
  await ada.getByRole("button", { name: "Settings" }).click();
  const settings = ada.getByRole("dialog", { name: "Settings" });
  await settings.getByRole("tab", { name: "Game" }).click();
  await settings.getByRole("checkbox", { name: "Show the bluffs tray" }).check();
  await ada.keyboard.press("Escape");
  await ada.getByRole("button", { name: "Bluffs", exact: true }).click();
  const empty = (them: Page) => them.getByRole("button", { name: "Choose a bluff" });
  await expect(empty(ada)).toHaveCount(2);
  await empty(ada).first().click();
  const picker = ada.getByRole("region", { name: "Select a bluff" });
  // It doesn't say what is in play.
  await expect(picker).not.toContainText("In play");
  await picker.getByRole("button", { name: "Diver" }).click();
  await expect(empty(ada)).toHaveCount(1);
  // The storyteller's own list is still empty.
  const theirs = page.getByRole("button", { name: "Bluffs", exact: true });
  if ((await theirs.getAttribute("aria-expanded")) === "false") await theirs.click();
  await expect(empty(page)).toHaveCount(2);
});

test("players read what a mutator does in its tray", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await showTab(page, "Mutators");
  await page.getByRole("button", { name: /^Spring Tide / }).click();
  await ada.getByRole("button", { name: "Mutators", exact: true }).click();
  const tray = ada.getByRole("region", { name: "Mutators" });
  const text = tray.getByText("Every second night, two players are lost instead of one.");
  await expect(text).toHaveCount(0);
  await tray.getByRole("button", { name: "Spring Tide" }).click();
  await expect(text).toBeVisible();
  await expectAccessible(ada);
  await tray.getByRole("button", { name: "Spring Tide" }).click();
  await expect(text).toHaveCount(0);
});

test("a player notes another character for a traveller, for themselves only", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  await startNight(page);
  await setCharacter(page, "Cy", "Drifter");
  for (const them of [ada, bo]) await expect(seat(them, "Cy")).toHaveAttribute("aria-label", /^Cy, Drifter/);

  await setCharacter(ada, "Cy", "Stowaway");
  await expect(seat(ada, "Cy")).toHaveAttribute("aria-label", /^Cy, Stowaway/);
  for (const them of [page, bo]) await expect(seat(them, "Cy")).toHaveAttribute("aria-label", /^Cy, Drifter/);
  // Taking the note back shows what everyone knows again.
  await setCharacter(ada, "Cy", null);
  await expect(seat(ada, "Cy")).toHaveAttribute("aria-label", /^Cy, Drifter/);
});
