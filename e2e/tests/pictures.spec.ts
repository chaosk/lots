// Nobody can tell from its pictures who has which character. FR-012 of
// specs/003-remote-sessions.
import { readFileSync } from "node:fs";
import type { Page } from "@playwright/test";
import { createSession, deal, member, PACK, addPlayers, seat, SCRIPT, showTab, sitDown } from "./board";
import { expect, test } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];
const HOST = "https://pictures.example.test";
const PIXEL = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
  "base64",
);

/** A host that forbids keeping its pictures, and everything it was asked for. */
async function host(page: Page): Promise<string[]> {
  const asked: string[] = [];
  await page.route(`${HOST}/**`, async (route) => {
    asked.push(new URL(route.request().url()).pathname);
    expect(await route.request().headerValue("referer")).toBeNull();
    await route.fulfill({
      status: 200,
      contentType: "image/png",
      headers: { "cache-control": "no-store, max-age=0", expires: "0", pragma: "no-cache" },
      body: PIXEL,
    });
  });
  return asked;
}

test("each picture is asked for once, on entering, and never again", async ({ page, address, guest }) => {
  const pack = JSON.parse(readFileSync(PACK, "utf8"));
  // The script has a character of its own.
  const script = JSON.parse(readFileSync(SCRIPT, "utf8"));
  for (const character of [...pack.characters, ...script.filter((one: { name?: string }) => one.name)]) {
    if (character.id !== "_meta") character.image = `${HOST}/${character.id}.png`;
  }
  await host(page);
  await member(page, address);
  const code = await createSession(page);
  const file = (name: string, text: string) => ({ name, mimeType: "application/json", buffer: Buffer.from(text) });
  await page.getByLabel("Import a rules pack from this device").setInputFiles(file("pack.json", JSON.stringify(pack)));
  await expect(page.getByText(/^Imported/)).toBeVisible();
  await page.getByLabel("Import a script from this device").setInputFiles(file("script.json", JSON.stringify(script)));
  await page.getByRole("button", { name: "Use these files" }).click();
  await showTab(page, "Circle");
  await addPlayers(page, SEATS);

  let asked: string[] = [];
  const [ada] = await sitDown(page, code, async (name) => {
    const them = await guest(name);
    asked = await host(them);
    return them;
  }, ["Ada"], SEATS);
  await ada.waitForLoadState("networkidle");
  const entering = [...asked].sort();
  expect(entering.length).toBeGreaterThan(8);
  expect(new Set(entering).size).toBe(entering.length);

  await deal(page);
  await page.getByRole("button", { name: "Send characters to players" }).click();
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", /^Ada, your seat, \w/);
  await expect(seat(ada, "Ada").locator("img")).toBeVisible();
  // Whatever they look at or believe afterwards.
  await ada.keyboard.press("c");
  await seat(ada, "Hal").click();
  const choice = ada.getByRole("complementary", { name: "Controls" }).getByLabel("Character");
  for (const name of ["Cook", "Diver", "Saboteur"]) {
    await choice.selectOption({ label: name });
    await expect(seat(ada, "Hal").locator("img")).toHaveJSProperty("complete", true);
  }
  // Becoming a spectator draws everything again.
  await seat(ada, "Ada").click();
  await ada.getByRole("button", { name: "Leave your seat" }).click();
  await ada.keyboard.press("c");
  await ada.waitForTimeout(500);
  expect([...asked].sort()).toEqual(entering);
});
