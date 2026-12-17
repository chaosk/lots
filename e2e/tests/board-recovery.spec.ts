import { circle, EIGHT, openVote, sessionFor, seat, showTab, startDay, startNight } from "./board";
import { test as crashing } from "./server";
import { expect, test } from "./support";

crashing("nothing is lost when the server stops during a vote", async ({ page, address, server }) => {
  await sessionFor(page, address);
  await startDay(page);
  await openVote(page, "Ada", "Bo");
  for (const name of ["Ada", "Cy", "Dee"]) {
    await seat(page, name).click();
    await expect(seat(page, name)).toHaveAttribute("aria-label", /, voting/);
  }
  const before = await page.locator("[data-seat]").evaluateAll((all) => all.map((one) => one.ariaLabel));

  await server.kill();
  await expect(page.locator(".standing").getByRole("status")).toHaveText(/^Connection lost\./);
  // The game can still be read, but not changed.
  await expect(page.getByRole("heading", { name: "Ada nominated Bo" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Close the vote" })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Go to night" })).toBeDisabled();

  await server.start();
  await expect(page.getByText("Connection lost.")).toHaveCount(0, { timeout: 10_000 });
  const after = await page.locator("[data-seat]").evaluateAll((all) => all.map((one) => one.ariaLabel));
  expect(after).toEqual(before);
  await seat(page, "Eli").click();
  await expect(page.getByText("4 of 4 votes needed")).toBeVisible();
  await page.getByRole("button", { name: "Close the vote" }).click();
  await page.getByRole("button", { name: "Votes", exact: true }).click();
  await expect(page.getByRole("row", { name: "Ada Bo Execution 4" })).toBeVisible();
});

test("a second window follows the first", async ({ page, address, context }) => {
  const code = await sessionFor(page, address, ["Ada", "Bo", "Cy"]);
  const second = await context.newPage();
  await second.goto(`/sessions/${code}`);
  await expect(seat(second, "Cy")).toBeVisible();
  await page.getByRole("button", { name: "Add a seat" }).click();
  await expect(seat(second, "Seat 1")).toBeVisible();
  expect(await circle(second)).toEqual(["Ada", "Bo", "Cy", "Seat 1"]);
});

test("signing out elsewhere closes the board", async ({ page, address, context }) => {
  await sessionFor(page, address, ["Ada", "Bo"]);
  const second = await context.newPage();
  await second.goto("/account");
  await second.getByRole("button", { name: "Sign out", exact: true }).first().click();
  await expect(second.getByLabel("Email address")).toBeVisible();
  await expect(seat(page, "Ada")).toHaveCount(0);
  await expect(page.getByLabel("Email address")).toBeVisible();
});

test("the end is revealed one by one, and can be called off", async ({ page, address }) => {
  await sessionFor(page, address);
  await startNight(page);
  const character = (await seat(page, "Bo").getAttribute("aria-label"))!.split(", ")[1];
  const reveal = async () => {
    await page.getByRole("button", { name: "End game" }).click();
    await page.getByRole("button", { name: "Good won" }).click();
    await expect(page.getByRole("heading", { name: "The final reveal" })).toBeVisible();
  };
  await reveal();
  // Others may be looking, so nothing is given away before its turn.
  await expect(page.getByRole("button", { name: /^Reveal (Ada|Bo|Cy|Dee|Eli|Fen|Gus|Hal)$/ })).toHaveCount(8);
  const stage = page.getByRole("region", { name: "The final reveal" });
  await expect(stage).not.toContainText(character);
  await expect(stage).not.toContainText("Good");
  await page.getByRole("button", { name: "Reveal Bo" }).click();
  await expect(seat(page, "Bo")).toHaveAttribute("aria-label", `Bo, ${character}`);

  await page.getByRole("button", { name: "Cancel the reveal" }).click();
  await expect(page.getByRole("heading", { name: "Night 1", exact: true })).toBeVisible();

  await reveal();
  await expect(page.getByRole("button", { name: "Reveal Bo" })).toBeVisible();
  await page.getByRole("button", { name: "Reveal the winner" }).click();
  await expect(page.getByText("has won")).toBeVisible();
  await page.getByRole("button", { name: "Show everything and end the game" }).click();
  await expect(page.getByRole("heading", { name: "The game has ended" })).toBeVisible();
  await expect(seat(page, "Bo")).toHaveAttribute("aria-label", `Bo, ${character}`);

  // The board is back as it was, to look at but not to change.
  await expect(stage).toHaveCount(0);
  await expect(page.getByRole("region", { name: "The circle" })).toContainText("Good");
  await expect(page.getByText("has won")).toBeVisible();
  await expect(page.getByRole("button", { name: /^(End game|Votes|Go to day)$/ })).toHaveText(["Votes"]);
  await expect(page.getByLabel("Start a timer")).toHaveCount(0);
  await seat(page, "Bo").click();
  await expect(page.getByRole("heading", { name: "Bo", exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Mark dead" })).toHaveCount(0);
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("button", { name: "Setup", exact: true }).click();
  await expect(page.getByRole("group", { name: "Show" }).getByRole("button")).toHaveText([/Game/]);
  await expect(page.getByText("Change the files")).toBeVisible();

  await page.goto("/");
  await expect(page.getByText("Good won")).toBeVisible();
});

test("clearing the board goes back to before the game, with everyone in their seats", async ({ page, address }) => {
  await sessionFor(page, address);
  await startNight(page);
  await seat(page, "Cy").click();
  await page.getByRole("button", { name: "Watched Lampkeeper" }).click();
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /markers: Watched$/);
  await showTab(page, "Circle");
  await page.getByRole("button", { name: "Clear the board" }).click();
  await expect(page.getByText("Everyone keeps their seat and name")).toBeVisible();
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(page.locator(".standing")).toContainText("Night 1");

  await page.getByRole("button", { name: "Clear the board" }).click();
  await page.getByRole("button", { name: "Do it anyway" }).click();
  await expect(page.getByRole("heading", { name: "Setting up" })).toBeVisible();
  expect(await circle(page)).toEqual(EIGHT);
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", "Cy, no character");
});
