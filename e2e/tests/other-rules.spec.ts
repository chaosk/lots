// A pack with other rules for votes, and its own names for the two sides. See
// specs/002-storyteller-board/contracts/rules-pack.md.
import { readFileSync } from "node:fs";
import { addPlayers, createSession, markDead, member, nominate, openVote, PACK, popover, runVote, SCRIPT, seat, showTab, sitDown, startNight, vote } from "./board";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Bo", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];
const OWN = {
  ...JSON.parse(readFileSync(PACK, "utf8")),
  votes: { dead: "never", ties: "first", nominations: { made: 2, received: null } },
  sides: { good: "Islanders", evil: "Raiders" },
};

test("a pack changes how votes go, and names the sides", async ({ page, address, guest }) => {
  test.slow();
  await member(page, address);
  const code = await createSession(page);
  await showTab(page, "Circle");
  await addPlayers(page, SEATS);
  await showTab(page, "Game");
  const buffer = Buffer.from(JSON.stringify(OWN));
  await page
    .getByLabel("Import a rules pack from this device")
    .setInputFiles({ name: "own.json", mimeType: "application/json", buffer });
  await expect(page.getByText("Imported “Lighthouse”")).toBeVisible();
  await page.getByLabel("Import a script from this device").setInputFiles(SCRIPT);
  await expect(page.getByText("Imported “Night at Gull Rock”")).toBeVisible();
  await page.getByRole("button", { name: "Use these files" }).click();
  await expect(page.getByText("0 of 8 characters chosen.")).toBeVisible();
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await startNight(page);
  await markDead(page, "Ada");
  await page.getByRole("button", { name: "Go to day" }).click();
  await page.getByRole("button", { name: "Announce death: Ada" }).click();

  // The dead have no vote to keep or to use.
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", /, dead, no vote/);
  await expect(page.getByRole("button", { name: "Final vote of Ada" })).toHaveCount(0);
  await openVote(page, "Dee", "Eli");
  await expect(ada.getByText("The dead don't vote")).toBeVisible();
  await expect(ada.getByRole("button", { name: "Raise hand" })).toBeDisabled();
  await runVote(page);
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await expect(page.getByRole("button", { name: "Reset" })).toHaveCount(0);

  // A second nomination, of the same player, is as usual as the first.
  await vote(page, "Dee", "Eli");
  await nominate(page, "Dee", "Eli");
  await expect(page.getByText("Dee has already nominated as often as the rules allow today.")).toBeVisible();
  await page.getByRole("dialog", { name: "Confirm" }).getByRole("button", { name: "Cancel" }).click();

  // The sides have the pack's names wherever there are any.
  await page.keyboard.press("Escape");
  await seat(page, "Dee").click();
  const sides = popover(page, "Dee").getByRole("group", { name: "Alignment" });
  await expect(sides.getByRole("button")).toHaveText(["Islanders", "Raiders"]);
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "End game" }).click();
  await page.getByRole("button", { name: "Raiders won" }).click();
  await page.getByRole("button", { name: "Reveal the winner" }).click();
  for (const them of [page, ada]) await expect(them.locator(".winner")).toHaveText("Raiders");
  await page.getByRole("button", { name: "End game" }).click();
  await expect(page.getByRole("heading", { name: "The game has ended" })).toBeVisible();

  await page.goto("/");
  await expect(page.getByText("Ended, Raiders won")).toBeVisible();
  await page.goto("/library");
  await page.getByRole("link", { name: "Lighthouse" }).click();
  await expect(page.getByText("Players, raiders")).toBeVisible();
  const rules = page.locator("section", { has: page.getByRole("heading", { name: "Votes and deaths" }) });
  await expect(rules).toContainText("Each player makes 2 and receives any number a day");
  await expect(rules).toContainText("The first of them is executed");
  await expect(rules).toContainText("They don't vote for executions");
});
