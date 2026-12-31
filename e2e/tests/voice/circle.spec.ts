// Talking and seeing each other in the main circle: User Story 1 of
// specs/005-voice-and-video.
import { seat, sessionFor, sitDown, startDay, EIGHT } from "../board";
import { expect, expectAccessible, test } from "../support";
import { button, gather, hears, hearsNothingOf, openVoice, personIn, ready, say, seesAt, seesNobodyAt, turn, watch } from "./voices";

test("people in the circle hear and see each other once they want to", async ({ page, address, guest }) => {
  const { code, players } = await gather(page, address, guest, ["Ann", "Ben"]);
  const [ann, ben] = players;
  const wes = await guest("Wes");
  await watch(wes, code);

  // Nothing is on when they come in, and there is a place for everyone's picture.
  for (const one of [page, ann, wes]) await expect(one.locator(".seat .cam")).toHaveCount(EIGHT.length);
  for (const one of [page, ann, ben]) {
    await expect(button(one, "Microphone")).toHaveAttribute("aria-pressed", "false");
    await expect(button(one, "Camera")).toHaveAttribute("aria-pressed", "false");
  }
  await expect(button(wes, "Microphone")).toHaveCount(0);

  await turn(ann, "Microphone", true);
  await say(ann, true);
  for (const one of [page, ben, wes]) await hears(one, ann);
  await expect(page.locator(".seat.speaking")).toHaveCount(1);
  await expect(page.locator(".seat.speaking").locator("[data-seat]")).toHaveAttribute("aria-label", /^Ann/);
  const glow = () => page.locator(".seat.speaking").evaluate((seat: HTMLElement) => Number(seat.style.getPropertyValue("--loud")));
  await expect.poll(glow).toBeGreaterThan(0.8);
  await say(ann, true, 0.03);
  await expect.poll(glow).toBeLessThan(0.7);
  expect(await glow()).toBeGreaterThan(0.2);
  await say(ann, false);
  await expect(page.locator(".seat.speaking")).toHaveCount(0);

  // Off is off, whatever they say.
  await turn(ann, "Microphone", false);
  await say(ann, true);
  await hearsNothingOf(page, ann);
  await turn(ann, "Microphone", true);
  await hears(page, ann);

  // Ben turns Ann down, which nobody else notices.
  await (await personIn(ben, "Ann")).getByRole("slider", { name: "How loud Ann is for you" }).fill("0");
  await ben.keyboard.press("Escape");
  await hearsNothingOf(ben, ann);
  await hears(page, ann);

  await turn(ann, "Camera", true);
  await turn(page, "Camera", true);
  for (const one of [page, ben, wes]) await seesAt(one, "Ann");
  await expect(wes.locator(".tellers video")).toHaveCount(1);
  await seesNobodyAt(page, "Ben");
  await turn(ann, "Camera", false);
  for (const one of [page, ben, wes]) await seesNobodyAt(one, "Ann");
});

test("with push to talk, the microphone is on only while it is held", async ({ page, address, guest }) => {
  const { players } = await gather(page, address, guest, ["Ann"]);
  const [ann] = players;
  await ann.getByRole("button", { name: "Settings" }).click();
  const settings = ann.getByRole("dialog", { name: "Settings" });
  await settings.getByRole("tab", { name: "Audio/Video" }).click();
  await settings.getByLabel("Push to talk").check();
  // The call back is one of the sounds, with its own volume.
  await expect(settings.getByRole("slider", { name: /^Everyone called back/ })).toBeVisible();
  await ann.keyboard.press("Escape");
  await expect(settings).toBeHidden();
  await say(ann, true);

  // The button, held down and let go.
  const microphone = button(ann, "Microphone");
  await expect(microphone).toHaveAttribute("title", "Hold to talk");
  await microphone.hover();
  await ann.mouse.down();
  await expect(microphone).toHaveAttribute("aria-pressed", "true");
  await hears(page, ann);
  await ann.mouse.up();
  await expect(microphone).toHaveAttribute("aria-pressed", "false");
  await hearsNothingOf(page, ann);
  // A click alone leaves it off.
  await microphone.click();
  await expect(microphone).toHaveAttribute("aria-pressed", "false");

  // Its key, held down and let go.
  await ann.locator("main").click({ position: { x: 5, y: 5 } });
  await ann.keyboard.down(".");
  await expect(microphone).toHaveAttribute("aria-pressed", "true");
  await hears(page, ann);
  await ann.keyboard.up(".");
  await expect(microphone).toHaveAttribute("aria-pressed", "false");
  await hearsNothingOf(page, ann);

  // It stays off after a reload, and without push to talk the key turns it on.
  await ann.reload();
  await expect(microphone).toHaveAttribute("aria-pressed", "false");
  await ann.getByRole("button", { name: "Settings" }).click();
  await settings.getByRole("tab", { name: "Audio/Video" }).click();
  await expect(settings.getByLabel("Push to talk")).toBeChecked();
  await settings.getByLabel("Push to talk").uncheck();
  await ann.keyboard.press("Escape");
  await ann.keyboard.press(".");
  await expect(microphone).toHaveAttribute("aria-pressed", "true");
});

