// Night messages from storytellers to players, and their replies. See
// specs/004-night-communication.
import type { Page } from "@playwright/test";
import { addReminder, goOn, seat, sessionFor, sitDown, startNight } from "./board";
import { add, dialog, list, notice, pane, preset, send, to, tray } from "./night";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Seat 3", "Dee", "Eli", "Fen", "Gus", "Hal"];

/** From a player's details, as during a night. */
async function writeTo(page: Page, name: string) {
  await seat(page, name).click();
  await page.getByRole("button", { name: "Night message", exact: true }).click();
  await expect(to(page, name)).toHaveAttribute("aria-pressed", "true");
}

async function sendText(page: Page, text: string) {
  await add(page, "Text");
  await pane(page).getByRole("textbox", { name: "Text" }).fill(text);
  await send(page).click();
  await expect(list(page)).toContainText(text);
}

/** Closes a dialog the way a keyboard does. */
async function close(page: Page) {
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toBeHidden();
}

test("a player is told something and replies, and nobody else knows", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await expect(tray(page)).toHaveCount(0);
  await startNight(page);
  await expect(ada.getByRole("button", { name: /^Night messages/ })).toHaveCount(0);
  await expect(tray(page)).toBeVisible();
  const before = await Promise.all([bo, wes].map((one) => one.locator(".board").innerHTML()));

  // A preset knows what the board does, and can be changed.
  const own = (await seat(ada, "Ada").getAttribute("aria-label"))!;
  await writeTo(page, "Ada");
  await expect(send(page)).toBeDisabled();
  await preset(page, "You are");
  const character = (await seat(page, "Ada").getAttribute("aria-label"))!.split(", ")[1];
  const preview = pane(page).locator(".preview");
  await expect(preview).toContainText(character);
  await preset(page, "Spare jobs");
  // This one has a gap, as there are no bluffs yet.
  await expect(pane(page)).toContainText("Fill in what is empty, or take it out.");
  await expect(send(page)).toBeDisabled();
  await pane(page).getByRole("button", { name: "Take out: Characters" }).last().click();
  await pane(page).getByRole("button", { name: "Move up: Text" }).last().click();
  await pane(page).getByRole("textbox", { name: "Text" }).last().fill("Pick <b>one</b>");
  await expect(preview).toHaveText(new RegExp(`^You are.*Pick <b>one</b>.*${character}$`));
  await send(page).click();
  await expect(list(page)).toContainText("Not opened");

  await expect(notice(ada)).toBeVisible();
  await notice(ada).click();
  await expect(dialog(ada)).toContainText(character);
  await expect(dialog(ada)).toContainText("Pick <b>one</b>");
  // Her own screen stays as it was.
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", own);
  await expect(list(page)).toContainText(/Opened \d\d:\d\d/);
  await tray(page).click();

  await expect(dialog(ada).getByRole("button", { name: "Send" })).toBeDisabled();
  await dialog(ada).getByRole("button", { name: "Yes" }).click();
  await dialog(ada).getByRole("group", { name: "Players" }).getByRole("button", { name: "Hal" }).click();
  await dialog(ada).getByLabel("Add a character").selectOption("Cook");
  await dialog(ada).getByRole("textbox", { name: "Reply" }).fill("If that counts");
  await dialog(ada).getByRole("button", { name: "Send" }).click();
  await expect(dialog(ada).locator(".reply")).toContainText("If that counts");
  await expect(dialog(ada).getByRole("button", { name: "Yes" })).toHaveAttribute("aria-pressed", "false");
  await expect(page.getByRole("button", { name: "Night messages 1 new" })).toBeVisible();
  // She thinks again.
  await dialog(ada).getByRole("button", { name: "No", exact: true }).click();
  await dialog(ada).getByRole("button", { name: "Send" }).click();
  await expect(page.getByRole("button", { name: "Night messages 2 new" })).toBeVisible();
  await tray(page).click();
  const replies = list(page).locator(".reply");
  await expect(replies).toHaveCount(2);
  await expect(replies.first()).toHaveText(/^Ada replied \d\d:\d\d.*Yes.*Hal.*Cook.*If that counts$/);
  await expect(replies.last()).toContainText("No");
  await expect(page.getByRole("button", { name: /Night messages \d new/ })).toHaveCount(0);

  // She can read it again, and the others saw nothing at all.
  await close(ada);
  await expect(notice(ada)).toHaveCount(0);
  await ada.getByRole("button", { name: "Night messages" }).click();
  await expect(dialog(ada)).toContainText("Pick <b>one</b>");
  expect(await Promise.all([bo, wes].map((one) => one.locator(".board").innerHTML()))).toEqual(before);
});

