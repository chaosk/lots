// What people write to each other: everyone, spectators, storytellers, and
// players. FR-036, FR-037 and FR-052 to FR-057 of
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
  test.slow();
  const code = await sessionFor(page, address, SEATS);
  // The tray is there even with nobody to write to yet.
  await expect(tray(page)).toBeVisible();
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  const [wes, xan] = [await guest("Wes"), await guest("Xan")];
  for (const them of [wes, xan]) {
    await them.goto(`/sessions/${code}`);
    await expect(seat(them, "Ada")).toBeVisible();
    await tray(them).click();
    await expect(tab(them, "Spectators")).toHaveAttribute("aria-pressed", "true");
  }
  await write(wes, "Who do you <b>trust</b>?");
  await expect(log(xan)).toContainText("Who do you <b>trust</b>?");
  await expect(page.getByRole("button", { name: "Text 1 new" })).toBeVisible();
  await tray(page).click();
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
  // The seat has its number again.
  await expect(seat(wes, "Seat 2")).not.toHaveAttribute("aria-label", /your seat/);
  await wes.getByRole("button", { name: /^Text/ }).click();
  await tab(wes, /^Spectators/).click();
  await expect(log(wes)).toContainText("Not me");
});

test("players write to everyone, to each other, and to the storyteller", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo, cy] = await sitDown(page, code, guest, ["Ada", "Bo", "Cy"], SEATS);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await expect(seat(wes, "Cy")).toBeVisible();

  // Everyone, which spectators only read.
  await tray(ada).click();
  await write(ada, "Good evening");
  await tray(wes).click();
  await tab(wes, /^Everyone/).click();
  await expect(log(wes)).toContainText("Good evening");
  await expect(wes.getByRole("textbox", { name: "Message" })).toHaveCount(0);

  // Enter offers a chat with everyone who plays, and with the storyteller. A tab
  // for Bo comes with the first message.
  await expect(tab(ada, "Bo")).toHaveCount(0);
  await ada.getByRole("textbox", { name: "Message" }).blur();
  await ada.keyboard.press("Enter");
  await expect(ada.getByRole("button", { name: /^Text chat with / })).toHaveCount(3);
  await expect(ada.getByRole("list", { name: "Storytellers" }).getByRole("button", { name: /^Text chat with / })).toBeVisible();
  await ada.getByRole("button", { name: "Text chat with Bo" }).click();
  await expect(ada.getByRole("button", { name: /^Text chat with / })).toHaveCount(0);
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
  await ada.getByRole("button", { name: /^Storyteller \S/ }).click();
  await expect(tab(ada, /^Storyteller \S/)).toHaveAttribute("aria-pressed", "true");
  await write(ada, "May I ask something?");
  await tray(page).click();
  await tab(page, /^Ada 1 new/).click();
  await expect(log(page)).toContainText("May I ask something?");
  await expect(log(page)).not.toContainText("I know who it is");
  await write(page, "Of course");
  await expect(log(ada)).toContainText("Of course");
  await tab(page, /^(Ada and Bo|Bo and Ada) 2 new/).click();
  await expect(log(page)).toContainText("I know who it is");
  await expect(log(page)).toContainText("Tell me");
  await expect(page.getByRole("textbox", { name: "Message" })).toHaveCount(0);
  await page.keyboard.press("Enter");
  await page.getByRole("button", { name: "Text chat with Cy" }).click();
  await write(page, "Are you still there?");
  await expect(cy.getByRole("button", { name: "Text 2 new" })).toBeVisible();
  await expectAccessible(page);

  // Once Bo doesn't play any more, Ada can still read it, but not write.
  await tab(ada, /^Bo/).click();
  await seat(bo, "Bo").click();
  await bo.getByRole("button", { name: "Leave your seat" }).click();
  await expect(ada.getByText("They aren't playing now.")).toBeVisible();
  await expect(log(ada)).toContainText("Tell me");
});

// Feature 006: players text only those beside them.
test("players write only to the players beside them", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionFor(page, address, SEATS);
  const [ada, , , dee] = await sitDown(page, code, guest, ["Ada", "Bo", "Cy", "Dee"], SEATS);

  // Ada sits between Bo and, past the empty seats, Dee.
  await ada.keyboard.press("Enter");
  const texting = ada.getByRole("button", { name: /^Text chat with / });
  await expect(texting).toHaveCount(3);
  for (const name of ["Bo", "Dee"]) await expect(ada.getByRole("button", { name: `Text chat with ${name}` })).toBeVisible();
  await expect(ada.getByRole("button", { name: "Text chat with Cy" })).toHaveCount(0);
  await ada.getByRole("button", { name: "Text chat with Dee" }).click();
  await write(ada, "Hello neighbour");
  await expect(page.getByText("Ada passed Dee a message.")).toBeAttached();
  // Writing to someone else isn't offered either.
  await tab(ada, "Write to someone").click();
  await expect(ada.locator(".contacts").getByRole("button", { name: "Cy" })).toHaveCount(0);
  await expect(ada.locator(".contacts").getByRole("button", { name: "Bo" })).toBeVisible();

  // Someone sits down between them, and Dee isn't beside Ada any more.
  await tab(ada, /^Dee/).click();
  const eli = await guest("Eli");
  await eli.goto(`/sessions/${code}`);
  await seat(eli, "Eli").click();
  await expect(seat(eli, "Eli")).toHaveAttribute("aria-label", /your seat/);
  await expect(ada.getByText("You can write only to the players beside you.")).toBeVisible();
  await expect(log(ada)).toContainText("Hello neighbour");
  await expect(ada.getByRole("textbox", { name: "Message" })).toHaveCount(0);
  await ada.keyboard.press("Enter");
  await expect(ada.getByRole("button", { name: "Text chat with Eli" })).toBeVisible();
  await expect(ada.getByRole("button", { name: "Text chat with Dee" })).toHaveCount(0);
  await expect(dee.getByRole("button", { name: "Text 1 new" })).toBeVisible();
});