test("a microphone and camera are tried before anyone hears or sees them", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, EIGHT);
  const [ann] = await sitDown(page, code, guest, ["Ann"], EIGHT);
  await ready(page);
  await ready(ann, false);

  await button(ann, "Microphone").click();
  const check = ann.getByRole("dialog", { name: "Microphone and camera" });
  await expect(check.getByText("Your microphone is off: nobody hears you.")).toBeVisible();
  const level = () => check.locator(".loud span").evaluate((bar) => bar.getBoundingClientRect().width);
  await expect.poll(() => ann.evaluate(() => "say" in window)).toBe(true);
  const quiet = await level();
  await say(ann, true);
  await expect.poll(level).toBeGreaterThan(quiet + 50);
  await hearsNothingOf(page, ann);
  await expectAccessible(ann);
  await check.getByRole("button", { name: "Turn my microphone on" }).click();
  await hears(page, ann);

  // The camera likewise. Leaving it off leaves it off.
  await button(ann, "Camera").click();
  await expect(check.getByText("Your camera is off: nobody sees you.")).toBeVisible();
  await expect.poll(() => check.locator("video").evaluate((video: HTMLVideoElement) => video.videoWidth)).toBeGreaterThan(0);
  await check.getByRole("button", { name: "Leave it off" }).click();
  await expect(button(ann, "Camera")).toHaveAttribute("aria-pressed", "false");
  await button(ann, "Camera").click();
  await check.getByRole("button", { name: "Turn my camera on" }).click();
  await seesAt(page, "Ann");

  // Next time here, they are on as they were, and come on again at once.
  await ann.reload();
  for (const what of ["Microphone", "Camera"] as const) await expect(button(ann, what)).toHaveAttribute("aria-pressed", "true");
  await expect.poll(() => ann.evaluate(() => "say" in window)).toBe(true);
  await say(ann, true);
  await hears(page, ann);
  await seesAt(page, "Ann");
  await button(ann, "Microphone").click();
  await expect(button(ann, "Microphone")).toHaveAttribute("aria-pressed", "false");
  await button(ann, "Microphone").click();
  await expect(button(ann, "Microphone")).toHaveAttribute("aria-pressed", "true");
  await expect(check).toBeHidden();
  // Off is remembered too.
  await turn(ann, "Camera", false);
  await ann.reload();
  await expect(button(ann, "Camera")).toHaveAttribute("aria-pressed", "false");
  await expect(button(ann, "Microphone")).toHaveAttribute("aria-pressed", "true");
});

test("without a microphone they still listen and play", async ({ page, address, guest }) => {
  const { players } = await gather(page, address, guest, ["Ann"]);
  const [ann] = players;
  await ann.evaluate(() => void Object.assign(window, { refused: true }));
  await button(ann, "Microphone").click();
  await expect(ann.getByText("Your browser doesn't let LOTS use the microphone.")).toBeVisible();
  await expect(button(ann, "Microphone")).toHaveAttribute("aria-pressed", "false");
  await turn(page, "Microphone", true);
  await say(page, true);
  await hears(ann, page);
  await ann.keyboard.press("Space");
  await expect(seat(page, "Ann")).toHaveAttribute("aria-label", /hand up/);
});

test("the sound is on the page they used last", async ({ page, address, guest }) => {
  const { code, players } = await gather(page, address, guest, ["Ann"]);
  const [ann] = players;
  await turn(page, "Microphone", true);
  await say(page, true);
  await hears(ann, page);

  const second = await ann.context().newPage();
  await second.goto(`/sessions/${code}`);
  await expect(second.locator("[data-seat]").first()).toBeVisible();
  await second.locator("main").click({ position: { x: 5, y: 5 } });
  await hears(second, page);
  await hearsNothingOf(ann, page);
  await ann.getByRole("button", { name: "Use it here" }).click();
  await hears(ann, page);
  await hearsNothingOf(second, page);
  await expect(second.getByText("You have the sound on another page.")).toBeVisible();
});

test("everything about voice passes accessibility checks", async ({ page, address, guest }) => {
  const { players } = await gather(page, address, guest, ["Ann", "Ben"]);
  for (const one of [page, ...players]) {
    await turn(one, "Microphone", true);
    await turn(one, "Camera", true);
  }
  await startDay(page);
  for (const one of [page, players[0]]) {
    await openVoice(one);
    await seesAt(one, "Ben");
    await expectAccessible(one);
  }
  await page.setViewportSize({ width: 375, height: 740 });
  await expectAccessible(page);
});

test("whoever can't hear yet is marked so for the others, until they let the sound in", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, EIGHT);
  const [ann, ben] = await sitDown(page, code, guest, ["Ann", "Ben"], EIGHT);
  // Ann's browser plays nothing until she lets it.
  await ann.addInitScript(() => {
    const play = HTMLMediaElement.prototype.play;
    HTMLMediaElement.prototype.play = function () {
      if ("allowed" in window) return play.call(this);
      return Promise.reject(new DOMException("held back", "NotAllowedError"));
    };
  });
  await Promise.all([page, ann, ben].map((one) => ready(one)));
  await startDay(page);
  for (const one of [ann, ben]) await turn(one, "Microphone", true);
  await expect(ann.getByText("Your browser is holding back the sound.")).toBeVisible();
  const mark = (one: typeof page) => seat(one, "Ann").getByRole("img", { name: /Can't hear anyone yet/ });
  for (const one of [ann, ben, page]) await expect(mark(one)).toHaveCount(1);
  await expect(seat(ben, "Ben").getByRole("img", { name: /Can't hear/ })).toHaveCount(0);

  await ann.evaluate(() => Object.assign(window, { allowed: true }));
  await ann.getByRole("button", { name: "Hear the others" }).click();
  await expect(ann.getByText("Your browser is holding back the sound.")).toHaveCount(0);
  for (const one of [ann, ben, page]) await expect(mark(one)).toHaveCount(0);
});
