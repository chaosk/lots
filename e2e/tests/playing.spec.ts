// What each person sees while a game is played. FR-007 to FR-012, FR-021,
// FR-026 and FR-047 of specs/003-remote-sessions.
import { deal, sessionFor, seat, showTab, sitDown } from "./board";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];

test("players see their own character once it is sent, and nobody else's", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await deal(page);
  const label = async (name: string) => (await seat(page, name).getAttribute("aria-label"))!.split(", ")[1];
  const [hers, theirs] = [await label("Ada"), await label("Bo")];

  await seat(ada, "Ada").click();
  const panel = ada.getByRole("complementary", { name: "Controls" });
  await expect(panel).toContainText("Your character appears here once the storyteller sends it");
  await page.getByRole("button", { name: "Send characters to players" }).click();
  await expect(page.getByRole("button", { name: "Characters sent" })).toBeDisabled();
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", `Ada, your seat, ${hers}`);
  await expect(seat(bo, "Bo")).toHaveAttribute("aria-label", `Bo, your seat, ${theirs}`);
  await expect(seat(ada, "Bo")).toHaveAttribute("aria-label", "Bo");
  for (const name of ["Ada", "Bo"]) await expect(seat(wes, name)).toHaveAttribute("aria-label", name);

  // A later correction on the board reaches nobody.
  await seat(page, "Ada").click();
  await page.getByText("Character, side and final vote").click();
  const other = hers === "Cook" ? "Diver" : "Cook";
  await page.getByRole("combobox", { name: "Character" }).selectOption({ label: other });
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", new RegExp(`^Ada, ${other}`));
  // Something public comes after it, so it would have arrived by now.
  await page.getByRole("button", { name: "Start the first night" }).click();
  await expect(ada.getByRole("heading", { name: "Night 1" })).toBeVisible();
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", `Ada, your seat, ${hers}`);

  // A death at night stays with the storyteller until it is announced.
  await seat(page, "Bo").click();
  await page.getByRole("button", { name: "Mark dead" }).click();
  await expect(seat(page, "Bo")).toHaveAttribute("aria-label", /death not announced/);
  await page.getByRole("button", { name: "Start day 1" }).click();
  await expect(bo.getByRole("heading", { name: "Day 1" })).toBeVisible();
  for (const them of [ada, bo, wes]) await expect(seat(them, "Bo")).not.toHaveAttribute("aria-label", /dead/);
  await page.getByRole("button", { name: "Announce Bo's death" }).click();
  for (const them of [ada, bo, wes]) await expect(seat(them, "Bo")).toHaveAttribute("aria-label", /dead/);
  await expect(wes.getByRole("button", { name: "7 of 8 players alive" })).toBeVisible();
});

test("everyone has the characters, the timer and the circle, and no night order", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await ada.keyboard.press("c");
  await expect(ada.getByRole("region", { name: "Characters" })).toContainText("Lampkeeper");
  await ada.keyboard.press("o");
  await expect(ada.getByRole("region", { name: /night/i })).toHaveCount(0);
  await expect(ada.getByRole("button", { name: /night/i })).toHaveCount(0);

  await page.getByRole("combobox", { name: "Start a timer" }).selectOption({ label: "2 min" });
  await expect(ada.getByRole("timer")).toHaveText(/^1:5\d$|^2:00$/);
  await expect(ada.getByRole("button", { name: "Pause" })).toHaveCount(0);
  await page.getByRole("button", { name: "Stop", exact: true }).click();
  await expect(ada.getByRole("timer")).toHaveCount(0);

  await showTab(page, "Circle");
  await page.getByRole("button", { name: "Add a seat" }).click();
  await expect(ada.locator("[data-seat]")).toHaveCount(9);
});

test("a storyteller who forgot to send the characters is reminded", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await deal(page);
  await page.getByRole("button", { name: "Start the first night" }).click();
  await page.getByRole("button", { name: "Send characters" }).click();
  await expect(page.getByRole("button", { name: "Send characters" })).toHaveCount(0);
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", /^Ada, your seat, \w/);
});
