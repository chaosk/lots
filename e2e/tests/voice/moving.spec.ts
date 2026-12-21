// Splitting off by day, and following: User Stories 2 and 6 of
// specs/005-voice-and-video.
import { nominate, startDay } from "../board";
import { expect, tabTo, test } from "../support";
import { ask, back, button, gather, go, hears, hearsNothingOf, openVoice, personIn, ready, say, turn, watch } from "./voices";

test("a location and a private chat at once, and nobody hears the other", async ({ page, address, guest }) => {
  const { players } = await gather(page, address, guest, ["Ann", "Ben", "Cleo", "Dan"]);
  const [ann, ben, cleo, dan] = players;
  await startDay(page);
  for (const one of [page, ...players]) {
    await turn(one, "Microphone", true);
    await say(one, true);
  }

  // Anyone goes to a location without asking.
  for (const one of [cleo, dan]) await go(one, "Go there: The mill");
  await hears(cleo, dan);
  await hears(dan, cleo);

  // A private chat needs a yes.
  await ask(ann, "Ben");
  await expect(ann.getByText("Waiting for Ben to answer.")).toBeVisible();
  await expect(ben.getByText("Ann sent you a chat request.")).toBeVisible();
  await ben.getByRole("button", { name: "Not now" }).click();
  await expect(ann.getByText("They can't talk right now.")).toBeVisible();
  await ask(ann, "Ben");
  await ben.getByRole("button", { name: "Talk", exact: true }).click();
  await hears(ann, ben);
  await hears(ben, ann);

  for (const one of [cleo, dan, page]) for (const other of [ann, ben]) await hearsNothingOf(one, other);
  for (const one of [ann, ben, page]) for (const other of [cleo, dan]) await hearsNothingOf(one, other);

  // Everyone sees who is where.
  const places = (await openVoice(page)).locator(".places li");
  await expect(places.filter({ hasText: "The mill" })).toContainText("Cleo and Dan");
  await expect(places.filter({ hasText: "Private chat" })).toContainText("Ann and Ben");

  // Cleo asks to join, and either of them lets her in.
  await go(cleo, "Ask to join: Private chat");
  await ben.getByRole("button", { name: "Let them in" }).click();
  await hears(cleo, ann);
  await hearsNothingOf(dan, cleo);

  // A nomination brings everyone back, but they may step out again.
  await nominate(page, "Eli", "Fen");
  for (const one of [ann, dan, page]) await hears(one, cleo);
  const tray = await openVoice(dan);
  await expect(tray.locator(".places li", { hasText: "Private chat" })).toHaveCount(0);
  await expect(tray.getByRole("button", { name: "Go there: The mill" })).toBeEnabled();
  await go(cleo, "Go there: The mill");
  await hearsNothingOf(page, cleo);

  // The icon at the top of the tray takes her back, and only while she is away.
  const icon = { name: "Back to the circle", exact: true };
  await (await openVoice(cleo)).getByRole("button", icon).click();
  await hears(page, cleo);
  await expect((await openVoice(cleo)).getByRole("button", icon)).toHaveCount(0);
});

test("a spectator follows a player, and shows only as an eye", async ({ page, address, guest }) => {
  const { code, players } = await gather(page, address, guest, ["Ann", "Ben"]);
  const [ann, ben] = players;
  const wes = await guest("Wes");
  await watch(wes, code);
  await startDay(page);
  for (const one of [page, ann, ben]) {
    await turn(one, "Microphone", true);
    await say(one, true);
  }
  await hears(wes, ann);
  await (await personIn(wes, "Ann")).getByRole("button", { name: "Follow" }).click();
  await wes.keyboard.press("Escape");

  await go(ann, "Go there: The orchard");
  await hears(wes, ann);
  await hearsNothingOf(wes, ben);
  const orchard = (await openVoice(ann)).locator(".places li", { hasText: "The orchard" });
  await expect(orchard.getByRole("img", { name: "Spectators are listening" })).toBeVisible();
  await expect(orchard).not.toContainText("Wes");

  await ask(ann, "Ben");
  await ben.getByRole("button", { name: "Talk", exact: true }).click();
  await hears(wes, ben);

  // Going elsewhere stops it.
  await back(wes);
  await hears(wes, page);
  await expect((await personIn(wes, "Ann")).getByRole("button", { name: "Follow", exact: true })).toBeVisible();
  await wes.keyboard.press("Escape");
  await expect(wes.getByText("You're no longer following anyone.")).toHaveCount(0);
});

