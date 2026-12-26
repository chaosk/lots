import type { Page } from "@playwright/test";
import { addPlayers, CHARACTERS, circle, deal, EIGHT, sessionFor, seat, setCharacter, showTab } from "./board";
import { expect, expectAccessible, test } from "./support";

async function middle(page: Page, name: string) {
  const box = (await seat(page, name).locator(".disc").boundingBox())!;
  return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
}

type Point = { x: number; y: number };
const between = (a: Point, b: Point) => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });

async function drag(page: Page, from: Point, to: Point) {
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps: 4 });
  await page.mouse.move(to.x, to.y, { steps: 4 });
  await page.mouse.up();
}

/** Waits until the whole circle is in view and has stopped gliding. */
async function settled(page: Page) {
  const ring = page.locator(".ring");
  await ring.evaluate((ring) => ring.scrollIntoView({ block: "center" }));
  const places = () =>
    ring.evaluate((ring) =>
      JSON.stringify([...ring.querySelectorAll("[data-seat]")].map((seat) => seat.getBoundingClientRect())),
    );
  await expect
    .poll(async () => {
      const before = await places();
      await page.waitForTimeout(80);
      return (await places()) === before;
    })
    .toBe(true);
}

test("seats move by mouse, only while the circle is being edited", async ({ page, address }) => {
  await sessionFor(page, address);
  await settled(page);
  await drag(page, await middle(page, "Ada"), await middle(page, "Dee"));
  await expect.poll(() => circle(page)).toEqual(["Dee", "Bo", "Cy", "Ada", "Eli", "Fen", "Gus", "Hal"]);
  await settled(page);
  await drag(page, await middle(page, "Hal"), between(await middle(page, "Bo"), await middle(page, "Cy")));
  let moved = ["Dee", "Bo", "Hal", "Cy", "Ada", "Eli", "Fen", "Gus"];
  await expect.poll(() => circle(page)).toEqual(moved);

  // On someone's middle is a swap, as above, and on their bottom too. On their
  // top is the seat after them, on either side of the circle.
  const top = async (name: string) => {
    const box = (await seat(page, name).boundingBox())!;
    return { x: box.x + box.width / 2, y: box.y + box.height * 0.12 };
  };
  const bottom = async (name: string) => {
    const box = (await seat(page, name).locator(".player").boundingBox())!;
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  };
  await drag(page, await middle(page, "Hal"), await top("Bo"));
  expect(await circle(page)).toEqual(moved);
  await drag(page, await middle(page, "Dee"), await top("Gus"));
  await expect.poll(() => circle(page)).toEqual(["Bo", "Hal", "Cy", "Ada", "Eli", "Fen", "Gus", "Dee"]);
  await settled(page);
  const to = await top("Bo");
  const from = await middle(page, "Dee");
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  await page.mouse.move(to.x, to.y, { steps: 6 });
  await expect(seat(page, "Dee")).toContainText("Sit after Bo");
  await page.mouse.up();
  await expect.poll(() => circle(page)).toEqual(["Bo", "Dee", "Hal", "Cy", "Ada", "Eli", "Fen", "Gus"]);
  await settled(page);
  await drag(page, await middle(page, "Dee"), await bottom("Fen"));
  moved = ["Bo", "Fen", "Hal", "Cy", "Ada", "Eli", "Dee", "Gus"];
  await expect.poll(() => circle(page)).toEqual(moved);

  // Only with the circle's own controls open.
  await page.keyboard.press("1");
  await expect(page.locator(".ring.editing")).toHaveCount(0);
  await settled(page);
  await drag(page, await middle(page, "Ada"), await middle(page, "Dee"));
  await page.waitForTimeout(300);
  expect(await circle(page)).toEqual(moved);

  await showTab(page, "Circle");
  await page.getByRole("button", { name: "Shuffle the seats" }).click();
  await expect.poll(() => circle(page)).not.toEqual(moved);
  expect((await circle(page)).sort()).toEqual(EIGHT);

  await page.getByRole("button", { name: "Clear all seats" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Cancel" }).click();
  await expect(page.locator("[data-seat]")).toHaveCount(8);
  await page.getByRole("button", { name: "Clear all seats" }).click();
  await page.getByRole("button", { name: "Do it anyway" }).click();
  await expect(page.locator("[data-seat]")).toHaveCount(0);
});

test("seats move by touch", async ({ page, address, browserName, hasTouch }) => {
  test.skip(browserName !== "chromium" || !hasTouch, "only Chromium can be sent real touches");
  await sessionFor(page, address);
  await settled(page);
  const [from, to] = [await middle(page, "Ada"), await middle(page, "Cy")];
  const touches = await page.context().newCDPSession(page);
  const send = (type: "touchStart" | "touchMove" | "touchEnd", at?: Point) =>
    touches.send("Input.dispatchTouchEvent", { type, touchPoints: at ? [at] : [] });
  await send("touchStart", from);
  for (let step = 1; step <= 6; step++) {
    await send("touchMove", {
      x: from.x + ((to.x - from.x) * step) / 6,
      y: from.y + ((to.y - from.y) * step) / 6,
    });
  }
  await send("touchEnd");
  await expect.poll(() => circle(page)).toEqual(["Cy", "Bo", "Ada", "Dee", "Eli", "Fen", "Gus", "Hal"]);
});

test("a wrong number of characters isn't assigned, and the right one is", async ({ page, address }) => {
  await sessionFor(page, address);
  await showTab(page, "Characters");
  await page.getByRole("button", { name: "Cook", exact: true }).click();
  await expect(page.getByRole("button", { name: "Assign characters" })).toBeDisabled();
  await expect(page.getByText("1 of 8 characters chosen.")).toBeVisible();
  await page.getByRole("button", { name: "Cook", exact: true }).click();
  await expect(page.getByText("0 of 8 characters chosen.")).toBeVisible();

  await deal(page);
  const characters = () =>
    page
      .locator("[data-seat]")
      .evaluateAll((seats) => seats.map((seat) => seat.getAttribute("aria-label")!.split(", ")[1]).sort());
  await expect.poll(characters).toEqual([
    "Cook", "Diver", "Ferrier", "Fogsinger", "Gull Feeder", "Lampkeeper", "Mapmaker", "Saboteur",
  ]);
  // How many there are is only in the middle while that is being changed.
  const size = page.getByText("Full crew", { exact: true });
  await expect(size).toHaveCount(0);
  await showTab(page, "Circle");
  await expect(size).toBeVisible();
  await showTab(page, "Characters");

});

test("bluffs have a tray, and are chosen like characters", async ({ page, address }) => {
  await sessionFor(page, address);
  const left = page.getByRole("group", { name: "This game" });
  await expect(left.getByRole("button", { name: "Bluffs", exact: true })).toHaveCount(0);
  await deal(page);

  // It opens by itself, with a place for each, and is no larger than that.
  const sheet = page.getByRole("region", { name: "Bluffs", exact: true });
  const empty = sheet.getByRole("button", { name: "Choose a bluff" });
  await expect(empty).toHaveCount(2);
  await expect(sheet.getByRole("listitem")).toHaveCount(0);
  expect((await sheet.boundingBox())!.height).toBeLessThan(250);
  await empty.first().click();
  const picker = page.getByRole("region", { name: "Select a bluff" });
  await expect(picker.getByRole("button", { name: "Shuffle" })).toHaveCount(0);
  const tile = (name: string | RegExp) => picker.getByRole("button", { name });
  // It lies over the circle.
  await expect(page.locator("[data-seat]")).toHaveCount(8);
  await expect(tile("Cook In play")).toBeDisabled();
  // One goes in the place that was pressed, and that is all.
  await tile("Signaller").click();
  await expect(picker).toHaveCount(0);
  await expect(seat(page, "Ada")).toBeVisible();
  await expect(empty).toHaveCount(1);
  await empty.click();
  // Another place can't have the same one, and several Deckhands are still one bluff.
  await expect(tile("Signaller Chosen")).toBeDisabled();
  await expect(tile("One more Deckhand")).toHaveCount(0);
  await expectAccessible(page);
  await tile("Netmender").click();
  await expect(sheet.getByRole("listitem")).toHaveText(["Signaller", "Netmender"]);
  await expect(empty).toHaveCount(0);
  await expectAccessible(page);

  // Its name closes it.
  await left.getByRole("button", { name: "Bluffs", exact: true }).click();
  await expect(sheet).toHaveCount(0);

  // They can also be changed at night, and pressing the same one again takes it away.
  await page.getByRole("button", { name: "Go to night" }).click();
  await expect(page.getByRole("button", { name: "Go to day" })).toBeVisible();
  await left.getByRole("button", { name: "Bluffs", exact: true }).click();
  await sheet.getByRole("button", { name: "Signaller" }).click();
  await tile("Signaller").click();
  await expect(picker).toHaveCount(0);
  await expect(sheet.getByRole("listitem")).toHaveText(["Netmender"]);
});

test("small games have no bluffs", async ({ page, address }) => {
  await sessionFor(page, address, EIGHT.slice(0, 5));
  await showTab(page, "Characters");
  for (const name of ["Lampkeeper", "Cook", "Mapmaker", "Ferrier", "Saboteur"]) {
    await page.getByRole("button", { name, exact: true }).click();
  }
  await page.getByRole("button", { name: "Assign characters" }).click();
  await expect(page.getByRole("button", { name: "Setup", exact: true })).toHaveAttribute("aria-expanded", "false");
  await showTab(page, "Characters");
  await expect(page.getByRole("button", { name: "Assign again" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Bluffs", exact: true })).toHaveCount(0);
});

test("with the right mutator, characters picked on tokens stay and the rest are random", async ({ page, address }) => {
  await sessionFor(page, address);
  await showTab(page, "Mutators");
  await page.getByRole("button", { name: /^Calm Seas / }).click();
  await page.keyboard.press("Escape");
  // Picked before assigning, and after.
  await setCharacter(page, "Ada", "Saboteur");
  await page.keyboard.press("Escape");
  await deal(page, { sends: true });
  await expect(seat(page, "Ada")).toHaveAttribute("aria-label", "Ada, Saboteur");
  await setCharacter(page, "Bo", "Cook");
  await page.keyboard.press("Escape");
  for (let round = 0; round < 3; round++) {
    await showTab(page, "Characters");
    await page.getByRole("button", { name: "Assign again" }).click();
    await expect(seat(page, "Ada")).toHaveAttribute("aria-label", "Ada, Saboteur");
    await expect(seat(page, "Bo")).toHaveAttribute("aria-label", "Bo, Cook");
  }
  // The controls stay for sending them out, which closes them.
  const controls = page.getByRole("button", { name: "Setup", exact: true });
  await expect(controls).toHaveAttribute("aria-expanded", "true");
  await page.getByRole("button", { name: "Send out characters" }).click();
  await expect(controls).toHaveAttribute("aria-expanded", "false");
});

test("a seat's menu does everything that dragging does", async ({ page, address }) => {
  await sessionFor(page, address, ["Ada", "Bo", "Cy", "Dee"]);
  await seat(page, "Ada").click();
  await page.getByLabel("Swap with").selectOption({ label: "Cy" });
  await expect.poll(() => circle(page)).toEqual(["Cy", "Bo", "Ada", "Dee"]);
  await page.getByLabel("Sit after").selectOption({ label: "Cy" });
  await expect.poll(() => circle(page)).toEqual(["Cy", "Ada", "Bo", "Dee"]);
  await page.getByLabel("Name", { exact: true }).fill("Adele");
  await page.getByRole("button", { name: "Rename" }).click();
  await expect(seat(page, "Adele")).toBeVisible();
  await page.getByRole("button", { name: "Remove this seat" }).click();
  await expect.poll(() => circle(page)).toEqual(["Cy", "Bo", "Dee"]);
  // Its panel went with it.
  await addPlayers(page, ["Eli"]);
});

test("assigning right after choosing the last character shows the circle", async ({ page, address }) => {
  await sessionFor(page, address);
  await showTab(page, "Characters");
  await expect(page.getByRole("region", { name: "Choose characters" })).toBeVisible();
  // All within a moment, so nothing has been answered yet.
  await page.evaluate((names) => {
    const press = (name: string) => [...document.querySelectorAll("button")].find((one) => one.textContent!.trim() === name)!.click();
    for (const name of [...names, "Assign characters"]) press(name);
  }, CHARACTERS);
  for (const name of EIGHT) await expect(seat(page, name)).toHaveAttribute("aria-label", /, \w/);
});

test("characters are tokens, at most seven in a row, and shuffle within their character type", async ({ page, address }) => {
  await sessionFor(page, address);
  await showTab(page, "Characters");
  const picker = page.getByRole("region", { name: "Choose characters" });
  const names = () => picker.locator(".character-type").evaluateAll((types) =>
    types.map((type) => [...type.querySelectorAll(".tile .character")].map((name) => name.textContent!)));
  await picker.getByRole("button", { name: "Cook", exact: true }).click();
  const before = await names();
  const rows = await picker.locator(".tiles").evaluateAll((types) =>
    types.flatMap((type) => {
      const tops = [...type.children].map((one) => Math.round(one.getBoundingClientRect().top));
      return [...new Set(tops)].map((top) => tops.filter((one) => one === top).length);
    }));
  expect(Math.max(...rows)).toBeLessThanOrEqual(7);
  for (const disc of await picker.locator(".disc").all()) {
    const { width, height } = (await disc.boundingBox())!;
    expect(Math.abs(width - height)).toBeLessThan(1);
  }

  // By chance the order can stay the same, but not for long.
  await expect(async () => {
    await picker.getByRole("button", { name: "Shuffle" }).click();
    expect(await names()).not.toEqual(before);
  }).toPass();
  const sorted = (types: string[][]) => types.map((type) => [...type].sort());
  expect(sorted(await names())).toEqual(sorted(before));
  await expect(picker.getByRole("button", { name: "Cook", exact: true })).toHaveAttribute("aria-pressed", "true");
  await expectAccessible(page);

  // Opening it again brings the script's order back.
  await picker.getByRole("button", { name: "Close" }).click();
  await expect(picker).toHaveCount(0);
  await page.getByRole("button", { name: "Choose characters" }).click();
  await expect(picker).toBeVisible();
  expect(await names()).toEqual(before);
});

test("between games it can be night, and a game needs everyone's character", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  const both = async (stage: string, night: boolean) => {
    for (const them of [page, wes]) {
      await expect(them.getByRole("heading", { name: stage, exact: true })).toBeAttached();
      await expect(them.locator(".board.night")).toHaveCount(night ? 1 : 0);
    }
  };
  await both("Between games", false);
  await page.getByRole("button", { name: "Go to night" }).click();
  await both("Between games", true);
  await page.getByRole("button", { name: "Go to day" }).click();
  await both("Between games", false);
  await page.getByRole("button", { name: "Go to night" }).click();
  await both("Between games", true);
  // Assigning them is done by day again.
  await deal(page);
  await both("Preparing night 1", false);
  await showTab(page, "Circle");
  await page.getByRole("button", { name: "Add a seat" }).click();
  await page.getByRole("button", { name: "Go to night" }).click();
  await expect(page.getByText("1 player has no character.")).toBeVisible();
  await both("Preparing night 1", false);
});

test("after assigning, the controls stay closed when the page is reloaded", async ({ page, address }) => {
  await sessionFor(page, address);
  await deal(page);
  await page.reload();
  await expect(page.getByRole("button", { name: "Go to night" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Setup", exact: true })).toHaveAttribute("aria-expanded", "false");
});

test("while setting up, a reload keeps the controls on the same tab", async ({ page, address }) => {
  await sessionFor(page, address);
  const tabs = page.getByRole("group", { name: "Show" });
  for (const name of ["Game", "Mutators", "Circle"] as const) {
    await showTab(page, name);
    await page.reload();
    await expect(tabs.getByRole("button", { name })).toHaveAttribute("aria-pressed", "true");
  }
  // Put away, they stay away.
  await page.getByRole("button", { name: "Setup", exact: true }).click();
  await page.reload();
  await expect(page.getByRole("button", { name: "Go to night" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Setup", exact: true })).toHaveAttribute("aria-expanded", "false");
});