test("several players get the same without knowing, and it is gone by day", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  await startNight(page);
  await tray(page).click();
  await pane(page).getByRole("button", { name: "Write one" }).click();
  // Nobody sits in the other seats.
  await expect(pane(page).getByRole("group", { name: "To", exact: true }).getByRole("button")).toHaveText(["Ada", "Bo"]);
  await to(page, "Ada").click();
  await to(page, "Bo").click();
  await sendText(page, "You know each other");
  await expect(list(page)).toContainText("To Ada and Bo");
  await notice(ada).click();
  await expect(dialog(ada)).toContainText("You know each other");
  await expect(dialog(ada)).not.toContainText("Ada and Bo");
  await expect(list(page).getByRole("listitem").filter({ hasText: "Ada" })).toContainText("Opened");
  await expect(list(page).getByRole("listitem").filter({ hasText: "Bo" })).toContainText("Not opened");

  // It can't be undone once someone was told something, and the night goes on with a warning.
  await page.getByRole("button", { name: "Go to day" }).click();
  const doubt = page.getByRole("dialog", { name: "Confirm" });
  await expect(doubt).toContainText("Bo hasn't opened a night message.");
  await doubt.getByRole("button", { name: "Do it anyway" }).click();
  await expect(page.locator(".standing")).toContainText("Day 1");
  await expect(dialog(ada)).toBeHidden();
  await expect(ada.getByRole("button", { name: /Night messages/ })).toHaveCount(0);
  await expect(notice(bo)).toHaveCount(0);
  await expect(pane(page).getByRole("button", { name: "Write one" })).toHaveCount(0);
  await expect(list(page)).toContainText("You know each other");

  // The storyteller has every night.
  await goOn(page, "Night 2");
  await writeTo(page, "Bo");
  await sendText(page, "Sleep well");
  await expect(list(page)).not.toContainText("You know each other");
  await list(page).getByRole("button", { name: "Earlier nights" }).click();
  await expect(list(page).getByRole("heading")).toHaveText(["Night 2", "Night 1"]);
  await pane(page).getByLabel("Whose messages").selectOption("Ada");
  await expect(list(page)).not.toContainText("Sleep well");
  await expect(list(page)).toContainText("You know each other");
});

test("a copy of the board says only what is left in it", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await startNight(page);
  await addReminder(page, "Hal", "Keep quiet", { custom: true });
  await expect(seat(page, "Hal")).toHaveAttribute("aria-label", /Keep quiet/);
  await page.keyboard.press("Escape");
  const board = await seat(page, "Hal").getAttribute("aria-label");

  await writeTo(page, "Ada");
  await add(page, "Copy of the board");
  const preview = pane(page).locator(".preview");
  await expect(preview).toContainText("Keep quiet");
  await expect(preview).toContainText("Saboteur");
  for (const what of ["characters", "sides", "reminder tokens"]) {
    await pane(page).getByRole("button", { name: `Hide ${what}` }).click();
  }
  await expect(preview).not.toContainText("Keep quiet");
  await pane(page).locator("summary", { hasText: "Dee" }).click();
  await pane(page).getByRole("combobox", { name: "Character" }).selectOption("Cook");
  await send(page).click();
  const sure = page.getByRole("dialog", { name: "Send a copy of the board" });
  await expect(sure.getByRole("heading")).toHaveText("Send this to Ada?");
  await sure.getByRole("button", { name: "Go back" }).click();
  await expect(notice(ada)).toHaveCount(0);
  await send(page).click();
  await sure.getByRole("button", { name: "Send it" }).click();

  await notice(ada).click();
  const copy = dialog(ada).locator(".copy");
  await expect(copy.getByRole("listitem")).toHaveText(["Ada", "Bo", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"].map(
    (name) => (name === "Dee" ? "CookDee" : ["Bo", "Cy"].includes(name) ? SEATS[name === "Bo" ? 1 : 2] : name),
  ));
  expect(await seat(page, "Hal").getAttribute("aria-label")).toBe(board);
});

test("a spectator with the board only reads along", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await startNight(page);
  await wes.getByRole("button", { name: "Ask to see the board" }).click();
  await page.getByRole("button", { name: "Show it" }).click();
  await expect(seat(wes, "Hal")).toHaveAttribute("aria-label", /^Hal, \w/);
  await expect(tray(wes)).toHaveCount(0);
  await writeTo(page, "Ada");
  await sendText(page, "Good night");
  await tray(wes).click();
  await expect(list(wes)).toContainText("Good night");
  await expect(list(wes)).toContainText("Not opened");
  await expect(pane(wes).getByRole("button", { name: /Write/ })).toHaveCount(0);
  await expect(notice(ada)).toBeVisible();
});
