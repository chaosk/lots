// Taking part with a keyboard, and automated checks of what players and
// spectators see, in light and dark, on computers and phones.
import { addReminder, nominate, sessionFor, seat, setCharacter, showTab, sitDown, startDay, startNight } from "./board";
import { add, dialog, list, notice, pane, send, to } from "./night";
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

  await showTab(page, "Game");
  await page.getByLabel("Speed of the pointer").selectOption("500");
  await page.getByRole("button", { name: "Setup", exact: true }).click();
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
  await page.getByRole("button", { name: "Session", exact: true }).click();
  const session = page.getByRole("dialog", { name: "This session" });
  await session.getByText("Ada", { exact: true }).click();
  await session.getByRole("button", { name: "Change the code" }).click();
  await expectAccessible(page);
  await session.getByRole("button", { name: "Remove from the session" }).click();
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
  await tabTo(ada, "button", "Session");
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
  await page.keyboard.press("m");
  await expect(list(page)).toBeVisible();
  await expectAccessible(page);
  await pane(page).getByRole("button", { name: "Write one" }).press("Enter");
  await to(page, "Ada").press("Space");
  for (const kind of ["Number", "Players", "Yes or no", "Good or evil", "Understood", "Characters"]) await add(page, kind);
  await pane(page).getByLabel("Number", { exact: true }).fill("3");
  await pane(page).getByRole("group", { name: "Players" }).getByRole("button", { name: "Dee" }).press("Enter");
  await pane(page).getByRole("button", { name: "Yes", exact: true }).press("Enter");
  await pane(page).getByRole("button", { name: "Evil", exact: true }).press("Enter");
  await pane(page).getByLabel("Add a character").selectOption("Diver");
  await add(page, "Copy of the board");
  await pane(page).locator("summary", { hasText: "Dee" }).click();
  await expectAccessible(page);
  await send(page).press("Enter");
  const sure = page.getByRole("dialog", { name: "Send a copy of the board" });
  await expect(sure).toBeVisible();
  await expectAccessible(page);
  await sure.getByRole("button", { name: "Send it" }).press("Enter");
  await expect(list(page)).toContainText("Not opened");

  await expect(notice(ada)).toBeVisible();
  await expectAccessible(ada);
  await ada.keyboard.press("m");
  await expect(dialog(ada).getByRole("heading", { name: "Night messages" })).toBeFocused();
  await tabTo(ada, "button", "Understood");
  await ada.keyboard.press("Space");
  await tabTo(ada, "button", "Send");
  await ada.keyboard.press("Enter");
  await expect(dialog(ada)).toContainText("You replied");
  await expectAccessible(ada);
  await ada.keyboard.press("Escape");
  await expect(dialog(ada)).toBeHidden();
  await expectAccessible(page);

  // M again puts the tray away, and T opens the other one in its place.
  await page.keyboard.press("m");
  await expect(list(page)).toHaveCount(0);
  await page.keyboard.press("m");
  await expect(list(page)).toBeVisible();
  await page.keyboard.press("t");
  await expect(list(page)).toHaveCount(0);
  await expect(page.getByRole("log")).toBeVisible();
});
