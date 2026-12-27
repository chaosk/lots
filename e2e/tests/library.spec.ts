import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import type { Page } from "@playwright/test";
import { member, PACK, SCRIPT } from "./board";
import { expect, test } from "./support";

const tab = (page: Page, name: "Rules packs" | "Scripts") => page.getByRole("tab", { name: new RegExp(`^${name}`) });

/** Answers with whatever `files` has at a path, like a site a link leads to. */
async function elsewhere(files: Record<string, string>) {
  const server = createServer((request, response) => {
    const file = files[request.url ?? ""];
    response.writeHead(file === undefined ? 404 : 200, { "content-type": "application/json" });
    response.end(file ?? "");
  });
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  const { port } = server.address() as AddressInfo;
  return { site: `http://127.0.0.1:${port}`, close: () => server.close() };
}

test("files are imported from the device or pasted, and deleted", async ({ page, address }) => {
  await member(page, address);
  await page.getByRole("link", { name: "Library" }).click();
  await tab(page, "Scripts").click();
  await expect(page.getByText("Import a rules pack first.")).toBeVisible();
  await page.getByRole("button", { name: "Go to rules packs" }).click();
  await expect(tab(page, "Rules packs")).toHaveAttribute("aria-selected", "true");
  await page.getByLabel("Import a rules pack from this device").setInputFiles(PACK);
  await expect(page.getByText("Imported “Lighthouse”")).toBeVisible();
  await expect(tab(page, "Rules packs")).toHaveText(/1$/);

  await tab(page, "Scripts").click();
  await expect(page).toHaveURL(/\/library#scripts$/);
  const add = page.getByRole("region", { name: "Add a script" });
  await add.getByText("Paste it as text instead").click();
  await add.getByLabel("Text of the script").fill(readFileSync(SCRIPT, "utf8"));
  await add.getByRole("button", { name: "Import this script" }).click();
  await expect(add.getByText("Imported “Night at Gull Rock”")).toBeVisible();
  const scripts = page.getByRole("list", { name: "Scripts" });
  await expect(scripts.getByText("For Lighthouse")).toBeVisible();

  await scripts.getByRole("button", { name: "Delete Night at Gull Rock" }).click();
  await scripts.getByRole("button", { name: "Keep it" }).click();
  await scripts.getByRole("button", { name: "Delete Night at Gull Rock" }).click();
  await scripts.getByRole("button", { name: "Delete Night at Gull Rock for good" }).click();
  await expect(page.getByText("Nothing here yet.")).toBeVisible();
  // The address keeps the tab.
  await page.reload();
  await expect(tab(page, "Scripts")).toHaveAttribute("aria-selected", "true");
  await expect(page.getByText("Nothing here yet.")).toBeVisible();
  await tab(page, "Rules packs").click();
  await expect(page.getByRole("button", { name: "Delete Lighthouse" })).toBeVisible();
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
  await tab(page, "Scripts").click();
  await page.getByLabel("Import a script from this device").setInputFiles(SCRIPT);
  await expect(page.getByText("Imported “Night at Gull Rock”")).toBeVisible();

  await tab(page, "Rules packs").click();
  await page.getByRole("link", { name: "Lighthouse", exact: true }).click();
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
  await expect(tab(page, "Rules packs")).toHaveAttribute("aria-selected", "true");
  await tab(page, "Scripts").click();
  await page.getByRole("link", { name: "Night at Gull Rock", exact: true }).click();
  await expect(page.getByRole("heading", { name: "Night at Gull Rock", level: 1 })).toBeVisible();
  await expect(card("Extra rules")).toContainText("Nobody may touch the lamp.");
  await expect(page.getByRole("heading", { name: "Gull Feeder" })).toBeVisible();
  await expect(page.getByRole("heading", { name: "Bosun" })).toHaveCount(0);
  // The address works by itself too.
  await page.reload();
  await page.getByRole("link", { name: "Lighthouse", exact: true }).click();
  await expect(card("Character types")).toBeVisible();

  await page.goto("/library");
  await page.getByRole("button", { name: "Delete Lighthouse" }).click();
  await page.getByRole("button", { name: "Delete Lighthouse for good" }).click();
  await expect(page.getByRole("button", { name: "Delete Lighthouse" })).toHaveCount(0);
  await page.goto("/library#scripts");
  await expect(page.getByText("Its rules pack is gone")).toBeVisible();
  await page.getByRole("link", { name: "Night at Gull Rock", exact: true }).click();
  await expect(page.getByText("is no longer in your library")).toBeVisible();
  await expect(page.getByRole("link", { name: "Download the file" })).toBeVisible();
});

test("a script comes from a link, and a new version takes a file's place", async ({ page, address }) => {
  const script = JSON.parse(readFileSync(SCRIPT, "utf8"));
  const { site, close } = await elsewhere({ "/gull-rock.json": JSON.stringify(script) });
  await member(page, address);
  await page.goto("/library");
  await page.getByLabel("Import a rules pack from this device").setInputFiles(PACK);
  await expect(page.getByText("Imported “Lighthouse”")).toBeVisible();

  await tab(page, "Scripts").click();
  const add = page.getByRole("region", { name: "Add a script" });
  await add.getByLabel("Or a link to its file").fill(`${site}/nothing.json`);
  await add.getByRole("button", { name: "Import from the link" }).click();
  await expect(add.locator(".problems")).toContainText("Nothing is at that link.");
  await add.getByLabel("Or a link to its file").fill(`${site}/gull-rock.json`);
  await add.getByRole("button", { name: "Import from the link" }).click();
  await expect(add.getByText("Imported “Night at Gull Rock”")).toBeVisible();
  const scripts = page.getByRole("list", { name: "Scripts" });
  await expect(scripts.getByText("For Lighthouse · Added")).toContainText("from a link");

  // The site has a new version, which is fetched again.
  script[0].name = "Morning at Gull Rock";
  const { site: newer, close: closeNewer } = await elsewhere({ "/gull-rock.json": JSON.stringify(script) });
  await scripts.getByRole("button", { name: "Update Night at Gull Rock" }).click();
  const link = scripts.getByLabel("Or a link to its file");
  await expect(link).toHaveValue(`${site}/gull-rock.json`);
  await link.fill(`${newer}/gull-rock.json`);
  await scripts.getByRole("button", { name: "Fetch it from the link" }).click();
  await expect(scripts.getByText("“Morning at Gull Rock” is the new version now.")).toBeVisible();
  await expect(scripts.getByRole("link", { name: "Morning at Gull Rock", exact: true })).toBeVisible();
  await expect(scripts.getByText(/· new version /)).toBeVisible();
  await scripts.getByRole("button", { name: "Fetch it from the link" }).click();
  await expect(scripts.getByText("That is the version of “Morning at Gull Rock” you have already.")).toBeVisible();

  // A pack's new version says which of its scripts it can't read.
  await tab(page, "Rules packs").click();
  const pack = JSON.parse(readFileSync(PACK, "utf8"));
  pack.characters = pack.characters.slice(0, 1);
  const packs = page.getByRole("list", { name: "Rules packs" });
  await packs.getByRole("button", { name: "Update Lighthouse" }).click();
  await packs.getByText("Paste it as text instead").click();
  await packs.getByLabel("Text of the new version").fill(JSON.stringify(pack));
  await packs.getByRole("button", { name: "Use this version" }).click();
  await expect(packs.getByText("“Lighthouse” is the new version now.")).toBeVisible();
  await expect(packs.getByText("These scripts for it can't be read with this version: Morning at Gull Rock.")).toBeVisible();
  close();
  closeNewer();
});

test("files are found by name, a page at a time", async ({ page, address }) => {
  await member(page, address);
  await page.goto("/library");
  await expect(page.getByText("Nothing here yet.")).toBeVisible();
  const pack = readFileSync(PACK, "utf8");
  await page.evaluate(async (pack) => {
    for (let number = 1; number <= 10; number++) {
      const text = JSON.stringify({ ...JSON.parse(pack), name: `Harbour ${String(number).padStart(2, "0")}` });
      const response = await fetch("/api/packs", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ text }) });
      if (!response.ok) throw new Error(await response.text());
    }
  }, pack);
  await page.reload();
  const packs = page.getByRole("list", { name: "Rules packs" });
  await expect(packs.getByRole("listitem")).toHaveCount(8);
  await expect(page.getByText("10 rules packs")).toBeVisible();
  const pages = page.getByRole("navigation", { name: "Pages of rules packs" });
  await expect(pages.getByRole("button", { name: "Page 1" })).toHaveAttribute("aria-current", "page");
  await pages.getByRole("button", { name: "Next page" }).click();
  await expect(packs.getByRole("listitem")).toHaveCount(2);
  await expect(pages.getByRole("button", { name: "Page 2" })).toHaveAttribute("aria-current", "page");
  await expect(pages.getByRole("button", { name: "Next page" })).toBeDisabled();

  const search = page.getByRole("searchbox", { name: "Search rules packs" });
  await search.fill("harbour 07");
  await expect(packs.getByRole("listitem")).toHaveCount(1);
  await expect(packs.getByRole("link", { name: "Harbour 07", exact: true })).toBeVisible();
  await expect(page.getByText("1 of 10")).toBeVisible();
  await expect(pages).toHaveCount(0);
  await search.fill("lantern");
  await expect(page.getByText("Nothing here matches “lantern”.")).toBeVisible();
  await page.getByRole("button", { name: "Clear the search" }).click();
  await expect(packs.getByRole("listitem")).toHaveCount(8);

  // A script is found by its pack's name too.
  await tab(page, "Scripts").click();
  await page.getByLabel("Rules pack for the new script").selectOption({ label: "Harbour 03" });
  await page.getByLabel("Import a script from this device").setInputFiles(SCRIPT);
  await expect(page.getByText("Imported “Night at Gull Rock”")).toBeVisible();
  await page.getByRole("searchbox", { name: "Search scripts" }).fill("harbour 03");
  await expect(page.getByRole("list", { name: "Scripts" }).getByRole("listitem")).toHaveCount(1);
});

