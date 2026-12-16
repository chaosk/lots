import { askForLink, chooseName, expect, linkSentTo, signIn, test } from "./support";

test("an emailed link signs in once, on a click", async ({ page, context, browser, address }) => {
  await askForLink(page, address);
  const link = await linkSentTo(address);

  await page.goto(link);
  await expect(page).toHaveURL("/sign-in/link");
  await expect(page.getByRole("button", { name: "Sign in" })).toBeEnabled();
  // Opening the link alone does nothing.
  expect(await context.cookies()).toEqual([]);

  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page.getByRole("heading", { name: "What should we call you?" })).toBeVisible();
  const [cookie] = await context.cookies();
  expect(cookie).toMatchObject({ httpOnly: true, sameSite: "Lax" });

  // Someone else with the same link gets nowhere.
  const other = await browser.newContext();
  const stranger = await other.newPage();
  await stranger.goto(link);
  await stranger.getByRole("button", { name: "Sign in" }).click();
  await expect(stranger.getByRole("alert")).not.toBeEmpty();
  await expect(stranger).toHaveURL("/sign-in/link");
  expect(await other.cookies()).toEqual([]);
  await other.close();
});

test("signing out ends it, and the same address returns to the same account", async ({ page, address }) => {
  await signIn(page, address);
  await chooseName(page, "Robin");

  await page.getByRole("button", { name: "Sign out" }).click();
  await expect(page.getByRole("heading", { name: "Sign in or sign up" })).toBeVisible();

  await signIn(page, address.toUpperCase(), 2);
  await expect(page.getByRole("heading", { name: "Hello, Robin" })).toBeVisible();
});

test("a mistyped address is explained and can be corrected", async ({ page, address }) => {
  await page.goto("/");
  await page.getByLabel("Email address").fill("not an address");
  await page.getByRole("button", { name: "Email me a link" }).click();
  await expect(page.getByRole("alert")).not.toBeEmpty();
  await page.getByLabel("Email address").fill(address);
  await page.getByRole("button", { name: "Email me a link" }).click();
  await expect(page.getByRole("heading", { name: "Check your email" })).toBeVisible();
});

test("asking again and again says when to try again", async ({ page, address }) => {
  for (let i = 0; i < 5; i++) await askForLink(page, address);
  await page.goto("/");
  await page.getByLabel("Email address").fill(address);
  await page.getByRole("button", { name: "Email me a link" }).click();
  await expect(page.getByText(/Too many requests\. Try again in \d+ minutes?\./)).toBeVisible();
});

test("a link with its code missing says so", async ({ page }) => {
  await page.goto("/sign-in/link");
  await expect(page.getByText("This link is incomplete")).toBeVisible();
});

test("an unknown page is a 404", async ({ page }) => {
  const response = await page.goto("/nowhere");
  expect(response?.status()).toBe(404);
  await expect(page.getByRole("heading", { name: "There's nothing here" })).toBeVisible();
});

test("pages carry a content security policy and aren't stored", async ({ request }) => {
  const headers = (await request.get("/")).headers();
  expect(headers["content-security-policy"]).toMatch(/script-src 'nonce-[^']+' 'strict-dynamic'/);
  expect(headers["cache-control"]).toBe("no-store");
});

test("browsers check for new versions of the app's files", async ({ request }) => {
  // Files from two different builds don't work together.
  for (const file of ["lots.js", "lots.wasm", "lots.css"]) {
    const first = (await request.get(`/pkg/${file}`)).headers();
    expect(first["cache-control"]).toBe("no-cache");
    const again = await request.get(`/pkg/${file}`, {
      headers: { "If-Modified-Since": first["last-modified"] },
    });
    expect(again.status()).toBe(304);
  }
});
