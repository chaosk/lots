// Nobody can tell from its pictures who has which character. FR-012 of
// specs/003-remote-sessions.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { createServer } from "node:https";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { PACK, SCRIPT, addPlayers, createSession, deal, member, seat, setCharacter, showTab, sitDown } from "./board";
import { expect, test as base } from "./support";

const SEATS = ["Seat 1", "Seat 2", "Cy", "Dee", "Eli", "Fen", "Gus", "Hal"];
const PIXEL = Buffer.from(
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==",
  "base64",
);

/** A certificate for this computer, made anew. LOTS takes only https links. */
function certificate() {
  const folder = mkdtempSync(join(tmpdir(), "lots-pictures-"));
  const [key, cert] = [join(folder, "key.pem"), join(folder, "cert.pem")];
  const made = ["-newkey", "rsa:2048", "-nodes", "-keyout", key, "-out", cert, "-days", "2", "-subj", "/CN=127.0.0.1"];
  try {
    execFileSync("openssl", ["req", "-x509", ...made], { stdio: "pipe" });
    return { key: readFileSync(key), cert: readFileSync(cert) };
  } finally {
    rmSync(folder, { recursive: true });
  }
}

type Host = { url: string; asked: string[]; referrers: string[] };

/**
 * A host that forbids keeping its pictures, and everything it was asked for. It
 * is a real one: once Playwright answers for a host, Chromium no longer keeps
 * pictures the way it does for people, and asks again each time.
 */
const test = base.extend<{ host: Host }>({
  host: async ({}, use) => {
    const host: Host = { url: "", asked: [], referrers: [] };
    const server = createServer(certificate(), (request, response) => {
      host.asked.push(request.url ?? "");
      if (request.headers.referer) host.referrers.push(request.headers.referer);
      response.writeHead(200, {
        "content-type": "image/png",
        "cache-control": "no-store, max-age=0",
        expires: "0",
        pragma: "no-cache",
      });
      response.end(PIXEL);
    });
    await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
    host.url = `https://127.0.0.1:${(server.address() as AddressInfo).port}`;
    await use(host);
    server.closeAllConnections();
    server.close();
  },
});
test.use({ contextOptions: { reducedMotion: "reduce", ignoreHTTPSErrors: true } });

/** Waits until every picture on the page is there. */
const loaded = (page: Page) =>
  page.waitForFunction(() => document.images.length > 0 && [...document.images].every((image) => image.complete));

test("each picture is asked for once, on entering, and never again", async ({ page, address, guest, host }) => {
  const pack = JSON.parse(readFileSync(PACK, "utf8"));
  // The script has a character of its own.
  const script = JSON.parse(readFileSync(SCRIPT, "utf8"));
  for (const character of [...pack.characters, ...script.filter((one: { name?: string }) => one.name)]) {
    if (character.id !== "_meta") character.image = `${host.url}/${character.id}.png`;
  }
  await member(page, address);
  const code = await createSession(page);
  const file = (name: string, text: string) => ({ name, mimeType: "application/json", buffer: Buffer.from(text) });
  await page.getByLabel("Import a rules pack from this device").setInputFiles(file("pack.json", JSON.stringify(pack)));
  await expect(page.getByText(/^Imported/)).toBeVisible();
  await page.getByLabel("Import a script from this device").setInputFiles(file("script.json", JSON.stringify(script)));
  await page.getByRole("button", { name: "Use these files" }).click();
  // The board is drawn again with them, and a click before that would be lost.
  await expect(page.locator(".standing")).toContainText("Night at Gull Rock");
  await showTab(page, "Circle");
  await addPlayers(page, SEATS);

  // The storyteller has them all by now, so what follows is for Ada.
  await loaded(page);
  host.asked.length = 0;
  const [ada] = await sitDown(page, code, guest, ["Ada"], SEATS);
  await loaded(ada);
  const entering = [...host.asked].sort();
  expect(entering.length).toBeGreaterThan(8);
  expect(new Set(entering).size).toBe(entering.length);

  await deal(page);
  await expect(seat(ada, "Ada")).toHaveAttribute("aria-label", /^Ada, your seat, \w/);
  await expect(seat(ada, "Ada").locator("img")).toBeVisible();
  // Whatever they look at or believe afterwards.
  await ada.keyboard.press("c");
  for (const name of ["Cook", "Diver", "Saboteur"]) {
    await setCharacter(ada, "Hal", name);
    await expect(seat(ada, "Hal").locator("img")).toHaveJSProperty("complete", true);
  }
  await ada.keyboard.press("Escape");
  // Becoming a spectator draws everything again.
  await seat(ada, "Ada").click();
  await ada.getByRole("button", { name: "Leave your seat" }).click();
  await ada.keyboard.press("c");
  await ada.waitForTimeout(500);
  expect([...host.asked].sort()).toEqual(entering);
  expect(host.referrers).toEqual([]);
});
