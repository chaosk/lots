// Taking part with a keyboard, and automated checks of what players and
// spectators see, in light and dark, on computers and phones.
import { addReminder, nominate, pace, sessionFor, seat, setCharacter, sitDown, startDay, startNight } from "./board";
import { ANSWERED, close, messages, part, ready, said, send, SENT, told, wake } from "./night";
import { expect, expectAccessible, tabTo, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Seat 3", "Dee", "Eli", "Fen", "Gus", "Hal"];

test("what players and spectators see passes automated checks", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  const wes = await guest("Wes");
  await wes.goto("/");
  await expectAccessible(wes);
  await wes.goto(`/sessions/${code}`);
  await wes.getByRole("button", { name: /^Text/ }).click();
  await wes.getByRole("textbox", { name: "Message" }).fill("Hello");
  await wes.keyboard.press("Enter");
  await expect(wes.getByRole("log")).toContainText("Hello");
  await expectAccessible(wes);

  await startDay(page);
  await setCharacter(ada, "Hal", "Cook");
  await addReminder(ada, "Hal", "Quiet today", { custom: true });
  await expect(seat(ada, "Hal")).toHaveAttribute("aria-label", /Quiet today/);
  await expectAccessible(ada);
  await ada.keyboard.press("Escape");

  await pace(page, 500);
  // Nominations are made with the controls out of the way.
  const setup = page.getByRole("button", { name: "Setup", exact: true });
  if ((await setup.getAttribute("aria-expanded")) === "true") await setup.click();
  await expect(setup).toHaveAttribute("aria-expanded", "false");
  await nominate(page, "Gus", "Hal");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await page.getByRole("button", { name: "Pause", exact: true }).click();
  await ada.getByRole("button", { name: "Raise hand" }).click();
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /, voting/);
  await expectAccessible(ada);
  await expectAccessible(page);
  await page.getByRole("button", { name: "Resume" }).click();
  await expect(ada.getByText("You voted")).toBeVisible({ timeout: 15_000 });
  await expectAccessible(ada);

  await wes.getByRole("button", { name: "Ask to see the board" }).click();
  await expect(page.getByRole("button", { name: "Show it" })).toBeVisible();
  await expectAccessible(page);
  await page.getByRole("button", { name: "Show it" }).click();
  await expect(seat(wes, "Hal")).toHaveAttribute("aria-label", /^Hal, \w/);
  await expectAccessible(wes);
  await page.getByRole("button", { name: /^Session,/ }).click();
  const session = page.getByRole("dialog", { name: "This session" });
  await session.getByRole("button", { name: "Change the code" }).click();
  await expectAccessible(page);
  await session.getByRole("button", { name: "Remove from the session: Ada" }).click();
  await expect(ada.getByRole("heading", { name: "You were removed from this session" })).toBeVisible();
  await expectAccessible(ada);
});

test("someone sits down, votes and leaves with the keyboard alone", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const ada = await guest("Ada");
  await ada.goto(`/sessions/${code}`);
  await expect(seat(ada, "Seat 1")).toBeVisible();
  await tabTo(ada, "button", /^Seat 1,/);
  await ada.keyboard.press("Enter");
  await expect(seat(page, "Ada")).toBeVisible();
  await startDay(page);
  await nominate(page, "Gus", "Hal");
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await tabTo(ada, "button", /^Raise hand$/);
  await ada.keyboard.press("Enter");
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /, voting/);
  await tabTo(ada, "button", /^Session,/);
  await ada.keyboard.press("Enter");
  await tabTo(ada, "button", "Leave session");
  await ada.keyboard.press("Enter");
  await ada.waitForURL("/");
});

test("night messages work with a keyboard and pass automated checks", async ({ page, address, guest }) => {
  test.slow();
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await startNight(page);
  await setCharacter(page, "Ada", "Smuggler");
  await wake(page, "Ada");
  await expect(messages(page).getByRole("heading", { level: 2 })).toBeFocused();
  await expectAccessible(page);
  await close(page);
  await wake(page, "Ada");
  await part(page, "3").press("Enter");
  await part(page, "Evil").press("Enter");
  await part(page, "Player").press("Enter");
  await expect(messages(page)).toBeHidden();
  await expectAccessible(page);
  await seat(page, "Dee").press("Enter");
  await part(page, "Character").press("Enter");
  // Its search box takes the keyboard, to type a name straight away.
  await expect(messages(page).getByRole("searchbox", { name: "Search characters" })).toBeFocused();
  await expectAccessible(page);
  await messages(page).getByRole("button", { name: "Diver" }).press("Enter");
  await ready(page, "Show the board").press("Enter");
  const copy = messages(page).locator(".copied");
  await copy.locator('[data-seat][aria-label^="Dee,"]').press("Enter");
  await expectAccessible(page);
  await copy.getByRole("button", { name: "Change character" }).press("Enter");
  await expect(page.getByRole("dialog", { name: "Choose a character" })).toBeVisible();
  await expectAccessible(page);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("dialog", { name: "Choose a character" })).toBeHidden();
  await messages(page).getByRole("button", { name: "Add to the message" }).press("Enter");
  await expectAccessible(page);
  await send(page).press("Enter");
  await told(page, "Ada", SENT);

  await expect(messages(ada).getByRole("heading", { name: "Night messages" })).toBeFocused();
  await expectAccessible(ada);
  await tabTo(ada, "button", "Yes");
  await ada.keyboard.press("Space");
  await tabTo(ada, "button", "Send");
  await ada.keyboard.press("Enter");
  await expect(messages(ada)).toBeHidden();
  await told(page, "Ada", ANSWERED);
  await expectAccessible(page);

  // The mark of whoever has answered opens their window.
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Ada: night messages" }).press("Enter");
  await expect(said(page).last()).toContainText("Yes");
  await expectAccessible(page);
  await close(page);
  await ada.getByRole("button", { name: "Night messages" }).press("Enter");
  await expect(said(ada)).toHaveCount(2);
  await close(ada);
});
