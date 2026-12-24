import { test } from "./server";
import { expect, expectAccessible } from "./support";

const DISCORD = { LOTS_DISCORD_CLIENT_ID: "lots-e2e", LOTS_DISCORD_CLIENT_SECRET: "not-a-secret" };
const NO_EMAIL = { LOTS_SMTP_URL: "", LOTS_MAIL_FROM: "" };

test.describe("on a server for guests only", () => {
  test.use({ settings: { ...NO_EMAIL, LOTS_GUESTS: "true" } });

  test("a guest gives a name, reaches the page they came for, and is gone after signing out", async ({ page }) => {
    await page.goto("/account");
    await expect(page.getByRole("heading", { name: "What should we call you?" })).toBeVisible();
    await expect(page.getByLabel("Email address")).toHaveCount(0);
    await expect(page.getByRole("link", { name: "Continue with Discord" })).toHaveCount(0);
    await expectAccessible(page);

    await page.getByRole("button", { name: "Play as a guest" }).click();
    await expect(page.getByRole("main").getByRole("alert")).toHaveText("Enter a name.");
    await page.getByLabel("Nickname").fill("Robin");
    await page.getByLabel("Pronouns").fill("they/them");
    await page.getByRole("button", { name: "Play as a guest" }).click();

    await expect(page.getByRole("heading", { name: "Your account" })).toBeVisible();
    await expect(page.getByLabel("The name other players see")).toHaveValue("Robin");
    await expect(page.getByLabel("Pronouns")).toHaveValue("they/them");
    for (const name of ["Ways to sign in", "Signed-in devices", "Delete account"]) {
      await expect(page.getByRole("tab", { name })).toHaveCount(0);
    }
    await page.getByRole("tab", { name: "Sign out" }).click();
    await expect(page.getByRole("button", { name: "Sign out and delete" })).toBeEnabled();
    await expectAccessible(page);

    // The corner of every page leads here, where they read what it does.
    await page.goto("/");
    await expect(page.getByRole("heading", { name: "Hello, Robin" })).toBeVisible();
    await page.getByRole("link", { name: "Sign out" }).click();
    await expect(page.getByRole("tab", { name: "Sign out" })).toHaveAttribute("aria-selected", "true");
    await page.getByRole("button", { name: "Sign out and delete" }).click();
    await expect(page.getByRole("heading", { name: "What should we call you?" })).toBeVisible();
    await expect(page.getByLabel("Nickname")).toHaveValue("");
  });

  test("guests run a session and join it by its link", async ({ page, browser, baseURL }) => {
    const play = async (guest: typeof page, name: string) => {
      await guest.getByLabel("Nickname").fill(name);
      await guest.getByRole("button", { name: "Play as a guest" }).click();
    };
    await page.goto("/");
    await play(page, "Robin");
    await page.getByLabel("Session code").fill("guests-only");
    await page.getByRole("button", { name: "Create session" }).click();
    await expect(page).toHaveURL("/sessions/guests-only");
    await expect(page.locator(".board, .opening").first()).toBeVisible();

    const other = await browser.newPage({ baseURL });
    await other.goto("/sessions/guests-only");
    await play(other, "Sam");
    await expect(other).toHaveURL(`${baseURL}/sessions/guests-only`);
    await expect(other.locator(".board, .opening").first()).toBeVisible();
    await other.close();
  });
});

test.describe("on a server with every way in", () => {
  test.use({ settings: { ...DISCORD, LOTS_GUESTS: "true" } });

  test("they are offered together", async ({ page }) => {
    await page.goto("/");
    await expect(page.getByRole("heading", { name: "Sign in or sign up" })).toBeVisible();
    await expect(page.getByRole("link", { name: "Continue with Discord" })).toBeVisible();
    await expect(page.getByLabel("Email address")).toBeVisible();
    await expect(page.getByLabel("Nickname")).toBeVisible();
    await expectAccessible(page);
  });
});

test.describe("on a server with Discord only", () => {
  test.use({ settings: { ...DISCORD, ...NO_EMAIL } });

  test("nothing else is offered", async ({ page }) => {
    await page.goto("/");
    await expect(page.getByRole("link", { name: "Continue with Discord" })).toBeVisible();
    await expect(page.getByRole("textbox")).toHaveCount(0);
    await expect(page.getByText("or", { exact: true })).toHaveCount(0);
  });
});
