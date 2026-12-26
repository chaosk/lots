import { chooseName, expect, expectAccessible, linkSentTo, signIn, tabTo, test } from "./support";

test("every page passes automated checks", async ({ page, address }) => {
  for (const path of ["/", "/?problem=discord_cancelled", "/sign-in/link", "/goodbye", "/nowhere"]) {
    await page.goto(path);
    await expectAccessible(page);
  }
  await page.goto("/");
  await page.getByLabel("Email address").fill(address);
  await page.getByRole("button", { name: "Email me a link" }).click();
  await expect(page.getByRole("heading", { name: "Check your email" })).toBeVisible();
  await expectAccessible(page);
  await page.goto(await linkSentTo(address));
  await expectAccessible(page);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page.getByRole("heading", { name: "What should we call you?" })).toBeVisible();
  await expectAccessible(page);
  await chooseName(page, "W".repeat(40));
  await expectAccessible(page);

  await page.goto("/account");
  // Each tab once it has what it shows.
  const loaded: Record<string, string> = {
    Profile: "Choose a picture",
    "In every game": "Use hotkeys",
    "Ways to sign in": "Your only way in",
    "Signed-in devices": "This device",
    "Delete account": "What deleting does",
  };
  for (const [tab, shown] of Object.entries(loaded)) {
    await page.getByRole("tab", { name: tab }).click();
    await expect(page.getByRole("heading", { name: tab, level: 2 })).toBeVisible();
    await expect(page.getByText(shown, { exact: true }).last()).toBeVisible();
    await expect(page.locator(".waits")).toHaveCount(0);
    await expectAccessible(page);
  }
  await expect(page.getByRole("tab", { name: "Delete account" })).toHaveAttribute("aria-selected", "true");
  await page.getByRole("tab", { name: "Signed-in devices" }).click();
  await expect(page.getByText("This device")).toBeVisible();
  await page.getByRole("tab", { name: "Delete account" }).click();
  await page.getByText("What deleting does").click();
  await expectAccessible(page);
  await page.goto("/account/email#code");
  await expect(page.getByRole("button", { name: "Add address" })).toBeEnabled();
  await expectAccessible(page);
});

test("signing up, renaming and deleting need only a keyboard", async ({ page, address }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Email me a link" })).toBeEnabled();
  await tabTo(page, "textbox", "Email address");
  await page.keyboard.type(address);
  await page.keyboard.press("Enter");
  // Focus moves with the page, so a screen reader reads what is new.
  await expect(page.getByRole("heading", { name: "Check your email" })).toBeFocused();

  await page.goto(await linkSentTo(address));
  await tabTo(page, "button", "Sign in");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Continue" })).toBeEnabled();
  await tabTo(page, "textbox", "Display name");
  await page.keyboard.type("Robin");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Hello, Robin" })).toBeVisible();

  await tabTo(page, "link", "Robin");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Save", exact: true })).toBeEnabled();
  await tabTo(page, "textbox", "The name other players see");
  // Reaching the field selects what is in it.
  await page.keyboard.type("Robina");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("banner")).toContainText("Robina");

  await tabTo(page, "tab", "Delete account");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Delete account", level: 2 })).toBeVisible();

  const summary = page.getByText("What deleting does");
  for (let i = 0; i < 30 && !(await summary.evaluate((e) => e === document.activeElement)); i++) {
    await page.keyboard.press("Tab");
  }
  await page.keyboard.press("Enter");
  await tabTo(page, "button", "Delete my account for good");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Your account is deleted" })).toBeVisible();
});

test("every page but a session's links to where LOTS's code is", async ({ page, address }) => {
  const footer = page.getByRole("contentinfo").getByRole("link", { name: "LOTS on GitHub" });
  await page.goto("/");
  // Signing in says it beside the way in.
  await expect(page.getByRole("link", { name: "get it on GitHub" })).toHaveAttribute(
    "href",
    "https://github.com/chaosk/lots",
  );
  await expect(footer).toBeHidden();
  await signIn(page, address);
  await chooseName(page, "Robin");
  await expect(footer).toHaveAttribute("href", "https://github.com/chaosk/lots");
  await page.goto("/library");
  await expect(footer).toBeVisible();
  await page.goto("/");
  await page.getByRole("button", { name: "Create session" }).click();
  await page.waitForURL(/\/sessions\//);
  await expect(page.getByRole("contentinfo")).toHaveCount(0);
});
