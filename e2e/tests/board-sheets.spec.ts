import { deal, goOn, sessionFor, seat, sitDown, startNight } from "./board";
import { expect, test } from "./support";

test("C shows the characters on the script, then their text, then hides them", async ({ page, address }) => {
  await sessionFor(page, address);
  const sheet = page.getByRole("region", { name: "Characters", exact: true });
  await expect(sheet).toHaveCount(0);
  await page.keyboard.press("c");
  // Its tab says what it is.
  await expect(sheet.getByRole("heading").first()).toHaveText("Crew");
  // Travellers come and go, and the pack leaves them off.
  await expect(sheet.getByRole("heading", { name: "Castaways" })).toHaveCount(0);
  await expect(sheet.getByRole("heading", { name: "Weather" })).toBeVisible();
  await expect(sheet.getByRole("listitem").filter({ hasText: "Lampkeeper" })).toBeVisible();
  // Names only: what the pack says about their text waits for the text.
  await expect(sheet.getByRole("paragraph")).toHaveCount(0);
  const texts = sheet.getByRole("listitem").getByRole("paragraph");
  await page.keyboard.press("c");
  await expect(texts.first()).toBeVisible();
  await expect(sheet.getByText("* Not the first night")).toBeVisible();
  await page.keyboard.press("c");
  await expect(sheet).toHaveCount(0);

  // The same without a keyboard.
  const tab = page.getByRole("group", { name: "Sheets" }).getByRole("button", { name: "Characters" });
  await tab.click();
  await expect(tab).toHaveAttribute("aria-expanded", "true");
  await sheet.getByText("Lampkeeper").click();
  await expect(texts.first()).toBeVisible();
  await expect(sheet.getByRole("button")).toHaveCount(0);
  await sheet.getByText("Lampkeeper").click();
  await expect(sheet).toHaveCount(0);
});

test("a night's sheet names who has each character", async ({ page, address }) => {
  await sessionFor(page, address);
  const tabs = page.getByRole("group", { name: "Sheets" });
  const first = page.getByRole("region", { name: "First night" });
  const fogsinger = first.getByRole("listitem").filter({ hasText: "Fogsinger" });
  await tabs.getByRole("button", { name: "First night" }).click();
  await expect(fogsinger).toHaveClass(/absent/);
  await expect(fogsinger.getByRole("button")).toHaveCount(0);

  await deal(page);
  const name = await fogsinger.getByRole("button").innerText();
  await expect(seat(page, name)).toHaveAttribute("aria-label", `${name}, Fogsinger`);
  await expect(fogsinger).not.toHaveClass(/absent/);
  await tabs.getByRole("button", { name: "Other nights" }).click();
  await expect(first).toHaveCount(0);
  await expect(page.getByRole("region", { name: "Other nights" })).toBeVisible();
});

test("O shows the order of tonight or the next night", async ({ page, address }) => {
  await sessionFor(page, address);
  const first = page.getByRole("region", { name: "First night" });
  const other = page.getByRole("region", { name: "Other nights" });
  await page.keyboard.press("o");
  await expect(first).toBeVisible();
  await expect(first.getByRole("paragraph")).toHaveCount(0);
  await page.keyboard.press("o");
  await expect(first.getByRole("paragraph").first()).toBeVisible();
  await page.keyboard.press("o");
  await expect(first).toHaveCount(0);

  // It doesn't open by itself.
  await startNight(page);
  await expect(page.locator(".standing")).toContainText("Night 1");
  await expect(first).toHaveCount(0);
  await page.keyboard.press("o");
  await expect(first).toBeVisible();
  await page.keyboard.press("o");
  await page.keyboard.press("o");
  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(page.locator(".standing")).toContainText("Day 1");
  await page.keyboard.press("o");
  await expect(other).toBeVisible();
});

