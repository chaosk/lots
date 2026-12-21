// Night messages from storytellers to players, and their answers. See
// specs/004-night-communication.
import type { Locator } from "@playwright/test";
import { addReminder, goOn, reminder, seat, sessionFor, setCharacter, sitDown, startNight } from "./board";
import { ANSWERED, close, draft, messages, part, ready, said, send, SENT, told, UNDERSTOOD, wake, write } from "./night";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Seat 3", "Dee", "Eli", "Fen", "Gus", "Hal"];

test("a player is told something and answers, and nobody else knows", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await seat(page, "Ada").click();
  await expect(page.getByRole("button", { name: /^Wake/ })).toHaveCount(0);
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await startNight(page);
  await setCharacter(page, "Ada", "Diver");
  await expect(ada.getByRole("button", { name: /^Night messages/ })).toHaveCount(0);
  const own = (await seat(ada, "Ada").getAttribute("aria-label"))!;
  // Once a character dealt to them has finished turning in.
  for (const one of [bo, wes]) await expect(one.locator(".flip.arrives")).toHaveCount(0);
  const before = await Promise.all([bo, wes].map((one) => one.locator(".board").innerHTML()));

  // A ready message knows what the board does. What is pressed is added, and what
  // is pressed in the message is gone from it.
  await wake(page, "Ada");
  await expect(send(page)).toBeDisabled();
  await ready(page, "You are").click();
  await expect(draft(page).locator(".part")).toHaveText([/^You are/, /^Diver/]);
  await part(page, "5").click();
  await part(page, "No").click();
  await draft(page).getByRole("button", { name: /^5\b.*take it out$/ }).click();
  await write(page, "Pick <b>one</b>");
  await expect(draft(page).locator(".part")).toHaveText([/^You are/, /^Diver/, /^No/, /^Pick <b>one<\/b>/]);
  await send(page).click();
  await expect(messages(page)).toBeHidden();
  await told(page, "Ada", SENT);

  // It is there at once, and her own screen stays as it was.
  await expect(messages(ada)).toBeVisible();
  await expect(said(ada).locator(".part")).toHaveText(["You are", "Diver", "No", "Pick <b>one</b>"]);
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", own);
  await expect(part(ada, "Good")).toHaveCount(0);
  // Another comes while she is looking.
  await wake(page, "Ada");
  await write(page, "And another");
  await send(page).click();
  await expect(said(ada)).toHaveCount(2);
  await expect(said(ada).last()).toContainText("And another");

  await part(ada, "Yes").click();
  await part(ada, "Player").click();
  await seat(ada, "Hal").click();
  await part(ada, "Character").click();
  await messages(ada).getByRole("button", { name: "Cook" }).click();
  await write(ada, "If that counts");
  await send(ada).click();
  await expect(messages(ada)).toBeHidden();
  await told(page, "Ada", ANSWERED);

  // Reading it closes the eye again.
  await wake(page, "Ada");
  await expect(said(page)).toHaveCount(3);
  await expect(said(page).last()).toContainText("Received");
  await expect(said(page).last().locator(".part")).toHaveText(["Yes", "Hal", "Cook", "If that counts"]);
  await close(page);
  await told(page, "Ada", SENT);

  // She can read it again, and thinks again.
  await ada.getByRole("button", { name: /^Night messages/ }).click();
  await expect(said(ada)).toHaveCount(3);
  await messages(ada).getByRole("button", { name: "Understood" }).click();
  await told(page, "Ada", /new answer: understood/);
  // The mark itself opens the window too, and then it has been read.
  await page.getByRole("button", { name: "Ada: night messages" }).click();
  await expect(said(page)).toHaveCount(4);
  await close(page);
  await told(page, "Ada", UNDERSTOOD);
  expect(await Promise.all([bo, wes].map((one) => one.locator(".board").innerHTML()))).toEqual(before);
});

test("a ready message asks for what it needs", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  await sitDown(page, code, guest, ["Ada"], SEATS);
  await startNight(page);
  await setCharacter(page, "Ada", "Netmender");
  await wake(page, "Ada");
  // This one needs a player, and then a character.
  await ready(page, "Washed up").click();
  await expect(messages(page)).toBeHidden();
  await expect(page.getByRole("heading", { name: "Select a player" })).toBeVisible();
  await seat(page, "Gus").click();
  await messages(page).getByRole("button", { name: "Cook" }).click();
  await expect(draft(page).locator(".part")).toHaveText([/^Gus/, /^Cook/]);
  // Going back leaves what is already there, and asks for nothing more.
  await ready(page, "From now on").click();
  await expect(messages(page).getByRole("heading", { name: "Select a character" })).toBeVisible();
  await messages(page).getByRole("button", { name: "Cancel" }).click();
  await expect(draft(page).locator(".part")).toHaveCount(3);

  // A draft stays until it is sent or thrown away.
  await close(page);
  await wake(page, "Ada");
  await expect(draft(page).locator(".part")).toHaveCount(3);
  await messages(page).getByRole("button", { name: "Throw the message away" }).click();
  await expect(draft(page).locator(".part")).toHaveCount(0);
  await expect(send(page)).toBeDisabled();
});

