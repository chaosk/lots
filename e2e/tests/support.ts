import { randomInt, randomUUID } from "node:crypto";
import AxeBuilder from "@axe-core/playwright";
import { test as base, type BrowserContext, expect, type Page } from "@playwright/test";

const MAIL = "http://127.0.0.1:8025";

const caller = () => {
  const part = () => randomInt(1, 255);
  return { "X-Forwarded-For": `10.${part()}.${part()}.${part()}` };
};

// What browsers say about a page that was left while it was still loading.
const LEFT: Record<string, RegExp> = {
  webkit: /TypeError: (Load failed|Importing a module script failed\.)$/,
  firefox: /The operation was aborted\. $/,
};
// Not about LOTS: files that a page is still about to use, what Playwright does
// in the page, and the pretend Discord.
const NOISE = /The resource .* was preloaded|Layout was forced before|form was submitted in the windows-1252/;

/** Collects what goes wrong quietly in a browser. */
function watch(context: BrowserContext, browserName: string): string[] {
  const problems: string[] = [];
  const left = LEFT[browserName];
  context.on("weberror", (error) => {
    const { name, message } = error.error();
    if (!left?.test(message) && !left?.test(`${name}: ${message}`)) problems.push(message);
  });
  context.on("console", (message) => {
    // Refusals are part of many tests.
    const expected = /^(Failed to load resource|WebSocket connection to)/;
    const text = message.text();
    if (!["error", "warning"].includes(message.type())) return;
    if (!expected.test(text) && !NOISE.test(text) && !/AbortError: The operation was aborted/.test(text)) problems.push(text);
  });
  return problems;
}

type Fixtures = {
  address: string;
  strict: void;
  /** Another person, in a browser of their own, who has signed in with this name. */
  guest: (name: string) => Promise<Page>;
};

export const test = base.extend<Fixtures>({
  // A caller address of this test's own.
  extraHTTPHeaders: async ({}, use) => use(caller()),
  address: async ({}, use) => use(`player-${randomUUID()}@example.test`),
  // Nothing may go wrong quietly: script errors, hydration mismatches and
  // things the content security policy refused all fail the test.
  strict: [
    async ({ context, browserName }, use) => {
      const problems = watch(context, browserName);
      await use();
      expect(problems).toEqual([]);
    },
    { auto: true },
  ],
  guest: async ({ browser, browserName, contextOptions, baseURL, viewport, hasTouch }, use) => {
    const opened: [BrowserContext, string[]][] = [];
    await use(async (name) => {
      const context = await browser.newContext({
        ...contextOptions,
        baseURL,
        viewport,
        hasTouch,
        extraHTTPHeaders: caller(),
      });
      opened.push([context, watch(context, browserName)]);
      const page = await context.newPage();
      await signIn(page, `guest-${randomUUID()}@example.test`);
      await chooseName(page, name);
      return page;
    });
    for (const [context, problems] of opened) {
      await context.close();
      expect(problems).toEqual([]);
    }
  },
});

export { expect };

export async function askForLink(page: Page, address: string) {
  await page.goto("/");
  await page.getByLabel("Email address").fill(address);
  await page.getByRole("button", { name: "Email me a link" }).click();
  await expect(page.getByRole("heading", { name: "Check your email" })).toBeVisible();
}

/** The link in the newest message to an address, once `count` have arrived. */
export async function linkSentTo(address: string, count = 1): Promise<string> {
  const search = `${MAIL}/api/v1/search?query=${encodeURIComponent(`to:"${address}"`)}`;
  let newest = "";
  await expect
    .poll(async () => {
      const found = await (await fetch(search)).json();
      newest = found.messages[0]?.ID ?? "";
      return found.messages.length;
    })
    .toBe(count);
  const message = await (await fetch(`${MAIL}/api/v1/message/${newest}`)).json();
  const link = /https?:\/\/\S+/.exec(message.Text)?.[0];
  if (!link) throw new Error(`no link in: ${message.Text}`);
  return link;
}

export async function signInWithDiscord(page: Page, id: string) {
  await page.getByRole("link", { name: "Continue with Discord" }).click();
  await page.getByLabel("Discord ID").fill(id);
  await page.getByRole("button", { name: "Authorize" }).click();
}

export const discordId = () => String(randomInt(10 ** 12, 10 ** 13));

/** Checks what a tool can check about accessibility, and that nothing is cut off. */
export async function expectAccessible(page: Page) {
  for (const colorScheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme });
    const { violations } = await new AxeBuilder({ page }).analyze();
    const found = violations.flatMap(({ id, nodes }) =>
      nodes
        // A seat's label starts with the player's name, which is what people
        // call it. The tool also wants the character and tags in their visual order.
        .filter(({ html }) => id !== "label-content-name-mismatch" || !html.includes("data-seat="))
        .map(({ html }) => `${id}: ${html}`),
    );
    expect(found).toEqual([]);
  }
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
}

/** Presses Tab until something called `name` has the keyboard's focus. */
export async function tabTo(page: Page, role: "button" | "link" | "textbox" | "combobox" | "tab", name: string | RegExp) {
  const wanted = page.getByRole(role, { name, exact: typeof name === "string" });
  for (let i = 0; i < 80; i++) {
    if (await wanted.evaluate((element) => element === document.activeElement)) return;
    await page.keyboard.press("Tab");
  }
  throw new Error(`Tab never reached ${name}`);
}

export async function signIn(page: Page, address: string, count = 1) {
  await askForLink(page, address);
  await page.goto(await linkSentTo(address, count));
  await page.getByRole("button", { name: "Sign in" }).click();
}

export async function chooseName(page: Page, name: string) {
  await page.getByLabel("Display name").fill(name);
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.getByRole("heading", { name: `Hello, ${name}` })).toBeVisible();
}
