import type { Page } from "@playwright/test";
import { addPlayers, addReminder, choose, circle, createSession, deal, EIGHT, member, nominate, sessionFor, seat, showTab } from "./board";
import { expect, expectAccessible, tabTo, test } from "./support";

const SIZES = [
  { width: 1280, height: 800 },
  { width: 820, height: 1180 },
  { width: 375, height: 740 },
];

test.describe("at every size", () => {
  // One project is enough, since the test chooses its own sizes.
  test.beforeEach(({}, info) => test.skip(info.project.name !== "desktop"));
  test.setTimeout(120_000);

  async function check(page: Page) {
    for (const size of SIZES) {
      await page.setViewportSize(size);
      await expectAccessible(page);
    }
  }

  test("preparing a game passes automated checks", async ({ page, address }) => {
    await member(page, address);
    await check(page);
    await createSession(page);
    await expect(page.getByRole("button", { name: "Use the example" })).toBeVisible();
    await check(page);
    await page.getByRole("button", { name: "Use the example" }).click();
    await expect(page.getByRole("button", { name: "Add a seat" })).toBeVisible();
    await addPlayers(page, EIGHT);
    await check(page);
    await showTab(page, "Characters");
    await page.getByRole("button", { name: "Recruiter" }).click();
    await check(page);
    await page.getByRole("button", { name: /^Recruiter/ }).click();
    await deal(page);
    await check(page);
    await seat(page, "Cy").click();
    await check(page);
    await page.keyboard.press("Escape");
    for (const tab of ["Mutators", "Game"] as const) {
      await showTab(page, tab);
      await check(page);
    }
    await page.goto("/");
    await expect(page.getByText("Night at Gull Rock")).toBeVisible();
    await check(page);
    await page.goto("/library");
    await expect(page.getByRole("button", { name: "Delete Lighthouse" })).toBeVisible();
    await check(page);
    for (const file of ["Lighthouse", "Night at Gull Rock"]) {
      await page.getByRole("link", { name: file }).click();
      await expect(page.getByRole("heading", { name: "Other nights", level: 2 })).toBeVisible();
      await check(page);
      await page.getByRole("link", { name: "Back to the library" }).click();
    }
  });

  test("playing and ending a game passes automated checks", async ({ page, address }) => {
    await sessionFor(page, address);
    await deal(page);
    await page.getByRole("button", { name: "Go to night" }).click();
    await expect(page.getByRole("button", { name: "Go to day" })).toBeVisible();
    await check(page);
    await addReminder(page, "Cy", /Watched Lampkeeper$/);
    await check(page);
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: "Mark dead: Cy" }).click();
    await expect(page.getByRole("region", { name: "Cause of death" })).toBeVisible();
    await check(page);
    await page.getByRole("button", { name: "Skip" }).click();
    await choose(page, "Dee");
    await page.getByRole("button", { name: "Add a reminder token to Dee" }).click();
    await check(page);
    await page.keyboard.press("Escape");
    await page.getByRole("button", { name: "Go to day" }).click();
    await page.getByRole("button", { name: "Announce death: Cy" }).click();
    await choose(page, "Ada");
    await check(page);
    await seat(page, "Bo").click();
    await page.getByLabel("Start a timer").selectOption({ label: "2 min" });
    await page.getByRole("button", { name: "Start", exact: true }).click();
    await check(page);
    await page.getByRole("button", { name: "Close", exact: true }).click();
    await nominate(page, "Ada", "Dee");
    await expect(page.getByRole("button", { name: "Do it anyway" })).toBeVisible();
    await check(page);
    await page.getByRole("button", { name: "Do it anyway" }).click();
    await page.getByRole("button", { name: "Close", exact: true }).click();
    await page.getByRole("button", { name: "Votes", exact: true }).click();
    await check(page);
    await page.keyboard.press("Escape");

    await page.getByRole("button", { name: "End game" }).click();
    await check(page);
    await page.getByRole("button", { name: "Evil won" }).click();
    await page.getByRole("button", { name: "Reveal Bo" }).click();
    await check(page);
    await page.getByRole("button", { name: "End game" }).click();
    await expect(page.getByRole("heading", { name: "The game has ended" })).toBeVisible();
    await check(page);
  });
});

test("a game is set up with only a keyboard", async ({ page, address, browserName }) => {
  test.skip(browserName === "webkit", "Safari's Tab key passes over buttons unless that is switched on");
  await member(page, address);
  const press = async (name: string | RegExp) => {
    await expect(page.getByRole("button", { name, exact: typeof name === "string" })).toBeEnabled();
    await tabTo(page, "button", name);
    await page.keyboard.press("Enter");
  };
  await press("Create session");
  await press("Use the example");
  const names = ["Ada", "Bo", "Cy", "Dee", "Eli"];
  await press("Add a seat");
  for (const _ of names.slice(1)) await page.keyboard.press("Enter");
  for (const [at, name] of names.entries()) {
    await press(new RegExp(`^Seat ${at + 1},`));
    await tabTo(page, "textbox", "Name");
    // It replaces the name that is there.
    await page.keyboard.type(name);
    await page.keyboard.press("Enter");
    await expect(seat(page, name)).toBeVisible();
    await press("Close");
  }

  // Moving someone without dragging.
  await press(/^Ada,/);
  await tabTo(page, "combobox", "Swap with");
  await page.keyboard.type("Cy");
  await page.keyboard.press("Enter");
  await expect.poll(() => circle(page)).toEqual(["Cy", "Bo", "Ada", "Dee", "Eli"]);
  await press("Close");

  // The one among the controls, and not the sheet.
  await page.keyboard.press("5");
  for (const character of ["Cook", "Diver", "Ferrier", "Saboteur", "Fogsinger"]) await press(character);
  await press("Assign characters");
  await press("Go to night");
  await expect(page.getByRole("button", { name: "Go to day" })).toBeVisible();
  await press("Mark dead: Bo");
  await press("Skip");
  await press("Go to day");
  await press("Announce death: Bo");
  await expect(page.locator(".standing")).toContainText("4/5 alive");
});