test("several players get the same without knowing, and it is gone by day", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  await startNight(page);
  // Bo isn't there to see it.
  await bo.goto("/");
  await wake(page, "Ada");
  await messages(page).getByRole("button", { name: "Send it to someone else too" }).click();
  // Nobody sits in the other seats.
  await expect(page.locator("[data-seat]:has(.nameable)")).toHaveCount(2);
  await seat(page, "Bo").click();
  await seat(page, "Gus").click();
  await page.getByRole("button", { name: "Done", exact: true }).click();
  await expect(messages(page).getByRole("heading", { level: 2 })).toHaveText("Wake Ada and Bo");
  await write(page, "You know each other");
  await send(page).click();
  await told(page, "Ada", SENT);
  await told(page, "Bo", SENT);
  await expect(said(ada)).toContainText("You know each other");
  await expect(messages(ada)).not.toContainText("Bo");
  await wake(page, "Bo");
  await expect(said(page)).toContainText("also to Ada");
  await expect(said(page)).toContainText("not seen yet");
  await close(page);

  // The night goes on with a warning.
  await page.getByRole("button", { name: "Go to day" }).click();
  const doubt = page.getByRole("dialog", { name: "Confirm" });
  await expect(doubt).toContainText("Bo hasn't opened a night message.");
  await doubt.getByRole("button", { name: "Do it anyway" }).click();
  await expect(page.locator(".standing")).toContainText("Day 1");
  await expect(messages(ada)).toBeHidden();
  await expect(ada.getByRole("button", { name: /Night messages/ })).toHaveCount(0);
  await expect(page.locator(".wakes")).toHaveCount(0);
  await bo.goto(`/sessions/${code}`);
  await expect(seat(bo, "Ada")).toBeVisible();
  await expect(messages(bo)).toBeHidden();

  // The storyteller has every night.
  await goOn(page, "Night 2");
  await wake(page, "Bo");
  await write(page, "Sleep well");
  await send(page).click();
  await expect(said(bo)).toHaveCount(1);
  await wake(page, "Bo");
  await expect(messages(page).getByRole("heading", { level: 3 })).toHaveText(["Night 1", "Night 2"]);
  await expect(said(page)).toHaveText([/You know each other/, /Sleep well/]);
});

test("only a character that sees the board is sent a copy, and it can say something else", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  await startNight(page);
  await setCharacter(page, "Ada", "Smuggler");
  await setCharacter(page, "Bo", "Diver");
  await addReminder(page, "Hal", "Keep quiet", { custom: true });
  await expect(seat(page, "Hal")).toHaveAttribute("aria-label", /Keep quiet/);
  await page.keyboard.press("Escape");
  const board = await seat(page, "Hal").getAttribute("aria-label");
  await wake(page, "Bo");
  await expect(ready(page, "You are")).toBeVisible();
  await expect(ready(page, "Show the board")).toHaveCount(0);
  await close(page);

  await wake(page, "Ada");
  await ready(page, "Show the board").click();
  // It changes the way the board does.
  const copy = messages(page).locator(".copied");
  const copied = (within: Locator, name: string) => within.locator(`[data-seat][aria-label^="${name},"]`);
  await expect(copied(copy, "Hal")).toHaveAttribute("aria-label", /Keep quiet/);
  await expect(copied(copy, "Ada")).toHaveAttribute("aria-label", /^Ada, Smuggler/);
  await copied(copy, "Dee").click();
  await copy.getByRole("button", { name: "Change character" }).click();
  await page.getByRole("dialog", { name: "Choose a character" }).getByRole("button", { name: /^Cook( In play)?$/ }).click();
  await expect(copied(copy, "Dee")).toHaveAttribute("aria-label", /^Dee, Cook/);
  await copied(copy, "Dee").click();
  await reminder(page, "Keep quiet", copy);
  await copy.getByRole("button", { name: /^Remove/ }).click();
  await expect(copied(copy, "Hal")).not.toHaveAttribute("aria-label", /Keep quiet/);
  await messages(page).getByRole("button", { name: "Add to the message" }).click();
  await expect(draft(page)).toContainText("Copy of the board");
  // Nobody else gets it along with her.
  await messages(page).getByRole("button", { name: "Send it to someone else too" }).click();
  await expect(page.locator("[data-seat]:has(.nameable)")).toHaveCount(1);
  await seat(page, "Bo").click();
  await page.getByRole("button", { name: "Done", exact: true }).click();
  await expect(messages(page).getByRole("heading", { level: 2 })).toHaveText("Wake Ada");
  await send(page).click();

  const shown = said(ada).locator(".copied");
  await expect(shown.locator("[data-seat]")).toHaveCount(8);
  await expect(copied(shown, "Dee")).toHaveAttribute("aria-label", /^Dee, Cook/);
  await expect(copied(shown, "Hal")).not.toHaveAttribute("aria-label", /Keep quiet/);
  // It is the board of that moment. The real one is as it was, and goes its own way.
  expect(await seat(page, "Hal").getAttribute("aria-label")).toBe(board);
  await setCharacter(page, "Dee", "Mapmaker");
  await expect(seat(page, "Dee")).toHaveAttribute("aria-label", /Mapmaker/);
  await expect(copied(shown, "Dee")).toHaveAttribute("aria-label", /^Dee, Cook/);
});

test("a spectator with the board only reads along", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await startNight(page);
  await setCharacter(page, "Ada", "Cook");
  await wes.getByRole("button", { name: "Ask to see the board" }).click();
  await page.getByRole("button", { name: "Show it" }).click();
  // Their screen has become one that sees the board.
  await expect(wes.getByRole("button", { name: /^First night/ })).toBeVisible();
  await seat(wes, "Ada").click();
  await expect(seat(wes, "Ada")).toHaveAttribute("aria-pressed", "false");
  await expect(wes.locator(".popover:visible")).toHaveCount(0);
  await wake(page, "Ada");
  await write(page, "Good night");
  await send(page).click();
  await expect(messages(ada)).toBeVisible();
  await told(wes, "Ada", SENT);
  // Now there is something to read, the mark on her token opens it.
  await wes.getByRole("button", { name: "Ada: night messages" }).click();
  await expect(said(wes)).toContainText("Good night");
  await expect(draft(wes)).toHaveCount(0);
  await expect(send(wes)).toHaveCount(0);
});
