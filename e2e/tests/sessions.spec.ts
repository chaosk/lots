import { createSession, EIGHT, member, PACK, sessionFor, SCRIPT, seat, addPlayers, startNight, showTab } from "./board";
import { expect, expectAccessible, test } from "./support";

const own = () => `friday-${Math.random().toString(36).slice(2, 10)}`;

test("a new member is in a session with the example after two clicks", async ({ page, address }) => {
  await member(page, address);
  await expect(page.getByLabel("Session code")).not.toHaveValue("");
  const offered = await page.getByLabel("Session code").inputValue();
  // All of it can be read, also on a phone.
  const cut = await page.getByLabel("Session code").evaluate((field) => field.scrollWidth - field.clientWidth);
  expect(cut).toBe(0);
  expect(await createSession(page)).toBe(offered);
  await expect(page.getByRole("heading", { name: "Choose what to play" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Go to night" })).toBeDisabled();
  await page.getByRole("button", { name: "Use the example" }).click();
  await expect(page.locator(".standing")).toContainText("Night at Gull Rock · Lighthouse");
});

test("the next session starts with the files chosen last, and nothing else", async ({ page, address }) => {
  const first = await sessionFor(page, address);
  await page.goto("/");
  await page.getByRole("button", { name: `Delete ${first}` }).click();
  await page.getByRole("button", { name: "Delete for good" }).click();
  await expect(page.getByText("You have no sessions at the moment.")).toBeVisible();

  await createSession(page);
  await expect(page.locator(".standing")).toContainText("Night at Gull Rock · Lighthouse");
  await expect(page.locator("[data-seat]")).toHaveCount(0);
  await showTab(page, "Game");
  await expect(page.getByRole("combobox", { name: "Script" })).toBeVisible();

  // A file that is gone isn't chosen again.
  await page.goto("/library#scripts");
  await page.getByRole("button", { name: "Delete Night at Gull Rock" }).click();
  await page.getByRole("button", { name: "Delete Night at Gull Rock for good" }).click();
  await expect(page.getByText("Nothing here yet.")).toBeVisible();
  await page.goto("/");
  await createSession(page);
  await expect(page.getByRole("heading", { name: "Choose what to play" })).toBeVisible();
});

test("people choose their own code, and hear when it is taken", async ({ page, address, browser, extraHTTPHeaders }) => {
  const code = own();
  await member(page, address);
  await expect(page.getByLabel("Session code")).not.toHaveValue("");
  await page.getByLabel("Session code").fill(`  ${code.replace("-", " ").toUpperCase()}`);
  await page.getByRole("button", { name: "Create session" }).click();
  await page.waitForURL(`/sessions/${code}`);
  await page.getByRole("button", { name: /^Session,/ }).click();
  await page.getByRole("button", { name: "Show the code" }).hover();
  await expect(page.getByText(code)).toBeVisible();

  const context = await browser.newContext({ extraHTTPHeaders });
  const other = await context.newPage();
  await member(other, `other-${address}`);
  // A code of its own comes first, and would take the place of this one.
  await expect(other.getByLabel("Session code")).not.toHaveValue("");
  await other.getByLabel("Session code").fill(code);
  await other.getByRole("button", { name: "Create session" }).click();
  await expect(other.getByText("Another session has that code.")).toBeVisible();
  await expect(other.getByLabel("Session code")).toHaveValue(code);
  await other.getByLabel("Session code").fill("no!");
  await other.getByRole("button", { name: "Create session" }).click();
  await expect(other.getByText("Use only letters a to z")).toBeVisible();

  // Nothing tells an unused code from one that can't be used.
  const seen = [];
  for (const address of ["/sessions/nobody-has-this", "/sessions/x"]) {
    await other.goto(address);
    await expect(other.getByRole("heading", { name: "There's no session here" })).toBeVisible();
    seen.push([await other.title(), await other.locator("body").innerText()]);
  }
  expect(seen[1]).toEqual(seen[0]);
  await context.close();
});

test("an untouched code that is taken is quietly replaced", async ({ page, address }) => {
  await member(page, address);
  await expect(page.getByLabel("Session code")).not.toHaveValue("");
  const offered = await page.getByLabel("Session code").inputValue();
  let tries = 0;
  await page.route("**/api/sessions", async (route) => {
    if (route.request().method() !== "POST" || tries++ > 0) return route.continue();
    await route.fulfill({ status: 409, json: { code: "code_taken", message: "Taken." } });
  });
  const code = await createSession(page);
  expect(code).not.toBe(offered);
  await expect(page.getByRole("heading", { name: "Choose what to play" })).toBeVisible();
});

test("sessions are reopened from the front page, three at most", async ({ page, address }) => {
  const first = await sessionFor(page, address, ["Ada", "Bo"]);
  for (let count = 0; count < 2; count++) {
    await page.goto("/");
    await createSession(page);
  }
  await page.goto("/");
  await expect(page.getByText("2 players")).toBeVisible();
  await page.getByRole("button", { name: "Create session" }).click();
  await expect(page.getByText("You already have 3 sessions.")).toBeVisible();
  await page.getByRole("link", { name: `Reopen ${first}` }).click();
  await expect(seat(page, "Bo")).toBeVisible();
});

test("files are imported and changed inside the session", async ({ page, address }) => {
  await member(page, address);
  const code = await createSession(page);
  // People can sit down first.
  await showTab(page, "Circle");
  await addPlayers(page, EIGHT);
  await showTab(page, "Game");
  await page.getByLabel("Import a rules pack from this device").setInputFiles(PACK);
  await expect(page.getByText("Imported “Lighthouse”")).toBeVisible();

  const broken = ["cook", "cook", "nobody", { id: "odd", name: "Odd", team: "ghosts", ability: "" }];
  await page.getByLabel("Import a script from this device").setInputFiles({
    name: "broken.json",
    mimeType: "application/json",
    buffer: Buffer.from(JSON.stringify([{ id: "_meta", name: "Broken" }, ...broken])),
  });
  await expect(page.getByText("This file can't be used. Nothing was saved.")).toBeVisible();
  await expect(page.locator(".problems li")).toHaveCount(3);

  await page.getByLabel("Import a script from this device").setInputFiles(SCRIPT);
  await expect(page.getByText("Imported “Night at Gull Rock”")).toBeVisible();
  // The circle stays as it is drawn when the files come, and so does the tab.
  await seat(page, "Ada").evaluate((element) => Object.assign(element, { kept: true }));
  await page.getByRole("button", { name: "Use these files" }).click();
  await expect(page.getByRole("heading", { name: "Rules pack and script" })).toBeVisible();
  expect(await seat(page, "Ada").evaluate((element) => "kept" in element)).toBe(true);
  // Opening the tab opens the new script's characters to choose from.
  await showTab(page, "Characters");
  await expect(page.getByText("0 of 8 characters chosen.")).toBeVisible();
  await expect(page.getByRole("heading", { name: /^Wreckers/ })).toBeVisible();

  // During a game it goes back to setting up, and keeps only the people.
  await startNight(page);
  await showTab(page, "Game");
  await expect(page.getByText("They keep their seats and names")).toBeVisible();
  await expect(page.getByRole("heading", { name: "Night 1" })).toBeVisible();
  // The new files come over the same connection, and nobody is told the line broke.
  let connected = 0;
  page.on("websocket", () => connected++);
  await page.evaluate(() => {
    const seen = window as unknown as { lost: boolean };
    seen.lost = false;
    new MutationObserver(() => {
      seen.lost ||= document.body.textContent?.includes("Connection lost") ?? false;
    }).observe(document.body, { subtree: true, childList: true, characterData: true });
  });
  // The circle stays as it is drawn, and so does the tab.
  await seat(page, "Cy").evaluate((element) => Object.assign(element, { kept: true }));
  await page.getByRole("button", { name: "End this game and use these" }).click();
  await expect(page.getByRole("heading", { name: "Between games" })).toBeVisible();
  expect(await seat(page, "Cy").evaluate((element) => "kept" in element)).toBe(true);
  const tabs = page.getByRole("group", { name: "Show" });
  await expect(tabs.getByRole("button", { name: "Game" })).toHaveAttribute("aria-pressed", "true");
  expect(await page.evaluate(() => (window as unknown as { lost: boolean }).lost)).toBe(false);
  expect(connected).toBe(0);
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", "Cy, no character");
  expect(page.url()).toContain(`/sessions/${code}`);
});

test("the code is only shown on request, with its link to copy", async ({ page, address }) => {
  // The real clipboard can't be read in every browser.
  await page.addInitScript(() => {
    const writeText = async (text: string) => void ((window as any).copied = text);
    Object.defineProperty(navigator, "clipboard", { value: { writeText } });
  });
  const code = await sessionFor(page, address);
  const shown = page.getByText(code);
  await expect(shown).toHaveCount(0);
  await page.getByRole("button", { name: /^Session,/ }).click();
  const session = page.getByRole("dialog", { name: "This session" });
  await expect(session).toBeVisible();
  await expect(shown).toHaveCount(0);
  await expectAccessible(page);
  await session.getByRole("button", { name: "Show the code" }).hover();
  await expect(shown).toBeVisible();
  await expectAccessible(page);
  await session.getByRole("heading", { name: "This session" }).hover();
  await expect(shown).toHaveCount(0);
  await page.getByRole("button", { name: "Copy link" }).click();
  await expect(page.getByText("Link copied")).toBeVisible();
  expect(await page.evaluate(() => (window as any).copied)).toBe(page.url());
  await page.mouse.click(3, 3);
  await expect(session).toBeHidden();
});
