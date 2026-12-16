import { createRoom, EIGHT, member, PACK, roomFor, SCRIPT, seat, addPlayers, startNight, showTab } from "./board";
import { expect, expectAccessible, test } from "./support";

const own = () => `friday-${Math.random().toString(36).slice(2, 10)}`;

test("a new member is in a room with the example after two clicks", async ({ page, address }) => {
  await member(page, address);
  await expect(page.getByLabel("Room code")).not.toHaveValue("");
  const offered = await page.getByLabel("Room code").inputValue();
  // All of it can be read, also on a phone.
  const cut = await page.getByLabel("Room code").evaluate((field) => field.scrollWidth - field.clientWidth);
  expect(cut).toBe(0);
  expect(await createRoom(page)).toBe(offered);
  await expect(page.getByRole("heading", { name: "Choose what to play" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Start the first night" })).toBeDisabled();
  await page.getByRole("button", { name: "Use the example" }).click();
  await expect(page.locator(".standing")).toContainText("Night at Gull Rock · Lighthouse");
});

test("the next room starts with the files chosen last, and nothing else", async ({ page, address }) => {
  const first = await roomFor(page, address);
  await page.goto("/");
  await page.getByRole("button", { name: `Delete ${first}` }).click();
  await page.getByRole("button", { name: "Delete for good" }).click();
  await expect(page.getByText("You have no rooms at the moment.")).toBeVisible();

  await createRoom(page);
  await expect(page.locator(".standing")).toContainText("Night at Gull Rock · Lighthouse");
  await expect(page.locator("[data-seat]")).toHaveCount(0);
  await showTab(page, "Game");
  await expect(page.getByRole("combobox", { name: "Script" })).toBeVisible();

  // A file that is gone isn't chosen again.
  await page.goto("/library");
  await page.getByRole("button", { name: "Delete Night at Gull Rock" }).click();
  await expect(page.getByText("Nothing here yet.")).toBeVisible();
  await page.goto("/");
  await createRoom(page);
  await expect(page.getByRole("heading", { name: "Choose what to play" })).toBeVisible();
});

test("people choose their own code, and hear when it is taken", async ({ page, address, browser, extraHTTPHeaders }) => {
  const code = own();
  await member(page, address);
  await expect(page.getByLabel("Room code")).not.toHaveValue("");
  await page.getByLabel("Room code").fill(`  ${code.replace("-", " ").toUpperCase()}`);
  await page.getByRole("button", { name: "Create room" }).click();
  await page.waitForURL(`/rooms/${code}`);
  await page.getByRole("button", { name: "Room", exact: true }).click();
  await expect(page.getByText(code)).toBeVisible();

  const context = await browser.newContext({ extraHTTPHeaders });
  const other = await context.newPage();
  await member(other, `other-${address}`);
  await other.getByLabel("Room code").fill(code);
  await other.getByRole("button", { name: "Create room" }).click();
  await expect(other.getByText("Another room has that code.")).toBeVisible();
  await expect(other.getByLabel("Room code")).toHaveValue(code);
  await other.getByLabel("Room code").fill("no!");
  await other.getByRole("button", { name: "Create room" }).click();
  await expect(other.getByText("Use only letters a to z")).toBeVisible();

  // Someone else's room looks like one that isn't there.
  const seen = [];
  for (const address of [`/rooms/${code}`, "/rooms/nobody-has-this", "/rooms/x"]) {
    await other.goto(address);
    await expect(other.getByRole("heading", { name: "There's no room here" })).toBeVisible();
    seen.push([await other.title(), await other.locator("body").innerText()]);
  }
  expect(seen[1]).toEqual(seen[0]);
  expect(seen[2]).toEqual(seen[0]);
  await context.close();
});

test("an untouched code that is taken is quietly replaced", async ({ page, address }) => {
  await member(page, address);
  await expect(page.getByLabel("Room code")).not.toHaveValue("");
  const offered = await page.getByLabel("Room code").inputValue();
  let tries = 0;
  await page.route("**/api/rooms", async (route) => {
    if (route.request().method() !== "POST" || tries++ > 0) return route.continue();
    await route.fulfill({ status: 409, json: { code: "code_taken", message: "Taken." } });
  });
  const code = await createRoom(page);
  expect(code).not.toBe(offered);
  await expect(page.getByRole("heading", { name: "Choose what to play" })).toBeVisible();
});

test("rooms are reopened from the front page, three at most", async ({ page, address }) => {
  const first = await roomFor(page, address, ["Ada", "Bo"]);
  for (let count = 0; count < 2; count++) {
    await page.goto("/");
    await createRoom(page);
  }
  await page.goto("/");
  await expect(page.getByText("2 players")).toBeVisible();
  await page.getByRole("button", { name: "Create room" }).click();
  await expect(page.getByText("You already have 3 rooms.")).toBeVisible();
  await page.getByRole("link", { name: `Reopen ${first}` }).click();
  await expect(seat(page, "Bo")).toBeVisible();
});

test("files are imported and changed inside the room", async ({ page, address }) => {
  await member(page, address);
  const code = await createRoom(page);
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
  await page.getByRole("button", { name: "Use these files" }).click();
  await expect(page.getByText("0 of 8 characters chosen.")).toBeVisible();
  await page.getByRole("button", { name: "Choose characters" }).click();
  await expect(page.getByRole("heading", { name: /^Wreckers/ })).toBeVisible();

  // During a game it asks first, and keeps only the people.
  await startNight(page);
  await showTab(page, "Game");
  await page.getByText("Start over, or change the files").click();
  await page.getByRole("button", { name: "Start a new game with these" }).click();
  await expect(page.getByText("Everyone keeps their seat and name")).toBeVisible();
  await page.getByRole("button", { name: "Keep it" }).click();
  await expect(page.getByRole("heading", { name: "Night 1" })).toBeVisible();
  await page.getByRole("button", { name: "Start a new game with these" }).click();
  await page.getByRole("button", { name: "Clear the game" }).click();
  await expect(page.getByRole("heading", { name: "Setting up" })).toBeVisible();
  await expect(seat(page, "Cy")).toHaveAttribute("aria-label", "Cy, no character");
  expect(page.url()).toContain(`/rooms/${code}`);
});

test("the code is only shown on request, with its link to copy", async ({ page, address }) => {
  // The real clipboard can't be read in every browser.
  await page.addInitScript(() => {
    const writeText = async (text: string) => void ((window as any).copied = text);
    Object.defineProperty(navigator, "clipboard", { value: { writeText } });
  });
  const code = await roomFor(page, address);
  const shown = page.getByText(code);
  await expect(shown).toHaveCount(0);
  await page.getByRole("button", { name: "Room", exact: true }).click();
  await expect(shown).toBeVisible();
  await expectAccessible(page);
  await page.getByRole("button", { name: "Copy link" }).click();
  await expect(page.getByText("Link copied")).toBeVisible();
  expect(await page.evaluate(() => (window as any).copied)).toBe(page.url());
  await page.keyboard.press("Escape");
  await expect(shown).toHaveCount(0);
});
