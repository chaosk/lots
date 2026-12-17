// A player's own screen. FR-028 to FR-030 and FR-048 of
// specs/003-remote-sessions.
import type { Page } from "@playwright/test";
import { sessionFor, seat, showTab, sitDown, startNight } from "./board";
import { expect, expectAccessible, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];
const panel = (page: Page) => page.getByRole("complementary", { name: "Controls" });

test("players note what they think, and nobody else sees it", async ({ page, address, guest, browser }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  await startNight(page);
  const before = await seat(page, "Bo").getAttribute("aria-label");

  await seat(ada, "Bo").click();
  await panel(ada).getByLabel("Character").selectOption({ label: "Saboteur" });
  await expect(seat(ada, "Bo")).toHaveAttribute("aria-label", "Bo, maybe Saboteur");
  await panel(ada).getByLabel("A marker of your own").fill("Lied about the cook");
  await panel(ada).getByRole("button", { name: "Add", exact: true }).click();
  await expect(seat(ada, "Bo")).toHaveAttribute("aria-label", "Bo, maybe Saboteur, markers: Lied about the cook");

  // The same on another device, and nothing anywhere else.
  const context = await browser.newContext({ storageState: await ada.context().storageState() });
  const phone = await context.newPage();
  await phone.goto(new URL(`/sessions/${code}`, ada.url()).href);
  await expect(seat(phone, "Bo")).toHaveAttribute("aria-label", "Bo, maybe Saboteur, markers: Lied about the cook");
  await expect(seat(bo, "Bo")).toHaveAttribute("aria-label", "Bo, your seat");
  expect(await seat(page, "Bo").getAttribute("aria-label")).toBe(before);

  // They follow the seat, and can go again.
  await page.getByRole("button", { name: "Setup", exact: true }).click();
  await page.getByRole("button", { name: "Shuffle the seats" }).click();
  await page.getByRole("button", { name: "Do it anyway" }).click();
  await expect(seat(phone, "Bo")).toHaveAttribute("aria-label", /Saboteur, markers: Lied/);
  await panel(ada).getByRole("button", { name: "Remove Lied about the cook" }).click();
  await panel(ada).getByLabel("Character").selectOption({ label: "Not known" });
  for (const them of [ada, phone]) await expect(seat(them, "Bo")).toHaveAttribute("aria-label", "Bo");
  await context.close();
});

test("only a player of a team that is told bluffs has a list for them", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await startNight(page);
  await seat(ada, "Ada").click();
  const character = panel(ada).getByLabel("Character");
  await character.selectOption({ label: "Cook" });
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", "Ada, your seat, Cook");
  await expect(ada.getByRole("button", { name: "Bluffs", exact: true })).toHaveCount(0);
  await character.selectOption({ label: "Fogsinger" });
  await ada.getByRole("button", { name: "Close", exact: true }).click();
  await ada.getByRole("button", { name: "Bluffs", exact: true }).click();
  const empty = (them: Page) => them.getByRole("button", { name: "Choose a bluff" });
  await expect(empty(ada)).toHaveCount(2);
  await empty(ada).first().click();
  const picker = ada.getByRole("region", { name: "Select bluffs" });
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