test("own files are put in order, which stays", async ({ page, address }) => {
  await member(page, address);
  await page.goto("/library");
  await expect(page.getByText("Nothing here yet.")).toBeVisible();
  const pack = readFileSync(PACK, "utf8");
  await page.evaluate(async (pack) => {
    for (const name of ["Ash", "Birch", "Cedar"]) {
      const text = JSON.stringify({ ...JSON.parse(pack), name });
      const response = await fetch("/api/packs", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ text }) });
      if (!response.ok) throw new Error(await response.text());
      await new Promise((done) => setTimeout(done, 20));
    }
  }, pack);
  await page.reload();
  const packs = page.getByRole("list", { name: "Rules packs" });
  const titles = packs.getByRole("listitem").locator(".title");
  // Newest first, until they are moved.
  await expect(titles).toHaveText(["Cedar", "Birch", "Ash"]);
  await expect(page.getByRole("button", { name: "Move Cedar up" })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Move Ash down" })).toBeDisabled();

  await page.getByRole("button", { name: "Move Ash up" }).click();
  await expect(titles).toHaveText(["Cedar", "Ash", "Birch"]);
  await page.getByRole("button", { name: "Move Cedar down" }).click();
  await expect(titles).toHaveText(["Ash", "Cedar", "Birch"]);
  await expect(packs).not.toHaveAttribute("aria-busy", "true");
  await page.reload();
  await expect(titles).toHaveText(["Ash", "Cedar", "Birch"]);

  // Not while searching, when the ones between aren't shown.
  await page.getByRole("searchbox", { name: "Search rules packs" }).fill("a");
  await expect(page.getByRole("button", { name: /^Move / })).toHaveCount(0);
});
