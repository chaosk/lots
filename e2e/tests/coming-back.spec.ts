// Losing the connection and coming back, and sessions that end. FR-022 to
// FR-025, FR-041 and FR-042 of specs/003-remote-sessions. What takes minutes is
// tested with a clock of its own in tests/coming_back.rs.
import { deal, sessionFor, seat, sitDown } from "./board";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];

test("a player who reloads is back in their seat with their character", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  await deal(page);
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", /^Ada, your seat, \w/);
  const before = await seat(ada, "Ada").getAttribute("aria-label");
  await ada.reload();
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", before!, { timeout: 3000 });

  // The others see that she is disconnected.
  await ada.goto("/");
  await expect(seat(bo, "Ada")).toHaveAttribute("aria-label", /disconnected/);
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /disconnected/);
  await expect(ada.getByText("You have a seat")).toBeVisible();
  await ada.getByRole("link", { name: `Reopen ${code}` }).click();
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", before!);
  await expect(seat(bo, "Ada")).not.toHaveAttribute("aria-label", /disconnected/);
});

test("leaving the session gives the seat up", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  const id = await seat(page, "Ada").getAttribute("data-seat");
  await ada.keyboard.press("l");
  await ada.getByRole("button", { name: "Leave session" }).click();
  await ada.waitForURL("/");
  await expect(page.getByText("You have 1 session")).toHaveCount(0);
  // The seat has its number again.
  await expect(page.locator(`[data-seat="${id}"]`)).toHaveAttribute("aria-label", /^Seat \d+, no character$/);
});

test("everyone hears when the storyteller is away, and when the session is deleted", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  test.setTimeout(120_000);
  await page.goto("/");
  // Someone who only reloads the page is back before anyone has to know.
  await ada.waitForTimeout(5_000);
  await expect(ada.getByText(/this session closes in/)).toHaveCount(0);
  await expect(ada.getByText(/this session closes in 14:[23]\d/)).toBeVisible({ timeout: 40_000 });
  await page.getByRole("link", { name: `Reopen ${code}` }).click();
  await expect(ada.getByText(/this session closes in/)).toHaveCount(0);
  await page.goto("/");
  await page.getByRole("button", { name: `Delete ${code}` }).click();
  await page.getByRole("button", { name: "Delete for good" }).click();
  await expect(ada.getByRole("heading", { name: "This session is closed" })).toBeVisible();
  await expect(ada.getByText("Its storyteller deleted it")).toBeVisible();
  await ada.getByRole("link", { name: "Go to your sessions" }).click();
  await expect(ada.getByText("You have no sessions at the moment.")).toBeVisible();
});

test("a player whose seat is freed or removed can sit down again", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  const id = await seat(page, "Ada").getAttribute("data-seat");
  await page.getByRole("button", { name: /^Session,/ }).click();
  const session = page.getByRole("dialog", { name: "This session" });
  await session.getByRole("button", { name: "Free the seat: Ada" }).click();
  await expect(ada.getByText("Select an empty seat to sit down")).toBeVisible();
  await ada.locator(`[data-seat="${id}"]`).click();
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", /your seat/);
});