test("voice works with a keyboard alone", async ({ page, address, guest }) => {
  const { players } = await gather(page, address, guest, ["Ann", "Ben"]);
  const [ann, ben] = players;
  await startDay(page);
  for (const one of [ann, ben]) {
    await one.keyboard.press(".");
    await expect(button(one, "Microphone")).toHaveAttribute("aria-pressed", "true");
    await one.keyboard.press(",");
    await expect(button(one, "Camera")).toHaveAttribute("aria-pressed", "true");
    await say(one, true);
  }
  await hears(ann, ben);

  await ann.keyboard.press("Enter");
  await tabTo(ann, "button", "Voice chat with Ben");
  await ann.keyboard.press("Enter");
  await tabTo(ben, "button", "Talk");
  await ben.keyboard.press("Enter");
  await hears(ben, ann);
  await hearsNothingOf(page, ann);

  await tabTo(ann, "button", "Rooms");
  await ann.keyboard.press("Enter");
  await tabTo(ann, "button", "Go there: The harbour");
  await ann.keyboard.press("Enter");
  await expect((await openVoice(page)).locator(".places li", { hasText: "The harbour" })).toContainText("Ann");
  await hearsNothingOf(ben, ann);
  await ann.keyboard.press(".");
  await expect(button(ann, "Microphone")).toHaveAttribute("aria-pressed", "false");
  await ann.keyboard.press(",");
  await expect(button(ann, "Camera")).toHaveAttribute("aria-pressed", "false");

  // At night there is no camera to turn on in the circle.
  await page.getByRole("button", { name: "Go to night" }).click();
  await expect(button(ann, "Camera")).toBeDisabled();
  await ann.keyboard.press(",");
  await expect(button(ann, "Camera")).toHaveAttribute("aria-pressed", "false");
});

test("someone who loses the connection in a chat shows in the circle, and only a quick return brings them back", async ({
  page,
  address,
  guest,
}) => {
  const { players } = await gather(page, address, guest, ["Ann", "Ben"]);
  const [ann, ben] = players;
  await startDay(page);
  await ask(ann, "Ben");
  await ben.getByRole("button", { name: "Talk", exact: true }).click();
  const chat = (await openVoice(page)).locator(".places li", { hasText: "Private chat" });
  await expect(chat).toContainText("Ann and Ben");
  const icon = { name: "Back to the circle", exact: true };

  // A reload is quick enough to come back to the chat.
  await ann.reload();
  await expect(button(ann, "Microphone")).toBeEnabled();
  await expect((await openVoice(ann)).getByRole("button", icon)).toBeVisible();
  await expect(chat).toContainText("Ann and Ben");

  // Gone, Ann shows in the circle at once. Away for longer, she stays there.
  const where = ann.url();
  const context = ann.context();
  await ann.close();
  await expect(chat).not.toContainText("Ann");
  await expect(chat).toContainText("Ben");
  await page.waitForTimeout(11_000);
  const again = await context.newPage();
  await again.goto(where);
  await ready(again);
  await expect((await openVoice(again)).locator(".places li", { hasText: "Private chat" })).toBeVisible();
  await expect((await openVoice(again)).getByRole("button", icon)).toHaveCount(0);
  await expect(chat).not.toContainText("Ann");
});
