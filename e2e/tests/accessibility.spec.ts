import type { Page } from "@playwright/test";
import { chooseName, expect, expectAccessible, linkSentTo, signIn, test } from "./support";

/** Presses Tab until something called `name` has the keyboard's focus. */
async function tabTo(page: Page, role: "button" | "link" | "textbox", name: string) {
  const wanted = page.getByRole(role, { name, exact: true });
  for (let i = 0; i < 30; i++) {
    if (await wanted.evaluate((element) => element === document.activeElement)) return;
    await page.keyboard.press("Tab");
  }
  throw new Error(`Tab never reached ${name}`);
}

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
  await expect(page.getByText("This device")).toBeVisible();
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
  await expect(page.getByRole("button", { name: "Save name" })).toBeEnabled();
  await tabTo(page, "textbox", "The name other players see");
  // Reaching the field selects what is in it.
  await page.keyboard.type("Robina");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("banner")).toContainText("Robina");

  const summary = page.getByText("What deleting does");
  for (let i = 0; i < 30 && !(await summary.evaluate((e) => e === document.activeElement)); i++) {
    await page.keyboard.press("Tab");
  }
  await page.keyboard.press("Enter");
  await tabTo(page, "button", "Delete my account for good");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "Your account is deleted" })).toBeVisible();
});
