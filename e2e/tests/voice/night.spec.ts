// The night, and private chats that nobody else notices: User Story 3 of
// specs/005-voice-and-video.
import { seat, startDay, startNight } from "../board";
import { expect, test } from "../support";
import { record, recorded } from "./recorder";
import { button, gather, hears, hearsNothingOf, me, openVoice, say, seesAt, seesNobodyAt, turn } from "./voices";

test("cameras go off at nightfall, and come back in the morning", async ({ page, address, guest }) => {
  const { players } = await gather(page, address, guest, ["Ann", "Ben"]);
  const [ann, ben] = players;
  await startDay(page);
  for (const one of [ann, ben]) await turn(one, "Camera", true);
  for (const one of [page, ben]) await seesAt(one, "Ann");

  await page.getByRole("button", { name: "Go to night" }).click();
  for (const one of [page, ben]) await seesNobodyAt(one, "Ann");
  await seesNobodyAt(ann, "Ben");

  // They still hear each other.
  await turn(ann, "Microphone", true);
  await say(ann, true);
  await hears(ben, ann);

  await page.getByRole("button", { name: "Go to day" }).click();
  for (const one of [page, ben]) await seesAt(one, "Ann");
});

test("a private chat at night has sound and pictures, and only those in it know", async ({ page, address, guest }) => {
  const { players } = await gather(page, address, guest, ["Ann", "Ben", "Cleo"]);
  const [ann, ben, cleo] = players;
  for (const one of [page, ann, ben, cleo]) {
    await turn(one, "Microphone", true);
    await turn(one, "Camera", true);
  }
  await startNight(page);
  // Ann mutes herself in the circle, and unmutes in the chat.
  await turn(ann, "Microphone", false);

  // Asking for a storyteller reaches only them.
  await (await openVoice(ann)).getByRole("button", { name: "Ask for a storyteller" }).click();
  await expect(page.getByText("Ann sent you a chat request.")).toBeVisible();
  await expect(ben.getByText("sent you a chat request")).toHaveCount(0);
  await page.getByRole("button", { name: "Talk", exact: true }).click();
  await expect(ann.getByText("You're talking with Robin in private.")).toBeVisible();
  await turn(ann, "Microphone", true);
  await say(ann, true);
  await say(page, true);
  await hears(page, ann);
  await hears(ann, page);
  await hearsNothingOf(ben, ann);
  await hearsNothingOf(ben, page);

  // Their cameras start switched off there.
  await seesNobodyAt(page, "Ann");
  await turn(ann, "Camera", true);
  await seesAt(page, "Ann");
  await seesNobodyAt(ben, "Ann");

  // Announcing the day would end it, so the storyteller is asked first.
  await page.getByRole("button", { name: "Go to day" }).click();
  const warning = page.getByRole("dialog");
  await expect(warning).toContainText("Ann would be cut off from a private chat with a storyteller.");
  await page.keyboard.press("Escape");

  // What Ann says on the way out stays there: she is muted again, as before.
  await ann.getByRole("button", { name: "Back to the circle" }).click();
  await expect(ann.getByText("You're back in the circle, with your microphone off.")).toBeVisible();
  await expect(button(ann, "Microphone")).toHaveAttribute("aria-pressed", "false");
  await hearsNothingOf(ben, ann);
  await turn(ann, "Microphone", true);
  await hears(ben, ann);
});

