import { fileURLToPath } from "node:url";
import { expect, type Locator, type Page } from "@playwright/test";
import { chooseName, signIn } from "./support";

const example = (file: string) =>
  fileURLToPath(new URL(`../../content/example/${file}`, import.meta.url));
export const PACK = example("lighthouse.pack.json");
export const SCRIPT = example("gull-rock.script.json");

export const EIGHT = ["Ada", "Bo", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];
export const CHARACTERS = ["Lampkeeper", "Cook", "Mapmaker", "Ferrier", "Diver", "Gull Feeder", "Saboteur", "Fogsinger"];

export async function member(page: Page, address: string, name = "Robin") {
  await signIn(page, address);
  await chooseName(page, name);
}

/** Presses the one button, and gives the new session's code. */
export async function createSession(page: Page): Promise<string> {
  const code = page.getByLabel("Session code");
  await expect(code).toHaveValue(/^[b-hj-km-np-tv-z2-9]{4}-[b-hj-km-np-tv-z2-9]{4}$/);
  await page.getByRole("button", { name: "Create session" }).click();
  await page.waitForURL(/\/sessions\//);
  return new URL(page.url()).pathname.split("/")[2];
}

/** A new member's session, with the example files and these people. */
export async function sessionFor(page: Page, address: string, names: string[] = EIGHT) {
  await member(page, address);
  // Votes go round quickly, after a countdown that gives players time to raise their hands.
  const pace = await page.evaluate(async () => {
    const body = JSON.stringify({ perSeatMs: 500, countdown: true });
    const headers = { "Content-Type": "application/json" };
    return (await fetch("/api/me/vote-settings", { method: "PATCH", headers, body })).status;
  });
  expect(pace).toBe(200);
  const code = await createSession(page);
  await page.getByRole("button", { name: "Use the example" }).click();
  // The tab stays where they chose them.
  await expect(page.getByRole("heading", { name: "Rules pack and script" })).toBeVisible();
  await showTab(page, "Circle");
  await expect(page.getByRole("heading", { name: "The circle" })).toBeVisible();
  if (names.length) await addPlayers(page, names);
  return code;
}

/** Seats them all at once, as another window of this person would. */
export async function addPlayers(page: Page, names: string[]) {
  await page.evaluate(async (names) => {
    const code = location.pathname.split("/")[2];
    const { id } = await (await fetch(`/api/sessions/${code}/enter`, { method: "POST" })).json();
    const socket = new WebSocket(`ws://${location.host}/api/sessions/${id}/live`);
    let left = names.length;
    await new Promise<void>((done, failed) => {
      socket.onopen = () => {
        for (const name of names) {
          const command = { type: "addSeat", name };
          socket.send(JSON.stringify({ commandId: crypto.randomUUID(), command, acknowledged: [] }));
        }
      };
      socket.onmessage = ({ data }) => {
        if (JSON.parse(data).type === "accepted" && --left === 0) done();
      };
      socket.onclose = () => failed(new Error("the session closed the connection"));
    });
    socket.onclose = null;
    socket.close();
  }, names);
  await expect(seat(page, names[names.length - 1])).toBeVisible();
}

/** Its name may be followed by more, such as its character. */
/** A seat in the circle, not in a copy of the board. */
export const seat = (page: Page, name: string) =>
  page.locator(`[data-seat]:is([aria-label="${name}"], [aria-label^="${name},"]):not(.copied [data-seat])`);

/** People who come in by link and sit down in the seats with these names, which then have theirs. */
export async function sitDown(page: Page, code: string, guest: (name: string) => Promise<Page>, names: string[], seats: string[]) {
  const people = await Promise.all(names.map(guest));
  for (const [at, them] of people.entries()) {
    await them.goto(`/sessions/${code}`);
    await seat(them, seats[at]).click();
    await expect(seat(page, names[at])).toBeVisible();
    // Their own screen has changed to a player's.
    await expect(seat(them, names[at])).toHaveAttribute("aria-label", /your seat/);
  }
  return people;
}

/** Everyone's names, clockwise. */
export const circle = (page: Page) =>
  page
    .locator("[data-seat]")
    .evaluateAll((seats) => seats.map((seat) => seat.getAttribute("aria-label")!.split(",")[0]));

export async function showTab(page: Page, name: "Circle" | "Game" | "Mutators" | "Characters") {
  const tabs = page.getByRole("group", { name: "Show" });
  const controls = page.getByRole("button", { name: "Setup", exact: true });
  if ((await controls.getAttribute("aria-expanded")) === "false") await controls.click();
  const tab = tabs.getByRole("button", { name });
  await expect(tab).toBeVisible();
  // Pressing the open one would put them all away.
  if ((await tab.getAttribute("aria-pressed")) !== "true") await tab.click();
}

/** Chooses two wreckers and six others, and assigns them. */
/** Assigns the example's characters. With chosen assignments, the controls stay
 * for sending them out. */
export async function deal(page: Page, { sends = false } = {}) {
  await showTab(page, "Characters");
  // Opening the tab usually opens them too, but a moment later.
  const picker = page.getByRole("region", { name: "Choose characters" });
  await expect(async () => {
    if (!(await picker.isVisible())) {
      await page.getByRole("button", { name: "Choose characters" }).click({ timeout: 500 });
    }
    await expect(picker).toBeVisible({ timeout: 500 });
  }).toPass();
  for (const character of CHARACTERS) await page.getByRole("button", { name: character, exact: true }).click();
  await page.getByRole("button", { name: "Assign characters" }).click();
  // Then the controls make way for the circle, or the picker does.
  const controls = page.getByRole("button", { name: "Setup", exact: true });
  if (sends) {
    await expect(picker).toHaveCount(0);
    await expect(controls).toHaveAttribute("aria-expanded", "true");
  } else await expect(controls).toHaveAttribute("aria-expanded", "false");
}

export async function startNight(page: Page) {
  await deal(page);
  await page.getByRole("button", { name: "Go to night" }).click();
  await expect(page.getByRole("button", { name: "Go to day" })).toBeVisible();
}

export async function startDay(page: Page) {
  await startNight(page);
  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(page.getByRole("button", { name: "Go to night" })).toBeVisible();
}

/** Goes on, however little time has passed. The button would first offer the way back. */
export async function goOn(page: Page, to: string) {
  await page.evaluate(async () => {
    const code = location.pathname.split("/")[2];
    const { id } = await (await fetch(`/api/sessions/${code}/enter`, { method: "POST" })).json();
    const socket = new WebSocket(`ws://${location.host}/api/sessions/${id}/live`);
    await new Promise<void>((done, failed) => {
      const message = { commandId: crypto.randomUUID(), command: { type: "advance" }, acknowledged: [] };
      socket.onopen = () => socket.send(JSON.stringify(message));
      socket.onmessage = ({ data }) => {
        if (JSON.parse(data).type === "accepted") done();
      };
      socket.onclose = () => failed(new Error("the session closed the connection"));
    });
    socket.onclose = null;
    socket.close();
  });
  await expect(page.locator(".standing")).toContainText(to);
}

/** A seat's popover, or its panel while the circle is arranged. */
export const popover = (page: Page, name: string) => page.getByRole("region", { name, exact: true });

/** Selects a seat, unless it is already selected. */
export async function choose(page: Page, name: string) {
  const token = seat(page, name);
  // A vote that was just closed may not be over on the page yet, and until then a
  // token does nothing.
  await expect(async () => {
    if ((await token.getAttribute("aria-pressed")) !== "true") await token.click();
    await expect(token).toHaveAttribute("aria-pressed", "true", { timeout: 1000 });
  }).toPass();
}

/** Picks a character for a seat, or none. */
export async function setCharacter(page: Page, name: string, character: string | null) {
  await choose(page, name);
  // By day, other seats lie over the popover until a pointer is on it, which a
  // test's doesn't pass over. Keys reach its buttons all the same.
  await page.getByRole("button", { name: /^(Change character|Choose a character|Change the character)$/ }).press("Enter");
  const dialog = page.getByRole("dialog", { name: "Choose a character" });
  if (character === null) await dialog.getByRole("button", { name: /^(No character|Not known)$/ }).click();
  else {
    await dialog.getByRole("searchbox").fill(character);
    await dialog.getByRole("button", { name: new RegExp(`^${character}( In play)?$`) }).click();
  }
  await expect(dialog).toBeHidden();
}

/** Sets a seat's side, which pressing again takes away. */
export async function setSide(page: Page, name: string, side: "Good" | "Evil") {
  await choose(page, name);
  await page.getByRole("group", { name: "Alignment" }).getByRole("button", { name: side, exact: true }).press("Enter");
}

/** Marks a death with the shroud. At night, it doesn't ask for the cause. */
/** With `keyboard`, it works where a wide sheet lies over the seat. */
export async function markDead(page: Page, name: string, { keyboard = false } = {}) {
  const mark = page.getByRole("button", { name: `Mark dead: ${name}` });
  if (keyboard) await mark.press("Enter");
  else await mark.click();
  const skip = page.getByRole("region", { name: "Cause of death" }).getByRole("button", { name: "Skip" });
  if (await skip.isVisible()) await (keyboard ? skip.press("Enter") : skip.click());
  await expect(seat(page, name)).toHaveAttribute("aria-label", /, (dead|death not announced)/);
}

/** Adds a reminder token through the seat's popover: one to choose, or one's own words. */
export async function addReminder(page: Page, name: string, says: string | RegExp, { custom = false, others = false } = {}) {
  await choose(page, name);
  await page.getByRole("button", { name: `Add a reminder token to ${name}` }).click();
  const dialog = page.getByRole("dialog", { name: "Reminder token" });
  if (custom) {
    await dialog.getByRole("button", { name: "Custom" }).click();
    await dialog.getByLabel("What it says").fill(says as string);
    await dialog.getByRole("button", { name: "Add", exact: true }).click();
  } else {
    if (others) await dialog.getByRole("button", { name: /^(Not in play|Others)$/ }).click();
    await dialog.getByRole("button", { name: says }).click();
  }
  await expect(dialog).toBeHidden();
}

/** Shows what can be done with a placed reminder token: by pointing at it, or by tapping it. */
export async function reminder(page: Page, label: string, within: Page | Locator = page) {
  const token = within.getByRole("button", { name: label, exact: true });
  const fingers = await page.evaluate(() => matchMedia("(hover: none)").matches);
  const item = within.getByRole("listitem").filter({ has: page.getByRole("button", { name: label, exact: true }) });
  // What can be done with it comes up on top of it.
  if (!fingers) {
    // Others may lie on it until the stack opens, and then it is further on.
    return expect(async () => {
      await item.hover({ force: true });
      await expect(item.locator(".does button").first()).toBeVisible({ timeout: 300 });
    }).toPass();
  }
  // The first tap may only open the stack.
  for (let tap = 0; tap < 2 && !(await item.evaluate((li) => li.classList.contains("picked"))); tap++) await token.click({ force: true });
  await expect(item).toHaveClass(/picked/);
}

/** Selects the nominator, whose popover opens, and then whom they nominate. */
export async function nominate(page: Page, who: string, whom: string) {
  await choose(page, who);
  await expect(page.getByRole("button", { name: "Nominate self" })).toBeVisible();
  await seat(page, whom).click();
}

/** Nominates, and waits for the vote. */
export async function openVote(page: Page, who: string, whom: string) {
  await nominate(page, who, whom);
  await expect(page.getByRole("button", { name: "Start", exact: true })).toBeVisible();
}

/** Starts the hand, and waits until it has asked everyone. These players raise their hands. */
export async function runVote(page: Page, voters: Page[] = []) {
  await page.getByRole("button", { name: "Start", exact: true }).click();
  await expect(page.getByRole("button", { name: "Reset" })).toBeVisible();
  for (const voter of voters) {
    await voter.getByRole("button", { name: "Raise hand" }).click();
    await expect(voter.getByRole("button", { name: "Raise hand" })).toHaveAttribute("aria-pressed", "true");
  }
  await expect(page.getByRole("button", { name: /^(Pause|Resume)$/ })).toHaveCount(0, { timeout: 30_000 });
}

/** A whole vote, closed by the storyteller. */
export async function vote(page: Page, who: string, whom: string, voters: Page[] = []) {
  await openVote(page, who, whom);
  await runVote(page, voters);
  await page.getByRole("button", { name: "Close", exact: true }).click();
  await expect(page.getByRole("button", { name: "Reset" })).toHaveCount(0);
}

export async function startTimer(page: Page, length: string) {
  await page.getByRole("button", { name: "Timer", exact: true }).click();
  await page.getByRole("list", { name: "Start a timer" }).getByRole("button", { name: length, exact: true }).click();
}

/** How fast the pointer goes in votes this storyteller runs, from the settings. */
export async function pace(page: Page, ms: number, countdown?: boolean) {
  await page.getByRole("button", { name: "Settings" }).click();
  const settings = page.getByRole("dialog", { name: "Settings" });
  await settings.getByRole("tab", { name: "Storyteller" }).click();
  await settings.getByLabel("Speed of the pointer").fill(String(ms));
  if (countdown !== undefined) await settings.getByLabel("Count down from 3 first").setChecked(countdown);
  await page.keyboard.press("Escape");
  await expect(settings).toBeHidden();
}
