import { readFileSync } from "node:fs";
import { member, PACK, SCRIPT } from "./board";
import { expect, test } from "./support";

test("files are imported from the device or pasted, and deleted", async ({ page, address }) => {
  await member(page, address);
  await page.getByRole("link", { name: "Library" }).click();
  await expect(page.getByText("Import a rules pack first.")).toBeVisible();
  await page.getByLabel("Import a rules pack from this device").setInputFiles(PACK);
  await expect(page.getByText("Imported “Lighthouse”")).toBeVisible();

  const scripts = page.locator("section", { has: page.getByRole("heading", { name: "Scripts" }) });
  await scripts.getByText("Paste it as text instead").click();
  await scripts.getByLabel("Text of the script").fill(readFileSync(SCRIPT, "utf8"));
  await scripts.getByRole("button", { name: "Import this script" }).click();
  await expect(scripts.getByText("Imported “Night at Gull Rock”")).toBeVisible();
  await expect(scripts.getByText("for Lighthouse")).toBeVisible();

  await scripts.getByRole("button", { name: "Delete Night at Gull Rock" }).click();
  await expect(scripts.getByText("Nothing here yet.")).toBeVisible();
  await page.reload();
  await expect(page.getByRole("button", { name: "Delete Lighthouse" })).toBeVisible();
  await expect(scripts.getByText("Nothing here yet.")).toBeVisible();
});

test("everything wrong with a file is listed, and markup stays text", async ({ page, address }) => {
  await member(page, address);
  await page.goto("/library");
  const broken = {
    format: "lots-rules-pack",
    formatVersion: 2,
    name: "<img src=x onerror=alert(1)>",
    characterTypes: [{ id: "a", name: "A", color: "red", kind: "player", side: "good" }],
    setup: { "5": { a: 4 } },
    characters: [{ id: "b", name: "B", characterType: "<b>zz</b>", ability: "" }],
  };
  const pick = (pack: object) =>
    page.getByLabel("Import a rules pack from this device").setInputFiles({
      name: "pack.json",
      mimeType: "application/json",
      buffer: Buffer.from(JSON.stringify(pack)),
    });
  await pick(broken);
  const problems = page.locator(".problems li");
  await expect(problems).toHaveCount(3);
  await expect(problems.filter({ hasText: "characterTypes[0].color" })).toBeVisible();
  await expect(problems.filter({ hasText: "characters[0].characterType" })).toContainText("<b>zz</b>");
  await expect(page.getByRole("button", { name: /^Delete/ })).toHaveCount(0);

  broken.characterTypes[0].color = "#aa0000";
  broken.setup["5"].a = 5;
  broken.characters[0].characterType = "a";
  await pick(broken);
  await expect(page.getByText(`Imported “${broken.name}”`)).toBeVisible();
  await expect(page.locator("img")).toHaveCount(0);
});

test("what is in a file can be looked at, and the file downloaded", async ({ page, address }) => {
  await member(page, address);
  await page.goto("/library");
  await page.getByLabel("Import a rules pack from this device").setInputFiles(PACK);
  await expect(page.getByText("Imported “Lighthouse”")).toBeVisible();
  await page.getByLabel("Import a script from this device").setInputFiles(SCRIPT);
  await expect(page.getByText("Imported “Night at Gull Rock”")).toBeVisible();

  await page.getByRole("link", { name: "Lighthouse" }).click();
  await expect(page.getByRole("heading", { name: "Lighthouse", level: 1 })).toBeVisible();
  const card = (name: string | RegExp) =>
    page.locator("section", { has: page.getByRole("heading", { name, level: 2 }) });
  await expect(card("Character types").getByText("Players, evil")).toBeVisible();
  await expect(card("Votes and deaths")).toContainText("At least half of the living players");
  const seven = card("Characters for each character type").getByRole("row").filter({ has: page.getByRole("rowheader", { name: "7", exact: true }) });
  await expect(seven.getByRole("cell")).toHaveText(["5", "2"]);
  await expect(card("Game sizes")).toContainText("5 to 6 players");
  await expect(card("First night").getByRole("listitem").first()).toContainText("Lamps out");
  await expect(card(/^Night messages \(/).getByRole("listitem").filter({ hasText: "Ferrier: Same side?" })).toBeVisible();
  // Not on the script, so only the pack's page has it.
  await expect(card(/^Characters \(/).getByRole("heading", { name: "Bosun" })).toBeVisible();

  const [file] = await Promise.all([
    page.waitForEvent("download"),
    page.getByRole("link", { name: "Download the file" }).click(),
  ]);
  expect(file.suggestedFilename()).toBe("lighthouse.json");
  expect(readFileSync(await file.path(), "utf8")).toBe(readFileSync(PACK, "utf8"));

  await page.getByRole("link", { name: "Back to the library" }).click();
  await page.getByRole("link", { name: "Night at Gull Rock" }).click();
  await expect(page.getByRole("heading", { name: "Night at Gull Rock", level: 1 })).toBeVisible();
  await expect(card("Extra rules")).toContainText("Nobody may touch the lamp.");
  await expect(page.getByRole("heading", { name: "Gull Feeder" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Bosun" })).toHaveCount(0);
  // The address works by itself too.
  await page.reload();
  await page.getByRole("link", { name: "Lighthouse" }).click();
  await expect(card("Character types")).toBeVisible();

  await page.goto("/library");
  const remove = page.getByRole("button", { name: "Delete Lighthouse" });
  await remove.click();
  await expect(remove).toHaveCount(0);
  await page.getByRole("link", { name: "Night at Gull Rock" }).click();
  await expect(page.getByText("is no longer in your library")).toBeVisible();
  await expect(page.getByRole("link", { name: "Download the file" })).toBeVisible();
});
