// What storytellers can do about voice: User Story 4 of specs/005-voice-and-video.
import { startDay } from "../board";
import { expect, test } from "../support";
import { button, gather, go, hears, hearsNothingOf, openVoice, say, turn, watch } from "./voices";

test("a storyteller visits, calls everyone back, and turns a microphone off", async ({ page, address, guest }) => {
  const { players } = await gather(page, address, guest, ["Ann", "Ben", "Cleo"]);
  const [ann, ben, cleo] = players;
  await startDay(page);
  for (const one of [ann, ben]) {
    await turn(one, "Microphone", true);
    await say(one, true);
    await go(one, "Go there: The mill");
  }
  await hears(ann, ben);
  await hearsNothingOf(page, ann);

  // They see that the storyteller came.
  await go(page, "Go there: The mill");
  await hears(page, ann);
  const mill = (await openVoice(ann)).locator(".places li", { hasText: "The mill" });
  await expect(mill).toContainText("Robin");

  // Being called back moves nobody by itself.
  await page.getByRole("button", { name: "Call everyone back" }).click();
  await expect(cleo.getByText("The storyteller calls everyone back.")).toBeVisible();
  await expect(cleo.getByRole("button", { name: "Go back", exact: true })).toHaveCount(0);
  await expect(ben.getByText("The storyteller calls everyone back.")).toBeVisible();
  await ann.getByRole("button", { name: "Go back", exact: true }).click();
  await hears(cleo, ann);
  await hears(page, ben);

});

test("whoever gives up their seat is no longer heard", async ({ page, address, guest }) => {
  const { code, players } = await gather(page, address, guest, ["Ann", "Ben"]);
  const [ann, ben] = players;
  const wes = await guest("Wes");
  await watch(wes, code);
  await turn(ann, "Microphone", true);
  await say(ann, true);
  await hears(ben, ann);
  await ann.getByRole("button", { name: /^Ann, your seat/ }).click();
  await ann.getByRole("button", { name: "Leave your seat" }).click();
  for (const one of [page, ben, wes]) await hearsNothingOf(one, ann);
  await expect(button(ann, "Microphone")).toHaveCount(0);
  await turn(ben, "Microphone", true);
  await say(ben, true);
  await hears(ann, ben);
});
