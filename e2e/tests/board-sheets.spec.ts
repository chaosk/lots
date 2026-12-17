import { deal, goOn, sessionFor, seat, startNight } from "./board";
import { expect, test } from "./support";

test("C shows the characters on the script, then their text, then hides them", async ({ page, address }) => {
  await sessionFor(page, address);
  const sheet = page.getByRole("region", { name: "Characters", exact: true });
  await expect(sheet).toHaveCount(0);
  await page.keyboard.press("c");
  // Its tab says what it is.
  await expect(sheet.getByRole("heading").first()).toHaveText("Crew");
  await expect(sheet.getByRole("listitem").filter({ hasText: "Lampkeeper" })).toBeVisible();
  await expect(sheet.getByRole("paragraph")).toHaveCount(0);
  await page.keyboard.press("c");
  await expect(sheet.getByRole("paragraph").first()).toBeVisible();
  await page.keyboard.press("c");
  await expect(sheet).toHaveCount(0);

  // The same without a keyboard.
  const tab = page.getByRole("group", { name: "Sheets" }).getByRole("button", { name: "Characters" });
  await tab.click();
  await expect(tab).toHaveAttribute("aria-expanded", "true");
  await sheet.getByText("Lampkeeper").click();
  await expect(sheet.getByRole("paragraph").first()).toBeVisible();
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
  // There is nothing to tick off before the night.
  await expect(first.getByRole("checkbox")).toHaveCount(0);

  await page.getByRole("button", { name: "Go to night" }).click();
  await expect(page.locator(".standing")).toContainText("Night 1");
  // It opens with names only, so the second press closes it.
  await tabs.getByRole("button", { name: "First night" }).click();
  await tabs.getByRole("button", { name: "First night" }).click();
  await expect(first).toHaveCount(0);
  await page.keyboard.press("o");
  await expect(first.getByRole("checkbox", { name: "Fogsinger" })).toBeVisible();

  // Looking something up doesn't lose it for the next night.
  await page.keyboard.press("c");
  await expect(first).toHaveCount(0);
  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(page.getByRole("region", { name: "Characters", exact: true })).toBeVisible();
  await goOn(page, "Night 2");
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

  await startNight(page);
  await expect(first).toBeVisible();
  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(first).toHaveCount(0);
  await page.keyboard.press("o");
  await page.keyboard.press("o");
  await expect(other.getByRole("paragraph").first()).toBeVisible();
  // A night begins with names only, whatever was open before.
  await goOn(page, "Night 2");
  await expect(other.getByRole("checkbox").first()).toBeVisible();
  await expect(other.getByRole("paragraph")).toHaveCount(0);
});

test("the corner shows how the game stands", async ({ page, address }) => {
  await sessionFor(page, address);
  const alive = page.getByRole("button", { name: "8 of 8 players alive" });
  const usual = page.getByRole("tooltip");
  await expect(usual).toHaveCount(0);
  await expect(page.locator(".standing")).not.toContainText("since");
  await alive.focus();
  await expect(usual).toContainText("Usual characters for 8 players");
  await expect(usual).toContainText(/\d \/ \d/);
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
      await new Promise(requestAnimationFrame);
      return document.querySelectorAll(`${panel}.ghost[inert][aria-hidden="true"]`).length;
    }, panel);
    expect(copies).toBe(wide ? 1 : 0);
    await expect(page.locator(panel)).toHaveCount(0);
    await expect(page.locator(".shut")).toHaveCount(0);
  }
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
});

test("day and night look different", async ({ page, address }) => {
  await sessionFor(page, address);
  const ground = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  const setup = await ground();
  await startNight(page);
  await expect(page.locator(".middle .sky, .standing .sky")).toHaveCount(2);
  await expect.poll(ground).not.toBe(setup);
  const night = await ground();
  await page.getByRole("button", { name: "Go to day" }).click();
  await expect.poll(ground).not.toBe(night);
  expect(await ground()).not.toBe(setup);
});