test("the corner shows how the game stands", async ({ page, address }) => {
  await sessionFor(page, address);
  const alive = page.getByRole("button", { name: "8/8 alive" });
  const usual = page.getByRole("tooltip");
  await expect(usual).toHaveCount(0);
  await expect(page.locator(".standing")).not.toContainText("since");
  await alive.focus();
  await expect(usual).toContainText("Character distribution: ");
  await expect(usual).toContainText(/\d Crew \/ \d Wreckers/);
  await alive.blur();
  await expect(usual).toHaveCount(0);
  await alive.hover();
  await expect(usual).toBeVisible();
  await startNight(page);
  await expect(page.locator(".standing")).toContainText(/Night 1 \(since \d\d:\d\d\)/);
});

test("the circle goes straight to its new place when something opens beside it", async ({ page, address }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await sessionFor(page, address);
  await deal(page);
  // It still moves to where the controls were.
  await page.waitForTimeout(500);
  const names = page.getByRole("group", { name: "This game" }).getByRole("button", { name: "Bluffs", exact: true });
  // Where each seat is and how wide, as drawn in every frame after a press.
  const press = () =>
    names.evaluate(async (button: HTMLElement) => {
      const drawn = () => new Promise((after) => requestAnimationFrame(() => setTimeout(after)));
      const look = () =>
        [...document.querySelectorAll("[data-seat] .disc")].flatMap((seat) => {
          const { x, y, width, height } = seat.getBoundingClientRect();
          return [x + width / 2, y + height / 2, width];
        });
      await drawn();
      const frames = [look()];
      button.click();
      const begun = performance.now();
      while (performance.now() - begun < 500) {
        await drawn();
        frames.push(look());
      }
      return frames;
    });
  for (const _ of ["closes", "opens"]) {
    const frames = await press();
    const [first, last] = [frames[0], frames[frames.length - 1]];
    if (page.viewportSize()!.width > 992) expect(Math.abs(last[0] - first[0])).toBeGreaterThan(20);
    for (const [what, end] of last.entries()) {
      const way = Math.sign(end - first[what]) || 1;
      let left = Math.abs(end - first[what]);
      for (const frame of frames) {
        const now = (end - frame[what]) * way;
        // Neither back nor too far. Positions are rounded a little.
        expect(now).toBeLessThanOrEqual(left + 1.5);
        expect(now).toBeGreaterThanOrEqual(-1.5);
        left = Math.min(left, now);
      }
    }
  }
});

test("the controls slide in and out", async ({ page, address }) => {
  test.skip(page.viewportSize()!.width <= 992, "On narrow screens nothing slides.");
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await sessionFor(page, address);
  await startNight(page);
  for (const panel of [".side:not(.ghost)", ".side.ghost"]) {
    const places = await page.getByRole("button", { name: "Setup", exact: true }).evaluate(async (button: HTMLElement, panel) => {
      const places: number[] = [];
      button.click();
      const begun = performance.now();
      while (performance.now() - begun < 500) {
        await new Promise((after) => requestAnimationFrame(() => setTimeout(after)));
        const drawn = document.querySelector(panel)?.getBoundingClientRect();
        if (drawn) places.push(drawn.left / drawn.width);
      }
      return places;
    }, panel);
    // Seen on its way, and not only at its ends. A busy WebKit draws few frames.
    expect(places.filter((place) => place < -0.05 && place > -0.95).length, places.join(" ")).toBeGreaterThan(0);
    await page.waitForTimeout(300);
  }
});

