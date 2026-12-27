// A game at a table, which only its storyteller uses (specs/009-in-person-play).
import { addPlayers, deal, EIGHT, markDead, member, seat } from "./board";
import { expect, test } from "./support";

test("a storyteller runs a game at a table, with nothing to join, talk or vote in", async ({ page, address }) => {
  await member(page, address);
  await page.getByRole("checkbox", { name: "In person" }).check();
  await page.getByRole("button", { name: "Create session" }).click();
  await page.waitForURL(/\/sessions\//);
  await page.getByRole("button", { name: "Use the example" }).click();
  await expect(page.getByRole("heading", { name: "The circle" })).toBeVisible();
  await addPlayers(page, EIGHT);
  await expect(seat(page, "Hal")).toBeVisible();

  // FR-003: nothing to share, and nobody to talk with.
  await page.getByRole("button", { name: /^Session,/ }).click();
  const session = page.getByRole("dialog", { name: "This session" });
  await expect(session.getByText("In person: the game is at the table")).toBeVisible();
  await expect(session.getByRole("button", { name: "Copy link" })).toBeHidden();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("button", { name: /^Text/ })).toHaveCount(0);

  // FR-005: characters, the night order, and deaths by day.
  await deal(page);
  await page.getByRole("button", { name: "Go to night" }).click();
  await page.keyboard.press("o");
  await expect(page.getByRole("region", { name: "First night" }).getByRole("listitem").first()).toBeVisible();
  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(page.getByRole("button", { name: "Go to night" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Votes", exact: true })).toHaveCount(0);
  await expect(page.getByRole("button", { name: /raise your hand/i })).toHaveCount(0);
  await seat(page, "Bo").click();
  await markDead(page, "Bo");

  // FR-007: listed as kept.
  await page.goto("/");
  await expect(page.getByText("In person · kept until you delete it")).toBeVisible();
});
