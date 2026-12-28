// What spectators have: the board, if a storyteller agrees. FR-043 to FR-046 of
// specs/003-remote-sessions. Their chat is in text.spec.ts.
import { markDead, seat, sessionFor, sitDown, startNight } from "./board";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];

test("a spectator sees the board once a storyteller agrees, and can't change it", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  await sitDown(page, code, guest, ["Ada"], SEATS);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await startNight(page);
  await wes.getByRole("button", { name: "Ask to see the board" }).click();
  await expect(wes.getByText("Waiting for a storyteller")).toBeVisible();
  await wes.getByRole("button", { name: "Stop asking" }).click();
  await expect(page.getByRole("button", { name: "Show it" })).toHaveCount(0);
  await wes.getByRole("button", { name: "Ask to see the board" }).click();
  await page.getByRole("button", { name: "Show it" }).click();

  const board = await seat(page, "Hal").getAttribute("aria-label");
  // The same, but what is empty they can still take.
  await expect(seat(wes, "Hal")).toHaveAttribute("aria-label", `${board!.replace(/, empty$/, "")}, sit here`);
  await markDead(page, "Ada");
  await expect(seat(wes, "Ada")).toHaveAttribute("aria-label", /death not announced/);
  // Whether the token has anything to show depends on the character dealt.
  await seat(wes, "Ada").click();
  await expect(wes.getByRole("button", { name: /^(Setup|Mark dead|Bring back to life|Take the death back|Go to day|Remove|Change character|Add a reminder token)/ })).toHaveCount(0);
  await wes.keyboard.press("Escape");
  await wes.getByRole("group", { name: "This game" }).getByRole("button", { name: /^Text/ }).click();
  await expect(wes.getByText("Others here can't see the board")).toBeVisible();

  // Without it, they can still sit down: whether that is fair is for the table.
  await page.getByRole("button", { name: /^Session,/ }).click();
  const session = page.getByRole("dialog", { name: "This session" });
  await session.getByRole("button", { name: "Stop showing the board: Wes" }).click();
  await expect(seat(wes, "Hal")).toHaveAttribute("aria-label", "Hal, sit here");
  await seat(wes, "Hal").click();
  await expect(seat(wes, "Wes")).toHaveAttribute("aria-label", /^Wes, your seat/);
});
