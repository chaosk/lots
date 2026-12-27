import { execFileSync } from "node:child_process";
import type { Cookie, Page } from "@playwright/test";
import { admin, quiet } from "../playwright.config";
import { askForLink, chooseName, expect, expectAccessible, linkSentTo, signIn, test } from "./support";

// These share one server and one admin, so they run in order.
test.describe.configure({ mode: "serial" });
test.use({ baseURL: quiet });

// One sign-in does for all of them: an address gets only five emails an hour.
let cookies: Cookie[] = [];
async function openAdminPage(page: Page) {
  if (cookies.length === 0) {
    await signIn(page, admin);
    await chooseName(page, "Alex");
    cookies = await page.context().cookies();
  } else {
    await page.context().addCookies(cookies);
    await page.goto("/");
  }
  await page.getByRole("link", { name: "Admin" }).click();
  await expect(page.getByRole("heading", { name: "Overview" })).toBeVisible();
}

const tab = (page: Page, name: string) =>
  page.getByRole("navigation", { name: "Admin" }).getByRole("link", { name }).click();

async function find(page: Page, name: string) {
  await tab(page, "Members");
  await expect(page.getByRole("button", { name: "Find" })).toBeEnabled();
  await page.getByLabel("Find by display name or ID").fill(name);
  await page.keyboard.press("Enter");
}

async function openMember(page: Page, name: string) {
  await find(page, name);
  await page.getByRole("table").getByRole("link", { name }).click();
  await expect(page.getByRole("heading", { level: 1 })).toContainText(name);
}

test("the first person is an admin, and others are not", async ({ page, browser, address }) => {
  await openAdminPage(page);
  const member = await browser.newPage();
  await signIn(member, address);
  await chooseName(member, "Robin");
  await expect(member.getByRole("link", { name: "Admin" })).toHaveCount(0);
  const refused = await member.goto("/admin");
  expect(refused?.status()).toBe(403);
  await expect(member.getByRole("heading", { name: "Only for admins" })).toBeVisible();

  await find(page, "robin");
  await expect(page.getByText("1–1 of 1")).toBeVisible();
  await page.getByRole("table").getByRole("link", { name: "Robin" }).click();
  await expect(page.getByText("Signs in with")).toBeVisible();
  expect(await page.content()).not.toContain(address);
  // The way back keeps the search.
  await page.getByRole("link", { name: "Back to members" }).click();
  await expect(page).toHaveURL("/admin/members?search=robin");
  await expect(page.getByLabel("Find by display name or ID")).toHaveValue("robin");
});

test("a blocked member with a page open loses it, until restored", async ({ page, browser, address }) => {
  const name = `Sam ${Date.now()}`;
  const member = await browser.newPage();
  await signIn(member, address);
  await chooseName(member, name);
  await member.goto("/account#devices");
  await expect(member.getByText("This device")).toBeVisible();
  await member.getByRole("tab", { name: "Profile" }).click();

  await openAdminPage(page);
  await openMember(page, name);
  await page.getByRole("button", { name: "Block" }).click();
  await expect(page.getByText(`${name} is blocked and signed out everywhere.`)).toBeVisible();
  // Their page was left alone; the next thing they do ends it.
  await member.getByRole("button", { name: "Save", exact: true }).click();
  await expect(member.getByRole("heading", { name: "Sign in or sign up" })).toBeVisible();
  await askForLink(member, address);
  await member.goto(await linkSentTo(address, 2));
  await member.getByRole("button", { name: "Sign in" }).click();
  await expect(member.getByText("This account is blocked.")).toBeVisible();

  await page.getByRole("button", { name: "Restore" }).click();
  await expect(page.getByText(`${name} can sign in again.`)).toBeVisible();
  await member.getByRole("button", { name: "Sign in" }).click();
  await expect(member.getByRole("heading", { name: `Hello, ${name}` })).toBeVisible();
});

test("paused sign-ups turn new people away", async ({ page, browser, address }) => {
  await openAdminPage(page);
  await tab(page, "Settings");
  await page.getByRole("button", { name: "Pause sign-ups" }).click();
  await expect(page.getByText("Paused.")).toBeVisible();
  const newcomer = await browser.newPage();
  await newcomer.goto("/");
  await expect(newcomer.getByRole("heading", { name: "Sign in", exact: true })).toBeVisible();
  await expect(newcomer.getByText("Sign-ups are closed")).toBeVisible();
  await signIn(newcomer, address);
  await expect(newcomer.getByText("New sign-ups are paused")).toBeVisible();

  await page.getByRole("button", { name: "Open sign-ups" }).click();
  await expect(page.getByText("Anyone can create an account.")).toBeVisible();
  await newcomer.getByRole("button", { name: "Sign in" }).click();
  await expect(newcomer.getByRole("heading", { name: "What should we call you?" })).toBeVisible();
});

