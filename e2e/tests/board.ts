import { fileURLToPath } from "node:url";
import { expect, type Page } from "@playwright/test";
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
  const code = await createSession(page);
  await page.getByRole("button", { name: "Use the example" }).click();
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
export const seat = (page: Page, name: string) =>
  page.locator(`[data-seat]:is([aria-label="${name}"], [aria-label^="${name},"])`);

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
export async function deal(page: Page) {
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
  await expect(page.getByRole("button", { name: "Assign again" })).toBeVisible();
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

export async function nominate(page: Page, who: string, whom: string) {
  await seat(page, who).click();
  await page.getByRole("button", { name: "Nominates…" }).click();
  await expect(page.getByRole("heading", { name: `Who does ${who} nominate?` })).toBeVisible();
  await seat(page, whom).click();
}

/** Nominates, and waits. Until the vote is open, tapping a seat only selects it. */
export async function openVote(page: Page, who: string, whom: string) {
  await nominate(page, who, whom);
  await expect(page.getByRole("button", { name: "Close the vote" })).toBeVisible();
}

/** Takes a vote by tapping the seats, and closes it. */
export async function vote(page: Page, who: string, whom: string, voters: string[]) {
  await openVote(page, who, whom);
  for (const name of voters) {
    await seat(page, name).click();
    await expect(seat(page, name)).toHaveAttribute("aria-label", /, voting/);
  }
  await page.getByRole("button", { name: "Close the vote" }).click();
  await expect(page.getByRole("button", { name: "Close the vote" })).toHaveCount(0);
}