test("panels slide away when they close, and leave nothing behind", async ({ page, address }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await sessionFor(page, address);
  await deal(page);
  const wide = page.viewportSize()!.width > 992;
  for (const [name, panel] of [["Setup", ".side"], ["Bluffs", ".tray section"], ["Characters", ".sheet"]]) {
    const button = page.locator(".bar, .trays, .sheets").getByRole("button", { name, exact: true });
    if ((await button.getAttribute("aria-expanded")) === "false") await button.click();
    if (name === "Characters") await button.click();
    await expect(page.locator(panel)).toHaveCount(1);
    await page.waitForTimeout(300);
    const copies = await button.evaluate(async (button: HTMLElement, panel) => {
      button.click();
      await new Promise((after) => requestAnimationFrame(() => setTimeout(after)));
      return document.querySelectorAll(`${panel}[inert][aria-hidden="true"]`).length;
    }, panel);
    expect(copies).toBe(wide ? 1 : 0);
    await expect(page.locator(panel)).toHaveCount(0);
    await expect(page.locator(".ghost")).toHaveCount(0);
  }
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

test("a closing list takes its tabs along without a jump", async ({ page, address }) => {
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await sessionFor(page, address);
  const tab = page.getByRole("group", { name: "Sheets" }).getByRole("button", { name: "Characters", exact: true });
  await tab.click();
  await tab.click();
  await expect(page.locator(".sheets.wide .sheet")).toBeVisible();
  await page.waitForTimeout(400);
  // Where it is drawn in every frame after the press that closes the list.
  const places = await tab.evaluate(async (tab: HTMLElement) => {
    const places = [tab.getBoundingClientRect().x];
    tab.click();
    const begun = performance.now();
    while (performance.now() - begun < 400) {
      await new Promise((after) => requestAnimationFrame(() => setTimeout(after)));
      places.push(tab.getBoundingClientRect().x);
    }
    return places;
  });
  await expect(page.locator(".sheet")).toHaveCount(0);
  const [first, last] = [places[0], places[places.length - 1]];
  for (const place of places) {
    expect(place).toBeGreaterThanOrEqual(Math.min(first, last) - 1.5);
    expect(place).toBeLessThanOrEqual(Math.max(first, last) + 1.5);
  }
});

test("the line below the circle slides along with a sheet", async ({ page, address }) => {
  test.skip(page.viewportSize()!.width <= 992, "On narrow screens nothing slides.");
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await sessionFor(page, address);
  await page.waitForTimeout(400);
  const closed = await page.locator(".standing").evaluate((line) => line.getBoundingClientRect().right);
  for (const _ of ["opens", "closes"]) {
    const ends = await page.evaluate(async () => {
      const end = () => document.querySelector(".standing")!.getBoundingClientRect().right;
      const ends = [end()];
      document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "c", bubbles: true, cancelable: true }));
      const begun = performance.now();
      while (performance.now() - begun < 500) {
        await new Promise((after) => requestAnimationFrame(() => setTimeout(after)));
        ends.push(end());
      }
      return ends;
    });
    const [first, last] = [ends[0], ends[ends.length - 1]];
    // A wide sheet is over the circle, so the line is where it is without one,
    // and closing it moves nothing.
    if (_ === "closes") {
      for (const end of ends) expect(Math.abs(end - closed)).toBeLessThan(1.5);
      break;
    }
    expect(Math.abs(last - first)).toBeGreaterThan(100);
    // It is seen on its way, and never beyond either end.
    expect(ends.filter((end) => Math.abs(end - first) > 10 && Math.abs(end - last) > 10).length).toBeGreaterThan(1);
    for (const end of ends) {
      expect(end).toBeGreaterThan(Math.min(first, last) - 1.5);
      expect(end).toBeLessThan(Math.max(first, last) + 1.5);
    }
    // The second press only widens it, over the circle.
    await page.keyboard.press("c");
    await page.waitForTimeout(600);
  }
});