test("nothing that others receive at night says who is talking in private", async ({ page, address, guest }) => {
  const watcher = await guest("Ben");
  await record(watcher);
  // The watcher comes in with the recorder on.
  const come = async (name: string) => (name === "Ben" ? watcher : guest(name));
  const { players } = await gather(page, address, come, ["Ann", "Ben", "Cleo"]);
  const [ann, ben] = players;
  for (const one of [page, ...players]) await turn(one, "Microphone", true);
  await startNight(page);
  const who = { ann: await me(ann), robin: await me(page) };
  // The end of the day's sound may take a moment to get through.
  const settled = async () => {
    const { frames } = await recorded(ben);
    const last = frames.filter((frame) => frame.at > Date.now() - 2500);
    return [who.ann, who.robin].every((one) => {
      const sizes = last.filter((frame) => frame.who === one).map((frame) => frame.size);
      return sizes.length > 0 && new Set(sizes).size <= 2;
    });
  };
  await expect.poll(settled, { timeout: 15_000 }).toBe(true);

  const before = Date.now();
  await page.waitForTimeout(5000);
  const during = Date.now();
  await seat(page, "Ann").click();
  await page.getByRole("button", { name: "Ask to talk in private" }).click();
  await ann.getByRole("button", { name: "Talk", exact: true }).click();
  for (const one of [page, ann]) await turn(one, "Camera", true);
  await say(ann, true);
  await say(page, true);
  await hears(page, ann);
  await hears(ann, page);
  await seesAt(page, "Ann");
  await page.waitForTimeout(4000);
  // Both were speaking to all before, so they are again, but quiet for now.
  await say(ann, false);
  await say(page, false);
  await ann.getByRole("button", { name: "Back to the circle" }).click();
  await expect(ann.getByText("You're back in the circle, with your microphone on.")).toBeVisible();
  await page.waitForTimeout(4000);
  const after = Date.now();

  const { signals, frames, lots } = await recorded(ben);
  const in_ = <T extends { at: number }>(all: T[], from: number, to: number) => all.filter((one) => one.at >= from && one.at < to);
  expect(in_(lots, during, after).map((one) => one.body).filter((body) => !body.includes("pong"))).toEqual([]);
  const kinds = new Set(in_(signals, during, after).map((one) => one.kind));
  for (const usual of ["pong", "pongResp", "refreshToken"] as const) kinds.delete(usual);
  expect([...kinds]).toEqual([]);
  for (const one of [who.ann, who.robin]) {
    const of = (from: number, to: number) => in_(frames, from, to).filter((frame) => frame.who === one);
    const look = (all: typeof frames) => [...new Set(all.map(({ kind, size, level }) => `${kind} ${size} ${level}`))].sort();
    const quiet = of(before, during);
    const talking = of(during, after);
    // Silence has a small packet and a smaller one, over and over.
    expect(look(quiet).length).toBeLessThanOrEqual(2);
    expect(look(talking)).toEqual(look(quiet));
    // As many of them, too.
    const rate = (all: typeof frames, span: number) => (all.length / span) * 1000;
    expect(Math.abs(rate(talking, after - during) - rate(quiet, during - before))).toBeLessThan(3);
  }

  // The recording would have shown it: here is someone who talks to all, and
  // someone who goes elsewhere.
  const loud = Date.now();
  await turn(ann, "Microphone", true);
  await say(ann, true);
  await hears(ben, ann);
  const speaking = in_((await recorded(ben)).frames, loud, Date.now()).filter((frame) => frame.who === who.ann);
  expect(new Set(speaking.map((frame) => frame.size)).size).toBeGreaterThan(3);
  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(seat(ben, "Ann")).toBeVisible();
  const moving = Date.now();
  await (await openVoice(ann)).getByRole("button", { name: "Go there: The mill" }).click();
  await expect((await openVoice(ben)).locator(".places li").filter({ hasText: "The mill" })).toContainText("Ann");
  await expect.poll(async () => in_((await recorded(ben)).signals, moving, Date.now()).map((one) => one.kind)).toContain("update");
});

test("the rooms say they are closed at night, and keep their places when day comes", async ({ page, address, guest }) => {
  const { players } = await gather(page, address, guest, ["Ann"]);
  await startNight(page);
  const tray = await openVoice(page);
  await expect(tray.getByText("The rooms are closed at night.")).toBeVisible();
  // A player has the button instead.
  const theirs = await openVoice(players[0]);
  await expect(theirs.getByRole("button", { name: "Ask for a storyteller" })).toBeVisible();
  await expect(theirs.getByText("The rooms are closed at night")).toHaveCount(0);

  // The page notes where the card and its first room are in every frame while
  // day comes. Asking from here would be too late on a slow computer.
  await page.emulateMedia({ reducedMotion: "no-preference" });
  await page.evaluate(() => {
    type Frame = { card: number; height: number; first: number | null };
    const frames: Frame[] = [];
    Object.assign(window, { frames });
    const until = performance.now() + 3000;
    const note = () => {
      const card = document.querySelector('[data-tray="Rooms"] .shape')?.getBoundingClientRect();
      const first = document.querySelector('[data-tray="Rooms"] .places li')?.getBoundingClientRect();
      if (card) frames.push({ card: card.top, height: card.height, first: first?.top ?? null });
      if (performance.now() < until) requestAnimationFrame(note);
    };
    requestAnimationFrame(note);
  });
  await page.getByRole("button", { name: "Go to day" }).click();
  await expect(tray.locator(".places li").first()).toBeVisible();
  await page.waitForTimeout(3000);
  const frames: { card: number; height: number; first: number | null }[] = await page.evaluate(
    () => (window as unknown as { frames: [] }).frames,
  );
  const shown = frames.filter((frame) => frame.first !== null);
  const grown = Math.max(...shown.map((frame) => frame.height));
  // It grew while the rooms were shown, and its first room was in it all the way.
  expect(shown.some((frame) => frame.height < grown - 10)).toBe(true);
  for (const frame of shown) expect(frame.first!).toBeGreaterThanOrEqual(frame.card - 0.5);
  await expect(tray.getByText("The rooms are closed at night.")).toHaveCount(0);
});
