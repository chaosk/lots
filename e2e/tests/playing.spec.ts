// What each person sees while a game is played. FR-007 to FR-012, FR-021,
// FR-026 and FR-047 of specs/003-remote-sessions.
import type { Locator } from "@playwright/test";
import { choose, deal, markDead, popover, sessionFor, seat, setCharacter, showTab, sitDown } from "./board";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];

test("players see their own character as soon as it is assigned, and nobody else's", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada, bo] = await sitDown(page, code, guest, ["Ada", "Bo"], SEATS);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await seat(ada, "Ada").click();
  await expect(popover(ada, "Ada").getByRole("button", { name: "Choose a character" })).toBeVisible();
  // Who runs the game is in a corner of the circle.
  await expect(ada.getByRole("list", { name: "Storytellers" }).getByRole("listitem")).toHaveCount(1);
  await ada.keyboard.press("Escape");
  await deal(page);
  const label = async (name: string) => (await seat(page, name).getAttribute("aria-label"))!.split(", ")[1];
  const [hers, theirs] = [await label("Ada"), await label("Bo")];

  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", `Ada, your seat, ${hers}`);
  await expect(seat(bo, "Bo")).toHaveAttribute("aria-label", `Bo, your seat, ${theirs}`);
  await expect(seat(ada, "Bo")).toHaveAttribute("aria-label", "Bo");
  for (const name of ["Ada", "Bo"]) await expect(seat(wes, name)).toHaveAttribute("aria-label", name);

  // A correction on the board reaches nobody, even before the game starts.
  const other = hers === "Cook" ? "Diver" : "Cook";
  await setCharacter(page, "Ada", other);
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Go to night" }).click();
  await expect(ada.getByRole("heading", { name: "Night 1" })).toBeVisible();
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", new RegExp(`^Ada, ${other}`));

  // A death at night stays with the storyteller until it is announced.
  await markDead(page, "Bo");
  await expect(seat(page, "Bo")).toHaveAttribute("aria-label", /death not announced/);
  await page.getByRole("button", { name: "Go to day" }).click();
  // Something public came after the correction, so that would have arrived by now.
  for (const them of [ada, bo, wes]) await expect(them.getByRole("heading", { name: "Day 1" })).toBeVisible();
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", `Ada, your seat, ${hers}`);
  for (const them of [ada, bo, wes]) await expect(seat(them, "Bo")).not.toHaveAttribute("aria-label", /dead/);
  await page.getByRole("button", { name: "Announce death: Bo" }).click();
  for (const them of [ada, bo, wes]) await expect(seat(them, "Bo")).toHaveAttribute("aria-label", /dead/);
  await expect(wes.getByRole("button", { name: "7/8 alive" })).toBeVisible();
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

test("whoever sits down after assigning is sent their character by the storyteller", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, SEATS);
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await deal(page);
  await expect(page.getByRole("button", { name: "Send it" })).toHaveCount(0);
  const [bo] = await sitDown(page, code, guest, ["Bo"], ["Seat 2"]);
  await expect(page.getByText("Bo sat down after characters were assigned, and hasn't seen theirs.")).toBeVisible();
  await expect(seat(bo, "Bo")).toHaveAttribute("aria-label", "Bo, your seat");
  await page.getByRole("button", { name: "Send it" }).click();
  await expect(seat(bo, "Bo")).toHaveAttribute("aria-label", /^Bo, your seat, \w/);
  await expect(page.getByRole("button", { name: "Send it" })).toHaveCount(0);

  // Others in their place only if the storyteller is sure.
  const before = await seat(ada, "Ada").getAttribute("aria-label");
  await showTab(page, "Characters");
  await page.getByRole("button", { name: "Assign again" }).click();
  const doubt = page.getByRole("dialog").filter({ hasText: "Players have already seen their characters" });
  await expect(doubt).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(doubt).toHaveCount(0);
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", before!);
});

test("pronouns are below the name, and who is missing below that", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, ["Seat 1", "Seat 2", "Seat 3", "Dee", "Eli"]);
  const bo = await guest("Bo");
  await bo.goto("/account");
  await bo.getByLabel(/^Pronouns/).fill("they/them");
  await bo.getByRole("button", { name: "Save", exact: true }).click();
  await expect(bo.getByText("Saved.")).toBeVisible();
  await bo.goto(`/sessions/${code}`);
  await seat(bo, "Seat 2").click();
  await expect(seat(page, "Bo")).toHaveAttribute("aria-label", /^Bo, they\/them/);

  const middle = async (what: Locator) => {
    const box = (await what.boundingBox())!;
    return box.y + box.height / 2;
  };
  const plate = seat(page, "Bo").locator(".player");
  expect(await middle(plate.getByText("they/them"))).toBeGreaterThan(await middle(plate.getByText("Bo", { exact: true })));
  const empty = seat(page, "Dee");
  expect(await middle(empty.getByText("Empty"))).toBeGreaterThan(await middle(empty.locator(".player")));
  // The disc is where it would be without them.
  const height = async (name: string) => (await seat(page, name).boundingBox())!.height;
  expect(await height("Bo")).toBeCloseTo(await height("Dee"), 0);
});
