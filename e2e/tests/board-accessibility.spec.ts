import type { Page } from "@playwright/test";
import { addPlayers, addReminder, choose, circle, createSession, deal, EIGHT, member, nominate, sessionFor, seat, showTab, sitDown, startTimer } from "./board";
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
    await expect(page.getByRole("heading", { name: "Rules pack and script" })).toBeVisible();
    await showTab(page, "Circle");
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
    await page.getByRole("button", { name: "Update Lighthouse" }).click();
    await page.getByRole("button", { name: "Add a rules pack" }).click();
    await check(page);
    await page.getByRole("tab", { name: /^Scripts/ }).click();
    await page.getByRole("button", { name: "Update Night at Gull Rock" }).click();
    await page.getByRole("button", { name: "Delete Night at Gull Rock" }).click();
    await check(page);
    for (const [part, file] of [["packs", "Lighthouse"], ["scripts", "Night at Gull Rock"]]) {
      await page.goto(`/library#${part}`);
      await page.getByRole("link", { name: file, exact: true }).click();
      await expect(page.getByRole("heading", { name: "Other nights", level: 2 })).toBeVisible();
      await check(page);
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
    await startTimer(page, "2 min");
    await page.getByRole("button", { name: "Start", exact: true }).click();
    await check(page);
    await page.getByRole("button", { name: "Close", exact: true }).click();
    await nominate(page, "Ada", "Dee");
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
    await expect(page.getByRole("heading", { name: "In between games" })).toBeVisible();
    await check(page);
  });

  test("traits pass automated checks, and each takes two presses", async ({ page, address, guest }) => {
    const code = await sessionFor(page, address);
    const [ada] = await sitDown(page, code, guest, ["Ada"], EIGHT);
    await showTab(page, "Mutators");
    for (const name of ["Calm Seas", "Squall", "Ghost Lights"]) await page.getByRole("button", { name: new RegExp(`^${name} `) }).click();
    await deal(page, { sends: true });
    // Waiting to be sent out.
    await check(page);
    await page.getByRole("button", { name: "Send out characters" }).click();
    await page.getByRole("button", { name: "Go to night" }).click();
    await page.getByRole("button", { name: "Go to day" }).click();
    await expect(page.getByRole("button", { name: "Go to night" })).toBeVisible();

    // From the open tray: the token, and then what it does.
    const left = page.getByRole("group", { name: "This game" });
    const tray = page.getByRole("region", { name: "Mutators" });
    if (!(await tray.isVisible())) await left.getByRole("button", { name: "Mutators", exact: true }).click();
    await tray.getByRole("button", { name: "Squall, what it does" }).click();
    await check(page);
    await tray.getByRole("button", { name: "Start pointing" }).click();
    await expect(page.locator(".pointing-vote")).toBeVisible();
    // A player points with the keyboard, and hears where arrows are.
    await seat(ada, "Bo").focus();
    await ada.keyboard.press("Enter");
    await expect(seat(ada, "Bo")).toHaveAttribute("aria-label", /1 arrow, your arrow/);
    await expect(seat(page, "Bo")).toHaveAttribute("aria-label", /1 arrow/);
    await check(ada);
    await check(page);
    await page.getByRole("button", { name: "End", exact: true }).click();

    if (!(await tray.isVisible())) await left.getByRole("button", { name: "Mutators", exact: true }).click();
    await tray.getByRole("button", { name: "Ghost Lights, what it does" }).click();
    await expect(tray.getByRole("button", { name: "Give the dead their final votes back" })).toBeVisible();
    await check(page);
    await page.keyboard.press("Escape");

    // The sign beside raising a hand.
    await ada.getByRole("button", { name: /^Sign to show/ }).click();
    await expect(ada.getByRole("list", { name: "Signs" })).toBeVisible();
    await check(ada);
  });
});

test("a game is set up with only a keyboard", async ({ page, address, browserName }) => {
  test.skip(browserName === "webkit", "Safari's Tab key passes over buttons unless that is switched on");
  // Tabbing through everything there is takes a while.
  test.slow();
  await member(page, address);
  const press = async (name: string | RegExp) => {
    await expect(page.getByRole("button", { name, exact: typeof name === "string" })).toBeEnabled();
    await tabTo(page, "button", name);
    await page.keyboard.press("Enter");
  };
  await press("Create session");
  await press("Use the example");
  // The files stay open, and the circle is the next tab.
  await expect(page.getByRole("heading", { name: "Rules pack and script" })).toBeVisible();
  await press("Circle");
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
