// What people write to each other: everyone, spectators, storytellers, and
// players beside each other. FR-036, FR-037 and FR-052 to FR-057 of
// specs/003-remote-sessions.
import type { Page } from "@playwright/test";
import { sessionFor, seat, showTab, sitDown } from "./board";
import { expect, expectAccessible, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Seat 3", "Dee", "Eli", "Fen", "Gus", "Hal"];

const log = (page: Page) => page.getByRole("log");
const tray = (page: Page) => page.getByRole("group", { name: "This game" }).getByRole("button", { name: /^Text/ });
const tab = (page: Page, name: string | RegExp) => page.getByRole("group", { name: "Write with" }).getByRole("button", { name });

async function write(page: Page, text: string) {
  await page.getByRole("textbox", { name: "Message" }).fill(text);
  await page.keyboard.press("Enter");
  await expect(log(page)).toContainText(text);
}

test("spectators and storytellers write to each other, and players know nothing of it", async ({
  page,
  address,
  guest,
}) => {
  const code = await sessionFor(page, address, SEATS);
  // At a table there is nobody to write to.
  await expect(tray(page)).toHaveCount(0);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  const [wes, xan] = [await guest("Wes"), await guest("Xan")];
  for (const them of [wes, xan]) {
    await them.goto(`/sessions/${code}`);
    await expect(seat(them, "Ada")).toBeVisible();
    await them.keyboard.press("t");
    await expect(tab(them, "Spectators")).toHaveAttribute("aria-pressed", "true");
  }
  await write(wes, "Who do you <b>trust</b>?");
  await expect(log(xan)).toContainText("Who do you <b>trust</b>?");
  await expect(page.getByRole("button", { name: "Text 1 new" })).toBeVisible();
  await page.keyboard.press("t");
  await tab(page, "Spectators 1 new").click();
  await expect(log(page)).toContainText("Wes");
  await expect(page.getByRole("button", { name: "Text", exact: true })).toBeVisible();
  await write(page, "Not me");
  await expect(log(xan)).toContainText("Not me");
  await tray(ada).click();
  await expect(tab(ada, "Everyone")).toBeVisible();
  await expect(tab(ada, /^Spectators/)).toHaveCount(0);
  await expect(log(ada)).not.toContainText("Not me");

  // Sitting down ends it, and leaving the seat brings it back.
  await seat(wes, "Seat 2").click();
  await expect(seat(wes, "Wes")).toHaveAttribute("aria-label", /your seat/);
  await tray(wes).click();
  await expect(tab(wes, /^Spectators/)).toHaveCount(0);
  await seat(wes, "Wes").click();
  await wes.getByRole("button", { name: "Leave your seat" }).click();
  await expect(seat(wes, "Wes")).not.toHaveAttribute("aria-label", /your seat/);
  await wes.getByRole("button", { name: /^Text/ }).click();
  await expect(log(wes)).toContainText("Not me");
});

test("players write to everyone, to whoever is beside them, and to the storyteller", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo, cy] = await sitDown(page, code, guest, ["Ada", "Bo", "Cy"], SEATS);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await expect(seat(wes, "Cy")).toBeVisible();

  // Everyone, which spectators only read.
  await tray(ada).click();
  await write(ada, "Good evening");
  await wes.keyboard.press("t");
  await tab(wes, /^Everyone/).click();
  await expect(log(wes)).toContainText("Good evening");
  await expect(wes.getByRole("textbox", { name: "Message" })).toHaveCount(0);

  // Only Bo is beside Ada. A tab for him comes with the first message.
  await expect(tab(ada, "Bo")).toHaveCount(0);
  await seat(ada, "Cy").click();
  await expect(ada.getByRole("heading", { name: "Cy" })).toBeVisible();
  await expect(ada.getByRole("button", { name: /^Write to [A-Z]/ })).toHaveCount(0);
  await seat(ada, "Bo").click();
  await ada.getByRole("button", { name: "Write to Bo" }).click();
  await expect(ada.getByRole("textbox", { name: "Message" })).toBeFocused();
  await write(ada, "I know who it is");
  // Others see that it happened, and nothing else.
  for (const them of [page, cy, wes]) await expect(them.getByText("Ada passed Bo a message.")).toBeAttached();
  await expect(cy.locator(".passing")).toHaveCount(1);
  await tray(bo).click();
  await tab(bo, "Ada 1 new").click();
  await expect(log(bo)).toContainText("I know who it is");
  await expectAccessible(bo);
  await write(bo, "Tell me");
  await expect(log(ada)).toContainText("Tell me");
  await expect(cy.locator(".passing")).toHaveCount(0, { timeout: 10_000 });

  // The storyteller has one tab with each player, and one to read for two players.
  await tab(ada, "Write to someone").click();
  await expectAccessible(ada);
  await ada.getByRole("button", { name: "Storyteller", exact: true }).click();
  await write(ada, "May I ask something?");
  await page.keyboard.press("t");
  await tab(page, /^Ada 1 new/).click();
  await expect(log(page)).toContainText("May I ask something?");
  await expect(log(page)).not.toContainText("I know who it is");
  await write(page, "Of course");
  await expect(log(ada)).toContainText("Of course");
  await tab(page, /^(Ada and Bo|Bo and Ada) 2 new/).click();
  await expect(log(page)).toContainText("I know who it is");
  await expect(log(page)).toContainText("Tell me");
  await expect(page.getByRole("textbox", { name: "Message" })).toHaveCount(0);
  await seat(page, "Cy").click();
  await page.getByRole("button", { name: "Write to Cy" }).click();
  await write(page, "Are you still there?");
  await expect(cy.getByRole("button", { name: "Text 2 new" })).toBeVisible();
  await expectAccessible(page);

  // Once they sit apart, they can still read it, but not write.
  await tab(ada, /^Bo/).click();
  await showTab(page, "Circle");
  await seat(page, "Bo").click();
  await page.getByRole("combobox", { name: "Swap with" }).selectOption({ label: "Eli" });
  await expect(ada.getByText("You can only write to the players beside you.")).toBeVisible();
  await expect(log(ada)).toContainText("Tell me");
});