test("the characters and their tabs stay together, however quickly C is pressed", async ({ page, address }) => {
  test.skip(page.viewportSize()!.width <= 992, "On narrow screens nothing slides.");
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await sessionFor(page, address);
  const frames = await page.evaluate(async () => {
    const left = (what: string) => document.querySelector(what)?.getBoundingClientRect().left;
    const frames: { rail: number; edge: number; list?: number }[] = [];
    const begun = performance.now();
    let pressed = 0;
    while (performance.now() - begun < 1000) {
      // Each comes while the one before is still on its way.
      if (pressed < 6 && performance.now() - begun >= pressed * 80) {
        pressed += 1;
        document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "c", bubbles: true, cancelable: true }));
      }
      await new Promise((after) => requestAnimationFrame(() => setTimeout(after)));
      const rail = document.querySelector(".rail")!.getBoundingClientRect();
      const list = left(".sheets:not(.ghost) > .sheet") ?? left(".sheets.ghost");
      frames.push({ rail: rail.left, edge: rail.right, list });
    }
    return frames;
  });
  const places = frames.map(({ rail }) => rail);
  const [least, most] = [Math.min(...places), Math.max(...places)];
  expect(most - least).toBeGreaterThan(100);
  for (const { edge, list } of frames) {
    // Reading one place after the other takes a moment, in which they move on.
    if (list !== undefined) expect(Math.abs(list - edge)).toBeLessThan(8);
  }
  // Every press turns it around at most once, so it never goes there and back.
  const steps = places.slice(1).map((place, at) => place - places[at]);
  const ways = steps.filter((step) => Math.abs(step) > 5).map(Math.sign);
  const turns = ways.filter((way, at) => at > 0 && way !== ways[at - 1]);
  expect(turns.length, places.map(Math.round).join(" ")).toBeLessThanOrEqual(3);
  await expect(page.locator(".sheet")).toHaveCount(0);
});

test("a large tray grows out of its name and pushes the others", async ({ page, address, guest }) => {
  test.skip(page.viewportSize()!.width <= 992, "On narrow screens nothing slides.");
  await page.emulateMedia({ reducedMotion: "no-preference" });
  const code = await sessionFor(page, address, ["Seat 1", "Bo", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"]);
  await sitDown(page, code, guest, ["Ada"], ["Seat 1"]);
  await deal(page);
  const tray = page.getByRole("group", { name: "This game" }).getByRole("button", { name: "Text", exact: true });
  await expect(page.locator(".tray")).toHaveCount(2);
  await page.waitForTimeout(400);
  for (const _ of ["opens", "closes"]) {
    // The edges of every card, and the middle of its name, in every frame.
    const frames = await tray.evaluate(async (tray: HTMLElement) => {
      const look = () =>
        [...document.querySelectorAll(".tray")].flatMap((tray) => {
          const card = tray.querySelector(".shape")!.getBoundingClientRect();
          const name = tray.querySelector("button")!.getBoundingClientRect();
          return [card.left, card.top, card.right, card.bottom, name.top + name.height / 2];
        });
      const frames = [look()];
      tray.click();
      const begun = performance.now();
      while (performance.now() - begun < 450) {
        await new Promise((after) => requestAnimationFrame(() => setTimeout(after)));
        frames.push(look());
      }
      return frames;
    });
    const [first, last] = [frames[0], frames[frames.length - 1]];
    const wide = (frame: number[]) => frame[7] - frame[5];
    expect(Math.abs(wide(last) - wide(first))).toBeGreaterThan(200);
    // The other one makes space.
    expect(Math.abs(last[1] - first[1])).toBeGreaterThan(20);
    for (const [what, end] of last.entries()) {
      const way = Math.sign(end - first[what]) || 1;
      let left = Math.abs(end - first[what]);
      // An edge can be the sum of two large movements, which WebKit reads a
      // moment apart, so the larger the movement, the more that can be.
      const slack = Math.max(12, left * 0.08);
      for (const frame of frames) {
        const now = (end - frame[what]) * way;
        expect(now).toBeLessThanOrEqual(left + slack);
        expect(now).toBeGreaterThanOrEqual(-slack);
        left = Math.min(left, now);
      }
    }
  }
  await expect(page.locator(".ghost")).toHaveCount(0);
});

test("day and night look different", async ({ page, address }) => {
  await sessionFor(page, address);
  const ground = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  const setup = await ground();
  await startNight(page);
  await expect(page.locator(".standing .moon")).toHaveCount(1);
  await expect.poll(ground).not.toBe(setup);
  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(page.locator(".moon")).toHaveCount(0);
  await expect.poll(ground).toBe(setup);
});
