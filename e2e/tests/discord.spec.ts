import { chooseName, discordId, expect, signInWithDiscord, test } from "./support";

test("Discord signs in and returns to the page first asked for", async ({ page }) => {
  const id = discordId();
  await page.goto("/account");
  await signInWithDiscord(page, id);
  await page.getByLabel("Display name").fill("Robin");
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page).toHaveURL("/account");
  await expect(page.getByRole("heading", { name: "Your account" })).toBeVisible();
  await expect(page.getByText("fake-username")).toHaveCount(0);

  await page.getByRole("button", { name: "Sign out", exact: true }).click();
  await signInWithDiscord(page, id);
  await expect(page.getByRole("heading", { name: "Hello, Robin" })).toBeVisible();
});

test("cancelling on Discord explains itself and leaves email", async ({ page }) => {
  await page.goto("/");
  await page.getByRole("link", { name: "Continue with Discord" }).click();
  await page.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByRole("alert").first()).toContainText("You cancelled on Discord");
  await expect(page.getByLabel("Email address")).toBeVisible();

  await signInWithDiscord(page, discordId());
  await chooseName(page, "Robin");
});

test("a made-up problem in the address shows nothing", async ({ page }) => {
  await page.goto("/?problem=<b>Call+this+number</b>");
  await expect(page.getByRole("button", { name: "Email me a link" })).toBeEnabled();
  await expect(page.getByText("Call this number")).toHaveCount(0);
});
