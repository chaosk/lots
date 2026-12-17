// Taking part with a keyboard, and automated checks of what players and
// spectators see, in light and dark, on computers and phones.
import { nominate, sessionFor, seat, showTab, sitDown, startDay } from "./board";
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
  await page.getByRole("button", { name: "Send characters" }).click();
  await seat(ada, "Hal").click();
  await ada.getByRole("complementary", { name: "Controls" }).getByLabel("Character").selectOption({ label: "Cook" });
  await ada.getByLabel("A marker of your own").fill("Quiet today");
  await ada.keyboard.press("Enter");
  await expect(seat(ada, "Hal")).toHaveAttribute("aria-label", /Quiet today/);
  await expectAccessible(ada);
  await ada.getByRole("button", { name: "Close", exact: true }).click();

  await showTab(page, "Game");
  await page.getByLabel("Speed of the pointer").selectOption("500");
  await page.getByRole("button", { name: "Setup", exact: true }).click();
  await nominate(page, "Gus", "Hal");
  await page.getByRole("button", { name: "Start the pointer" }).click();
  await page.getByRole("button", { name: "Pause", exact: true }).click();
  await ada.getByRole("button", { name: "Raise hand" }).click();
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /, voting/);
  await expectAccessible(ada);
  await expectAccessible(page);
  await page.getByRole("button", { name: "Resume" }).click();
  await expect(ada.locator(".result")).toBeVisible({ timeout: 15_000 });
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
  await page.getByRole("button", { name: "Start the pointer" }).click();
  await tabTo(ada, "button", /^Raise hand$/);
  await ada.keyboard.press("Enter");
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /, voting/);
  await tabTo(ada, "button", "Session");
  await ada.keyboard.press("Enter");
  await tabTo(ada, "button", "Leave session");
  await ada.keyboard.press("Enter");
  await ada.waitForURL("/");
});