test("the last admin stays an admin", async ({ page }) => {
  await openAdminPage(page);
  await openMember(page, "Alex");
  await page.getByRole("button", { name: "Remove as admin" }).click();
  await expect(page.getByText("Make someone else an admin first.")).toBeVisible();

  await page.getByRole("navigation", { name: "Account" }).getByRole("link", { name: "Alex" }).click();
  await page.getByRole("tab", { name: "Delete account" }).click();
  await page.getByText("What deleting does").click();
  await page.getByRole("button", { name: "Delete my account for good" }).click();
  await expect(page.getByText("Make someone else an admin first.")).toBeVisible();
});

test("members come in pages, kept in the address", async ({ page }) => {
  execFileSync("docker", [
    "compose", "exec", "-T", "db", "psql", "-q", "-U", "lots", "-d", "lots_e2e_quiet", "-c",
    "INSERT INTO accounts SELECT gen_random_uuid(), 'Crowd ' || n, 'active', false, now() FROM generate_series(1, 60) n",
  ], { cwd: ".." });
  await openAdminPage(page);
  await find(page, "crowd");
  await expect(page.getByText("1–25 of 60")).toBeVisible();
  await expect(page.getByRole("link", { name: "Previous" })).toHaveCount(0);
  await page.getByRole("link", { name: "Next" }).click();
  await expect(page.getByText("26–50 of 60")).toBeVisible();
  await page.reload();
  await expect(page.getByText("26–50 of 60")).toBeVisible();
  await page.getByRole("link", { name: "Next" }).click();
  await expect(page.getByText("51–60 of 60")).toBeVisible();
  await expect(page.getByRole("link", { name: "Next" })).toHaveCount(0);
  await page.goBack();
  await expect(page.getByText("26–50 of 60")).toBeVisible();

  await page.getByRole("link", { name: "Admins" }).click();
  await expect(page.getByText("Nobody matches.")).toBeVisible();
});

test("the admin pages fill the window and pass automated checks", async ({ page }) => {
  await openAdminPage(page);
  await openMember(page, "Alex");
  const member = new URL(page.url()).pathname;
  for (const width of [1600, 375]) {
    await page.setViewportSize({ width, height: 800 });
    for (const path of ["/admin", "/admin/members", member, "/admin/settings"]) {
      await page.goto(path);
      await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
      await page.waitForLoadState("networkidle");
      await expectAccessible(page);
      const box = await page.locator(".admin").boundingBox();
      expect(box?.width).toBeGreaterThan(width - 60);
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
      );
      expect(overflow).toBe(0);
    }
  }
});

test("there is no Discord button when it isn't set up", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Email me a link" })).toBeEnabled();
  await expect(page.getByText("Discord")).toHaveCount(0);
});

// specs/008-public-library: an admin's file for every member, which only its owner changes.
test("an admin makes files public, and every member can play with them", async ({ page, browser, address }) => {
  await openAdminPage(page);
  const files = (one: Page, name: string) => one.getByRole("tab", { name: new RegExp(`^${name}`) });
  await page.goto("/library");
  await page.getByRole("button", { name: "Add the example" }).click();
  await files(page, "Scripts").click();
  await page.getByRole("button", { name: "Make Night at Gull Rock public" }).click();
  const script = (one: Page) => one.getByRole("list", { name: "Scripts" }).getByRole("listitem");
  await expect(script(page)).toContainText("Public · For Lighthouse");
  await expect(page.getByRole("button", { name: "Make Night at Gull Rock private" })).toBeVisible();

  const member = await browser.newPage();
  await signIn(member, address);
  await chooseName(member, "Robin");
  await member.goto("/library#scripts");
  await expect(script(member)).toContainText("Night at Gull Rock");
  await expect(script(member)).toContainText("Public · For Lighthouse");
  await expect(member.getByRole("link", { name: "Download Night at Gull Rock" })).toBeVisible();
  for (const action of ["Update", "Delete", "Make"]) {
    await expect(script(member).getByRole("button", { name: new RegExp(`^${action}`) })).toHaveCount(0);
  }
  // A session offers it with the member's own files.
  await member.goto("/");
  await member.getByRole("button", { name: "Create session" }).click();
  await member.waitForURL(/\/sessions\//);
  await expect(member.getByRole("option", { name: "Night at Gull Rock" })).toBeAttached();

  // Taking the pack out takes its script with it.
  await files(page, "Rules packs").click();
  await page.getByRole("button", { name: "Make Lighthouse private" }).click();
  await expect(page.getByRole("button", { name: "Make Lighthouse public" })).toBeVisible();
  await member.goto("/library#scripts");
  // With no rules packs left, they are asked for one.
  await expect(member.getByText("Import a rules pack first.")).toBeVisible();
  await expect(script(member)).toHaveCount(0);
  await files(page, "Scripts").click();
  await expect(script(page)).not.toContainText("Public");
});
