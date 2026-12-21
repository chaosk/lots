// Trays beside the circle can be dragged out, moved, resized and put back, and
// the browser remembers where.
import type { Locator } from "@playwright/test";
import { deal, EIGHT, popover, seat, sessionFor, sitDown, startNight } from "./board";
import { expect, expectAccessible, test } from "./support";

test("a tray is dragged out, moved, resized, remembered, and put back", async ({ page, address, guest }) => {
  test.skip(page.viewportSize()!.width <= 992, "On narrow screens nothing floats.");
  // Text is there once someone else is.
  const code = await sessionFor(page, address);
  await sitDown(page, code, guest, ["Ada"], EIGHT);
  const label = page.getByRole("group", { name: "This game" }).getByRole("button", { name: /^Text/ });
  const from = (await label.boundingBox())!;
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(from.x + 200, from.y + 40, { steps: 8 });
  await page.mouse.move(from.x + 400, from.y + 60, { steps: 8 });
  await page.mouse.up();

  const window = page.locator(".floating");
  await expect(window).toBeVisible();
  await expect(window.getByRole("region", { name: "Text" })).toBeVisible();
  await expect(page.getByRole("group", { name: "This game" }).getByRole("button", { name: /^Text/ })).toHaveCount(0);
  const moved = (await window.boundingBox())!;
  expect(moved.x).toBeGreaterThan(from.x + 300);
  // Taken out shut, it still has room to write in.
  await fits(window);

  // Its corner makes it larger.
  const corner = (await window.locator(".resize").boundingBox())!;
  await page.mouse.move(corner.x + 5, corner.y + 5);
  await page.mouse.down();
  await page.mouse.move(corner.x + 105, corner.y + 85, { steps: 8 });
  await page.mouse.up();
  const larger = (await window.boundingBox())!;
  expect(larger.width).toBeGreaterThan(moved.width + 80);
  expect(larger.height).toBeGreaterThan(moved.height + 60);

  // Pressing its name without dragging closes and opens it.
  await window.getByRole("button", { name: "Text", exact: true }).click();
  await expect(window.getByRole("region", { name: "Text" })).toHaveCount(0);
  await window.getByRole("button", { name: "Text", exact: true }).click();
  await expect(window.getByRole("region", { name: "Text" })).toBeVisible();
  await expectAccessible(page);

  await page.reload();
  await expect(window).toBeVisible();
  const again = (await window.boundingBox())!;
  expect(Math.abs(again.x - larger.x)).toBeLessThan(2);
  expect(Math.abs(again.width - larger.width)).toBeLessThan(2);

  // However small it is made.
  const end = (await window.locator(".resize").boundingBox())!;
  await page.mouse.move(end.x + 5, end.y + 5);
  await page.mouse.down();
  await page.mouse.move(end.x - 600, end.y - 600, { steps: 8 });
  await page.mouse.up();
  await fits(window);

  await window.getByRole("button", { name: "Put Text back" }).click();
  await expect(window).toHaveCount(0);
  await expect(page.getByRole("group", { name: "This game" }).getByRole("button", { name: /^Text/ })).toBeVisible();
});

test("a seat's popover opens over a window that was dragged out", async ({ page, address, guest }) => {
  test.skip(page.viewportSize()!.width <= 992, "On narrow screens nothing floats.");
  const code = await sessionFor(page, address);
  await sitDown(page, code, guest, ["Ada"], EIGHT);
  await startNight(page);
  const drag = async (from: { x: number; y: number }, to: { x: number; y: number }) => {
    await page.mouse.move(from.x, from.y);
    await page.mouse.down();
    await page.mouse.move((from.x + to.x) / 2, (from.y + to.y) / 2, { steps: 8 });
    await page.mouse.move(to.x, to.y, { steps: 8 });
    await page.mouse.up();
  };
  const label = page.getByRole("group", { name: "This game" }).getByRole("button", { name: /^Text/ });
  const from = (await label.boundingBox())!;
  await drag({ x: from.x + from.width / 2, y: from.y + from.height / 2 }, { x: from.x + 300, y: from.y + 40 });
  const window = page.locator(".floating");
  await expect(window).toBeVisible();

  // Where Bo's popover opens.
  const open = async () => {
    await seat(page, "Bo").focus();
    await page.keyboard.press("Enter");
    await expect(popover(page, "Bo")).toBeVisible();
    return (await popover(page, "Bo").boundingBox())!;
  };
  const box = await open();
  await page.keyboard.press("Escape");
  await expect(popover(page, "Bo")).toBeHidden();
  // The window goes over that place.
  const header = (await window.locator("header").boundingBox())!;
  const start = { x: header.x + 30, y: header.y + header.height / 2 };
  await drag(start, { x: box.x + 30 + 20, y: box.y + header.height / 2 + 20 });
  const floating = (await window.boundingBox())!;
  expect(Math.abs(floating.x - (box.x + 20))).toBeLessThan(30);

  await open();
  const [x, y] = [box.x + 40, box.y + 40];
  const onTop = await page.evaluate(([x, y]) => !!document.elementFromPoint(x, y)?.closest(".popover"), [x, y]);
  expect(onTop).toBe(true);
});

test("a bluff is chosen from a tray that was dragged out", async ({ page, address }) => {
  test.skip(page.viewportSize()!.width <= 992, "On narrow screens nothing floats.");
  await sessionFor(page, address);
  await deal(page);
  const label = page.getByRole("group", { name: "This game" }).getByRole("button", { name: "Bluffs", exact: true });
  const from = (await label.boundingBox())!;
  await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
  await page.mouse.down();
  await page.mouse.move(from.x + 200, from.y + 40, { steps: 8 });
  await page.mouse.move(from.x + 400, from.y + 60, { steps: 8 });
  await page.mouse.up();
  const window = page.locator(".floating");
  await expect(window.getByRole("region", { name: "Bluffs" })).toBeVisible();

  // Pressing a place there opens the choice, which stays open.
  await window.getByRole("button", { name: "Choose a bluff" }).first().click();
  const picker = page.getByRole("region", { name: "Select a bluff" });
  await expect(picker).toBeVisible();
  await page.waitForTimeout(500);
  await expect(picker).toBeVisible();
  await picker.getByRole("button", { name: "Signaller" }).click();
  await expect(window.getByRole("listitem")).toHaveText(["Signaller"]);
});

/** The line to write in and its button are both whole, inside the window. */
async function fits(window: Locator) {
  const box = (await window.boundingBox())!;
  const field = (await window.getByRole("textbox", { name: "Message" }).boundingBox())!;
  const send = (await window.getByRole("button", { name: "Send" }).boundingBox())!;
  expect(field.width).toBeGreaterThan(80);
  expect(send.x).toBeGreaterThan(field.x + field.width);
  expect(send.x + send.width).toBeLessThanOrEqual(box.x + box.width);
  expect(send.y + send.height).toBeLessThanOrEqual(box.y + box.height);
}
