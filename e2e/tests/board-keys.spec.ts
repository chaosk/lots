import { readFileSync } from "node:fs";
import type { Page } from "@playwright/test";
import { choose, circle, createSession, deal, member, PACK, sessionFor, SCRIPT, seat, showTab } from "./board";
import { expect, expectAccessible, test } from "./support";

const heading = (page: Page, name: string) => page.getByRole("heading", { name, exact: true });

test("keys open each part of the board, but never while typing", async ({ page, address }) => {
  await sessionFor(page, address);
  await seat(page, "Cy").click();
  const field = page.getByRole("textbox", { name: "Name" });
  await field.fill("");
  await field.press("2");
  await expect(field).toHaveValue("2");
  await field.blur();

  await page.keyboard.press("5");
  await expect(heading(page, "Characters in play")).toBeVisible();
  await page.keyboard.press("4");
  await expect(heading(page, "Weather")).toBeVisible();
  await expect(heading(page, "Tides")).toBeVisible();
  await page.keyboard.press("2");
  await expect(heading(page, "Rules pack and script")).toBeVisible();
  // With a seat open, 1 still leads to the circle.
  await seat(page, "Cy").click();
  await page.keyboard.press("1");
  await expect(heading(page, "The circle")).toBeVisible();
  await expect(page.locator(".ring.editing")).toBeVisible();
  await page.keyboard.press("1");
  await expect(page.locator(".ring.editing")).toHaveCount(0);
  await page.keyboard.press("1");
  await expect(page.locator(".ring.editing")).toBeVisible();

  // The browser's own shortcuts stay its own.
  await page.keyboard.press("2");
  await page.keyboard.press("Control+5");
  await expect(heading(page, "Rules pack and script")).toBeVisible();

  await page.keyboard.press("l");
  await expect(page.getByRole("dialog", { name: "This session" })).toBeVisible();
  await page.keyboard.press("5");
  await page.keyboard.press("Escape");
  await expect(heading(page, "Rules pack and script")).toBeVisible();
  // L opens it with Leave ready, so that Enter leaves.
  await page.keyboard.press("l");
  await expect(page.getByRole("button", { name: "Leave session" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(heading(page, "Create a session")).toBeVisible();
});

test("the controls make way once the game starts, and whenever they are hidden", async ({ page, address }) => {
  await sessionFor(page, address);
  const controls = page.locator(".side");
  const button = page.getByRole("button", { name: "Setup", exact: true });
  const tabs = page.getByRole("group", { name: "Show" }).getByRole("button");
  await expect(button).toHaveAttribute("aria-expanded", "true");
  await button.click();
  await expect(controls).toHaveCount(0);
  await button.click();
  await expect(controls).toBeVisible();
  // So does the open tab, or its key, pressed again.
  await page.keyboard.press("2");
  await tabs.filter({ hasText: "Game" }).click();
  await expect(controls).toHaveCount(0);
  await expect(button).toBeFocused();
  await page.keyboard.press("4");
  await expect(heading(page, "Weather")).toBeVisible();
  await page.keyboard.press("4");
  await expect(controls).toHaveCount(0);

  // A night between games starts nothing, so they stay.
  await button.click();
  await page.getByRole("button", { name: "Go to night" }).click();
  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(page.getByRole("button", { name: "Go to night" })).toBeVisible();
  await expect(controls).toBeVisible();
  await deal(page);
  await page.getByRole("button", { name: "Go to night" }).click();
  await expect(controls).toHaveCount(0);

  // A seat's details are beside it while it is selected, and not among the controls.
  await choose(page, "Cy");
  await expect(page.getByRole("region", { name: "Cy", exact: true })).toBeVisible();
  await expect(controls).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(page.getByRole("region", { name: "Cy", exact: true })).toHaveCount(0);
  await page.reload();
  await expect(seat(page, "Cy")).toBeVisible();
  await expect(controls).toHaveCount(0);
  await button.click();
  await expect(tabs).toHaveText([/Circle/, /Game/, /Mutators/, /Characters/]);
  await showTab(page, "Circle");
  await page.getByRole("button", { name: "Back to setting up" }).click();
  await expect(tabs).toHaveCount(4);
});

test("N goes to the night and to the day", async ({ page, address }) => {
  await sessionFor(page, address);
  await deal(page);
  await page.keyboard.press("n");
  await expect(page.locator(".standing")).toContainText("Night 1");
  await page.keyboard.press("n");
  await expect(page.locator(".standing")).toContainText("Day 1");
});

test("the final reveal has a key once the game is under way", async ({ page, address }) => {
  await sessionFor(page, address);
  await page.keyboard.press("Tab");
  await page.keyboard.press("g");
  await expect(heading(page, "The circle")).toBeVisible();
  await deal(page);
  await page.getByRole("button", { name: "Go to night" }).click();
  await expect(page.locator(".side")).toHaveCount(0);
  await expect(page.locator(".standing")).toContainText("Night 1");
  // 5 is the Characters tab of the controls, at any time.
  await page.keyboard.press("5");
  await expect(heading(page, "Characters in play")).toBeVisible();
  await page.keyboard.press("g");
  const ending = page.getByRole("dialog", { name: "End the game" });
  await expect(ending.getByRole("button", { name: "Good won" })).toBeVisible();
  await ending.getByRole("button", { name: "Keep playing" }).click();
  await expect(ending).toBeHidden();
  await expect(seat(page, "Cy")).toBeVisible();
});

test("shortcuts are listed, and can be switched off for good", async ({ page, address }) => {
  await sessionFor(page, address);
  await showTab(page, "Characters");
  await page.keyboard.press("/");
  const list = page.getByRole("dialog", { name: "Settings" });
  await expect(list.getByRole("tab", { name: "Hotkeys" })).toHaveAttribute("aria-selected", "true");
  await expect(list).toBeVisible();
  await expectAccessible(page);
  // The key that opens the settings closes them again.
  await page.keyboard.press("q");
  await expect(list).toBeHidden();
  await page.keyboard.press("q");
  await expect(list.getByRole("tab", { name: "Hotkeys" })).toHaveAttribute("aria-selected", "true");
  await list.getByLabel("Use hotkeys").uncheck();
  // Key hints need hotkeys, and still show what was chosen.
  await expect(list.getByLabel("Show keys on buttons")).toBeDisabled();
  await expect(list.getByLabel("Show keys on buttons")).toBeChecked();
  await page.keyboard.press("Escape");
  await expect(list).toBeHidden();
  await page.keyboard.press("2");
  await expect(heading(page, "Characters in play")).toBeVisible();
  await page.reload();
  await expect(heading(page, "Characters in play")).toBeVisible();
  await page.keyboard.press("2");
  await expect(heading(page, "Characters in play")).toBeVisible();
  // The way back is still there.
  await page.getByRole("button", { name: "Settings" }).click();
  await list.getByRole("tab", { name: "Hotkeys" }).click();
  await list.getByLabel("Use hotkeys").check();
  await expect(list.getByLabel("Show keys on buttons")).toBeChecked();
  await page.keyboard.press("Escape");
  await expect(list).toBeHidden();
  await page.keyboard.press("5");
  await expect(heading(page, "Characters in play")).toBeVisible();
});

test("each key can be changed or taken away in this browser", async ({ page, address }) => {
  await sessionFor(page, address);
  await page.keyboard.press("/");
  const list = page.getByRole("dialog", { name: "Settings" });
  await list.getByRole("button", { name: /^5: change the key for: Choose characters/ }).click();
  await page.keyboard.press("k");
  await expect(list.getByRole("button", { name: /^K: change the key for: Choose characters/ })).toBeVisible();
  await page.keyboard.press("Escape");
  await page.keyboard.press("k");
  await expect(heading(page, "Characters in play")).toBeVisible();

  // A key that something else had moves over, and None takes one away.
  await page.keyboard.press("/");
  await list.getByRole("button", { name: /^1: change the key for: Arrange the circle/ }).click();
  await page.keyboard.press("k");
  await expect(list.getByRole("button", { name: /^No key: choose one for: Choose characters/ })).toBeVisible();
  await list.getByRole("button", { name: /^None: no key for: Arrange the circle/ }).click();
  await expect(list.getByRole("button", { name: /^No key: choose one for: Arrange the circle/ })).toBeVisible();

  // This browser remembers, until every key is put back.
  await page.reload();
  await expect(page.getByRole("button", { name: "Settings" })).toBeVisible();
  await page.keyboard.press("/");
  await expect(list.getByRole("button", { name: /^No key: choose one for: Arrange the circle/ })).toBeVisible();
  await list.getByRole("button", { name: "Every key back to default" }).click();
  await expect(list.getByRole("button", { name: /^1: change the key for: Arrange the circle/ })).toBeVisible();
  await expect(list.getByRole("button", { name: /^5: change the key for: Choose characters/ })).toBeVisible();
});

/** What Ctrl+V does, without needing the real clipboard. */
async function paste(page: Page, text: string) {
  await page.evaluate((text) => {
    const clipboardData = new DataTransfer();
    clipboardData.setData("text/plain", text);
    const init = { clipboardData, bubbles: true, cancelable: true };
    (document.activeElement ?? document.body).dispatchEvent(new ClipboardEvent("paste", init));
  }, text);
}

test("files are pasted straight into the session", async ({ page, address }) => {
  await member(page, address);
  await createSession(page);
  await expect(page.getByRole("button", { name: "Use the example" })).toBeVisible();
  const script = readFileSync(SCRIPT, "utf8");
  await paste(page, script);
  await expect(page.getByText("Import a rules pack first.")).toBeVisible();
  await paste(page, readFileSync(PACK, "utf8"));
  await expect(page.getByText("Now choose or paste a script for it.")).toBeVisible();
  await paste(page, "just some words");
  await paste(page, '["nobody"]');
  await expect(page.locator(".problems li")).toContainText("nobody");
  // A good script is played at once.
  await paste(page, script);
  await expect(page.locator(".standing")).toContainText("Night at Gull Rock · Lighthouse");

  // Nothing is lost without asking.
  await showTab(page, "Circle");
  await page.getByRole("button", { name: "Add a seat" }).click();
  await page.getByRole("button", { name: "Add a seat" }).click();
  await expect.poll(() => circle(page)).toEqual(["Seat 1", "Seat 2"]);
  await page.keyboard.press("5");
  await page.getByRole("button", { name: "Cook", exact: true }).click();
  await expect(page.getByText("1 of 2 characters chosen.")).toBeVisible();
  await page.keyboard.press("2");
  await paste(page, script.replace("Night at Gull Rock", "Second night"));
  await page.getByRole("button", { name: "Clear the game" }).click();
  await expect(page.locator(".standing")).toContainText("Second night · Lighthouse");
  await expect.poll(() => circle(page)).toEqual(["Seat 1", "Seat 2"]);
});

test("characters show how they change the setup", async ({ page, address }) => {
  await sessionFor(page, address);
  await page.keyboard.press("5");
  const chosen = page.getByText(/characters chosen\./);
  await expect(chosen).toHaveText(new RegExp("\\b0 of \\d+ characters chosen"));
  await page.getByRole("button", { name: /^Recruiter/ }).click();
  await expect(chosen).toHaveText(new RegExp("\\b1 of \\d+ characters chosen"));
  await expect(page.getByText("Recruiter changes the setup. Adjust the numbers yourself.")).toBeVisible();
  await expect(page.getByRole("button", { name: /^Understudy/ })).toBeDisabled();
  await expectAccessible(page);
});

test("a character is counted only where several players can have it", async ({ page, address }) => {
  await sessionFor(page, address);
  await page.keyboard.press("5");
  const chosen = page.getByText(/characters chosen\./);
  const picker = page.getByRole("region", { name: "Choose characters" });
  const button = (name: string) => picker.getByRole("button", { name, exact: true });
  await button("Deckhand").click();
  await button("One more Deckhand").click();
  await button("One more Deckhand").click();
  await expect(chosen).toHaveText(new RegExp("\\b3 of \\d+ characters chosen"));
  await button("One fewer Deckhand").click();
  await expect(chosen).toHaveText(new RegExp("\\b2 of \\d+ characters chosen"));

  await button("Cook").click();
  await expect(button("Cook")).toHaveAttribute("aria-pressed", "true");
  await expect(button("One more Cook")).toHaveCount(0);

  // This mutator allows it for the whole crew, but for nobody else.
  await showTab(page, "Mutators");
  await page.getByRole("button", { name: /^Crowded Berths/ }).click();
  await showTab(page, "Characters");
  await button("Saboteur").click();
  await expect(button("One more Saboteur")).toHaveCount(0);
  await button("One more Cook").click();
  // Two of each crew character, and the saboteur.
  await expect(chosen).toHaveText(new RegExp("\\b5 of \\d+ characters chosen"));
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expectAccessible(page);

  // Without it, two cooks stay until someone decides.
  await showTab(page, "Mutators");
  await page.getByRole("button", { name: /^Crowded Berths/ }).click();
  await showTab(page, "Characters");
  await expect(page.getByText("Chosen more than once, which nothing allows now: Cook.")).toBeVisible();
  await expect(button("One more Cook")).toBeDisabled();
  await button("One fewer Cook").click();
  await expect(page.getByText("Chosen more than once")).toHaveCount(0);
  await expect(button("Cook")).toHaveAttribute("aria-pressed", "true");
  await expect(button("One fewer Cook")).toHaveCount(0);

  await button("One fewer Deckhand").click();
  await button("One fewer Deckhand").click();
  await expect(button("Deckhand")).toHaveAttribute("aria-pressed", "false");
  await expect(button("Deckhand")).toBeFocused();
});

test("characters are chosen at a glance, over the circle", async ({ page, address }) => {
  await sessionFor(page, address);
  const picker = page.getByRole("region", { name: "Choose characters" });
  await page.keyboard.press("5");
  await expect(picker.getByRole("heading", { name: "Crew 0 of 6" })).toBeVisible();
  const places = () => page.locator("[data-seat], .tellers li").evaluateAll((all) =>
    all.map((one) => JSON.stringify(one.getBoundingClientRect())));
  const open = await places();
  expect(open.length).toBe(9);
  // Names only. The text is there when pointing at one.
  const cook = picker.getByRole("button", { name: "Cook", exact: true });
  await expect(cook).toHaveText("Cook");
  await expect(cook).toHaveAttribute("title", /\w+ \w+/);
  // Pressing beside it closes it, and nothing has moved. Its controls don't.
  await page.getByText(/characters chosen\./).click();
  await expect(picker).toBeVisible();
  await page.locator(".standing").click();
  await expect(picker).toHaveCount(0);
  expect(await places()).toEqual(open);
  for (const close of ["Escape", "5"]) {
    await page.getByRole("button", { name: "Choose characters" }).click();
    await expect(picker).toBeVisible();
    await page.keyboard.press(close);
    await expect(picker).toHaveCount(0);
  }
  await expect(seat(page, "Ada")).toBeVisible();
  // Assigning closes it too.
  await deal(page);
  await expect(picker).toHaveCount(0);
  await expect(seat(page, "Ada")).toBeVisible();
  await page.keyboard.press("5");
  await expect(picker.getByRole("button", { name: "Cook", exact: true })).toHaveAttribute("aria-pressed", "true");
});
