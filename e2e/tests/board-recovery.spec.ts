import { addReminder, circle, EIGHT, openVote, runVote, sessionFor, seat, showTab, startDay, startNight } from "./board";
import { test as crashing } from "./server";
import { expect, test } from "./support";

crashing("nothing is lost when the server stops during a vote", async ({ page, address, server }) => {
  await sessionFor(page, address);
  await startDay(page);
  await openVote(page, "Ada", "Bo");
  // The storyteller decides how many it takes this time.
  await page.getByRole("button", { name: "Change how many votes it takes" }).click();
  await page.getByLabel("Votes it takes").fill("3");
  await page.getByLabel("Votes it takes").press("Enter");
  await expect(page.getByText("3 to execute")).toBeVisible();
  const before = await page.locator("[data-seat]").evaluateAll((all) => all.map((one) => one.ariaLabel));

  await server.kill();
  await expect(page.locator(".standing").getByRole("status")).toHaveText(/^Connection lost\./);
  // The game can still be read, but not changed.
  await expect(page.getByRole("heading", { name: "Ada nominated Bo" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Close", exact: true })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Start", exact: true })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Go to night" })).toBeDisabled();

  await server.start();
  await expect(page.getByText("Connection lost.")).toHaveCount(0, { timeout: 10_000 });
  const after = await page.locator("[data-seat]").evaluateAll((all) => all.map((one) => one.ariaLabel));
  expect(after).toEqual(before);
  await expect(page.getByText("3 to execute")).toBeVisible();
  await runVote(page);
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await page.getByRole("button", { name: "Votes", exact: true }).click();
  await expect(page.getByRole("row", { name: "Ada Bo Execution 0 3" })).toBeVisible();
});

test("a second window follows the first", async ({ page, address, context }) => {
  const code = await sessionFor(page, address, ["Ada", "Bo", "Cy"]);
  const second = await context.newPage();
  await second.goto(`/sessions/${code}`);
  await expect(seat(second, "Cy")).toBeVisible();
  await page.getByRole("button", { name: "Add a seat" }).click();
  await expect(seat(second, "Seat 4")).toBeVisible();
  expect(await circle(second)).toEqual(["Ada", "Bo", "Cy", "Seat 4"]);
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
  test.slow();
  await sessionFor(page, address);
  await startNight(page);
  const character = (await seat(page, "Bo").getAttribute("aria-label"))!.split(", ")[1];
  // Where the circle is and how large. Nothing about the reveal moves it.
  const places = () =>
    page.locator(".seat").evaluateAll((seats) =>
      seats.map((seat) => {
        const { x, y, width } = seat.getBoundingClientRect();
        return [x + scrollX, y + scrollY, width].map(Math.round);
      }),
    );
  await page.waitForTimeout(400);
  const before = await places();
  const reveal = async () => {
    await page.getByRole("button", { name: "End game" }).click();
    await page.getByRole("button", { name: "Good won" }).click();
    await expect(page.getByRole("heading", { name: "The final reveal" })).toBeVisible();
  };
  await reveal();
  // Others may be looking, so nothing is given away before its turn.
  await expect(page.getByRole("button", { name: /^Reveal (Ada|Bo|Cy|Dee|Eli|Fen|Gus|Hal)$/ })).toHaveCount(8);
  const stage = page.getByRole("region", { name: "The final reveal" });
  await expect(stage).not.toContainText(character, { useInnerText: true });
  await expect(stage).not.toContainText("Good", { useInnerText: true });
  await expect(page.getByRole("button", { name: /^(Setup|Bluffs|Characters|First night)/ })).toHaveCount(0);
  await expect(page.getByRole("list", { name: "Storytellers" })).toBeVisible();
  expect(await places()).toEqual(before);
  await page.getByRole("button", { name: "Reveal Bo" }).click();
  await expect(seat(page, "Bo")).toHaveAttribute("aria-label", `Bo, ${character}`);

  await page.getByRole("button", { name: "Cancel the reveal" }).click();
  await expect(page.getByRole("heading", { name: "Night 1", exact: true })).toBeVisible();
  expect(await places()).toEqual(before);

  await reveal();
  await expect(page.getByRole("button", { name: "Reveal Bo" })).toBeVisible();
  // A storyteller can look at what is next, which reveals nothing.
  const front = (name: string) => page.locator(".seat").filter({ has: page.getByRole("button", { name: `Reveal ${name}` }) }).locator(".front");
  await expect(front("Bo")).toBeHidden();
  if (await page.evaluate(() => matchMedia("(hover: hover)").matches)) {
    await page.mouse.move(5, 5);
    await page.mouse.move(40, 60);
    await page.getByRole("button", { name: "Reveal Bo" }).hover();
    await expect(front("Bo")).toBeVisible();
    await expect(front("Cy")).toBeHidden();
    await page.mouse.move(5, 5);
    await expect(front("Bo")).toBeHidden();
  }
  // Everyone who is left, one after the other.
  await page.getByRole("button", { name: "Reveal everyone" }).click();
  await expect(page.getByRole("button", { name: /^Reveal (Ada|Bo|Cy|Dee|Eli|Fen|Gus|Hal)$/ })).toHaveCount(6);
  await page.getByRole("button", { name: "Pause" }).click();
  await page.waitForTimeout(1500);
  await expect(page.getByRole("button", { name: /^Reveal (Cy|Dee|Eli|Fen|Gus|Hal)$/ })).not.toHaveCount(0);
  await page.getByRole("button", { name: "Reveal the winner" }).click();
  await expect(page.getByText("has won")).toBeVisible();
  await page.getByRole("button", { name: "End game" }).click();
  await expect(page.getByRole("heading", { name: "In between games" })).toBeVisible();
  await expect(seat(page, "Bo")).toHaveAttribute("aria-label", `Bo, ${character}`);

  // The board is back as it was, to look at but not to change.
  await expect(stage).toHaveCount(0);
  await expect(page.getByRole("region", { name: "The circle" })).toContainText("Good");
  await expect(page.getByText("has won")).toBeVisible();
  await expect(page.getByRole("button", { name: /^(End game|Votes|Go to day)$/ })).toHaveText(["Votes"]);
  // The timer stays, for talking it over after.
  await expect(page.getByRole("button", { name: "Timer", exact: true })).toBeVisible();
  await seat(page, "Bo").click();
  // With nothing left to change, the seat isn't even taken up.
  await expect(seat(page, "Bo")).toHaveAttribute("aria-pressed", "false");
  await expect(page.getByRole("button", { name: /^Mark dead/ })).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Change character" })).toHaveCount(0);
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Setup", exact: true }).click();
  await expect(page.getByRole("group", { name: "Show" }).getByRole("button")).toHaveText([/Game/]);
  await expect(page.getByRole("heading", { name: "Rules pack and script" })).toBeVisible();

  await page.goto("/");
  await expect(page.getByText("Good won")).toBeVisible();
});

test("clearing the board goes back to before the game, with everyone in their seats", async ({ page, address }) => {
  await sessionFor(page, address);
  await startNight(page);
  await addReminder(page, "Cy", /Watched Lampkeeper$/);
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", /reminder tokens: Watched$/);
  await page.keyboard.press("Escape");
  await showTab(page, "Circle");
  await page.getByRole("button", { name: "Clear the board" }).click();
  await expect(page.getByText("Everyone keeps their seat and name")).toBeVisible();
  await page.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(page.locator(".standing")).toContainText("Night 1");

  await page.getByRole("button", { name: "Clear the board" }).click();
  await page.getByRole("button", { name: "Do it anyway" }).click();
  await expect(page.getByRole("heading", { name: "Between games" })).toBeVisible();
  expect(await circle(page)).toEqual(EIGHT);
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", "Cy, no character");
});
