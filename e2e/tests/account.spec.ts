import { createSession, member, sessionFor } from "./board";
import { chooseName, discordId, expect, expectAccessible, linkSentTo, signIn, signInWithDiscord, test } from "./support";

test("a second method opens the same account, and either can go", async ({ page, address, browser }) => {
  await page.goto("/account");
  await signInWithDiscord(page, discordId());
  await page.getByLabel("Display name").fill("Robin");
  await page.getByRole("button", { name: "Continue" }).click();
  await page.getByRole("tab", { name: "Ways to sign in" }).click();
  await expect(page.getByText("Your only way in")).toBeVisible();

  await page.getByLabel("Add an email address").fill(address);
  await page.getByRole("button", { name: "Email a link to it" }).click();
  await expect(page.getByText(`We sent a link to ${address}`)).toBeVisible();
  await page.goto(await linkSentTo(address));
  await expect(page).toHaveURL("/account/email");
  await page.getByRole("button", { name: "Add address" }).click();
  // Back among the ways to sign in, where the new one is.
  await expect(page).toHaveURL("/account#sign-in");
  await expect(page.getByRole("tab", { name: "Ways to sign in" })).toHaveAttribute("aria-selected", "true");
  await expect(page.getByRole("button", { name: `Remove ${address}` })).toBeVisible();

  const other = await browser.newPage();
  await signIn(other, address, 2);
  await expect(other.getByRole("heading", { name: "Hello, Robin" })).toBeVisible();
  await other.close();

  await page.getByRole("button", { name: "Remove Discord" }).click();
  await expect(page.getByText("Discord removed.")).toBeVisible();
  await expect(page.getByText("Your only way in")).toBeVisible();
  await expect(page.getByRole("link", { name: "Add Discord" })).toBeVisible();
});

test("Discord that belongs to someone else is refused", async ({ page, address, browser }) => {
  const id = discordId();
  const other = await browser.newPage();
  await other.goto("/");
  await signInWithDiscord(other, id);
  await chooseName(other, "Sam");
  await other.close();

  await signIn(page, address);
  await chooseName(page, "Robin");
  await page.getByRole("link", { name: "Robin" }).click();
  await page.getByRole("tab", { name: "Ways to sign in" }).click();
  await page.getByRole("link", { name: "Add Discord" }).click();
  await page.getByLabel("Discord ID").fill(id);
  await page.getByRole("button", { name: "Authorize" }).click();
  await expect(page.getByText("already belongs to another account")).toBeVisible();
  await expect(page.getByText("Your only way in")).toBeVisible();
});

test("a link that adds an address needs the account that asked", async ({ page, address, browser }) => {
  await signIn(page, address);
  await chooseName(page, "Robin");
  await page.goto("/account#sign-in");
  const extra = `extra-${address}`;
  await page.getByLabel("Add an email address").fill(extra);
  await page.getByRole("button", { name: "Email a link to it" }).click();
  const link = await linkSentTo(extra);

  const stranger = await browser.newPage();
  await stranger.goto(link);
  await expect(stranger.getByText("You aren't signed in on this device")).toBeVisible();
  await expect(stranger.getByRole("button", { name: "Add address" })).toHaveCount(0);
  await stranger.close();
});

test("a new name shows everywhere, and unusable ones are explained", async ({ page, address }) => {
  await signIn(page, address);
  await chooseName(page, "Robin");
  await page.getByRole("link", { name: "Robin" }).click();
  const name = page.getByLabel("The name other players see");
  await expect(name).toHaveValue("Robin");
  await name.fill("  ");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByText("Enter a name.")).toBeVisible();
  await name.fill(" Sam ");
  await page.getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.getByText("Saved.")).toBeVisible();
  await expect(name).toHaveValue("Sam");
  await expect(page.getByRole("banner")).toContainText("Sam");
});

test("pronouns are optional, and can be taken back", async ({ page, address }) => {
  await signIn(page, address);
  await chooseName(page, "Robin");
  await page.goto("/account");
  const pronouns = page.getByLabel(/^Pronouns/);
  const save = page.getByRole("button", { name: "Save", exact: true });
  await expect(pronouns).toHaveValue("");
  for (const [typed, kept] of [[" they/them ", "they/them"], [" ", ""]]) {
    await pronouns.fill(typed);
    await save.click();
    await expect(pronouns).toHaveValue(kept);
    await expect(page.getByText("Saved.")).toBeVisible();
    await page.reload();
    await expect(pronouns).toHaveValue(kept);
    await expect(page.getByLabel("The name other players see")).toHaveValue("Robin");
  }
});

test("devices can be signed out one by one or all together", async ({ page, address, browser }) => {
  await signIn(page, address);
  await chooseName(page, "Robin");
  const phone = await browser.newPage({ userAgent: "Mozilla/5.0 (iPhone) Version/18.0 Safari/604.1" });
  const signInOnPhone = async (count: number) => {
    await signIn(phone, address, count);
    await expect(phone.getByRole("heading", { name: "Hello, Robin" })).toBeVisible();
  };
  await signInOnPhone(2);
  await page.goto("/account#devices");
  await page.getByRole("button", { name: "Sign out Safari on iPhone" }).click();
  await expect(page.getByText("Safari on iPhone signed out.")).toBeVisible();
  await phone.reload();
  await expect(phone.getByRole("heading", { name: "Sign in or sign up" })).toBeVisible();

  await signInOnPhone(3);
  await page.getByRole("button", { name: "Sign out of every device" }).click();
  await expect(page.getByRole("heading", { name: "Sign in or sign up" })).toBeVisible();
  await phone.reload();
  await expect(phone.getByRole("heading", { name: "Sign in or sign up" })).toBeVisible();
  await phone.close();
});

test("deleting an account removes it for good", async ({ page, address }) => {
  await signIn(page, address);
  await chooseName(page, "Robin");
  await page.goto("/account#delete");
  const remove = page.getByRole("button", { name: "Delete my account for good" });
  await expect(remove).toBeHidden();
  await page.getByText("What deleting does").click();
  await expect(page.getByText("Nobody can bring it back")).toBeVisible();
  await remove.click();
  await expect(page.getByRole("heading", { name: "Your account is deleted" })).toBeVisible();

  await signIn(page, address, 2);
  await expect(page.getByRole("heading", { name: "What should we call you?" })).toBeVisible();
});

test("deleting long after signing in asks for a new sign-in", async ({ page, address }) => {
  await signIn(page, address);
  await chooseName(page, "Robin");
  await page.goto("/account#delete");
  // The server's side of this is tested in tests/delete_account.rs.
  await page.route("**/api/me", (route) =>
    route.fulfill({
      status: 401,
      json: { code: "fresh_sign_in_needed", message: "Sign in again to confirm this." },
    }),
  );
  await page.getByText("What deleting does").click();
  await page.getByRole("button", { name: "Delete my account for good" }).click();
  await page.getByRole("button", { name: "Sign in again" }).click();
  await expect(page).toHaveURL("/account");
  await expect(page.getByRole("heading", { name: "Sign in or sign up" })).toBeVisible();
});

test("the profile is changed without leaving a game, and others see it at once", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address);
  const wes = await guest("Wes");
  await wes.goto(`/sessions/${code}`);
  await page.getByRole("button", { name: "Settings" }).click();
  const settings = page.getByRole("dialog", { name: "Settings" });
  await settings.getByRole("tab", { name: "Profile" }).click();
  await expect(settings.getByLabel("The name other players see")).toHaveValue("Robin");
  await settings.getByLabel("The name other players see").fill("Morgan");
  await settings.getByLabel(/^Pronouns/).fill("she/her");
  await settings.getByRole("button", { name: "Save", exact: true }).click();
  await expect(settings.getByText("Saved.")).toBeVisible();
  await expect(settings.getByText("Others see it in your square while your camera is off, and at night.")).toBeVisible();
  // How they sign in is on the account page, beside the game.
  const account = settings.getByRole("link", { name: "your account page" });
  await expect(account).toHaveAttribute("href", "/account");
  await expect(account).toHaveAttribute("target", "_blank");
  await page.keyboard.press("Escape");
  for (const them of [page, wes]) {
    await expect(them.getByRole("list", { name: "Storytellers" })).toContainText("Morgan");
    await expect(them.getByRole("list", { name: "Storytellers" })).toContainText("she/her");
  }
});

test("what every game uses is on the account page too", async ({ page, address }) => {
  await member(page, address);
  await page.goto("/account#in-every-game");
  const duplicates = page.getByLabel("Allow duplicate reminder tokens");
  await expect(duplicates).toBeEnabled();
  await expect(duplicates).not.toBeChecked();
  await duplicates.check();
  await expect(duplicates).toBeEnabled();
  // Key hints need hotkeys.
  await page.getByLabel("Use hotkeys").uncheck();
  await expect(page.getByLabel("Show keys on buttons")).toBeDisabled();
  await expect(page.getByLabel("Show keys on buttons")).toBeChecked();
  await expect(page.getByLabel("Use hotkeys")).toBeEnabled();
  await page.getByLabel("Use hotkeys").check();
  await expect(page.getByLabel("Show keys on buttons")).toBeEnabled();
  await expect(page.getByLabel("Show keys on buttons")).toBeChecked();

  await page.goto("/");
  await createSession(page);
  await page.getByRole("button", { name: "Settings" }).click();
  const settings = page.getByRole("dialog", { name: "Settings" });
  await settings.getByRole("tab", { name: "Game" }).click();
  await expect(settings.getByLabel("Allow duplicate reminder tokens")).toBeChecked();
  await settings.getByRole("tab", { name: "Storyteller" }).click();
  await settings.getByLabel("Count down from 3 first").setChecked(false);
  await page.keyboard.press("Escape");

  await page.goto("/account#in-every-game");
  await expect(page.getByLabel("Count down from 3 first")).not.toBeChecked();
  await expect(page.getByLabel("Allow duplicate reminder tokens")).toBeChecked();
  await expectAccessible(page);
});

test("a slow save keeps the other settings usable, and every change is kept", async ({ page, address }) => {
  await member(page, address);
  await page.goto("/account#in-every-game");
  let saves = 0;
  page.on("response", (answer) => {
    if (answer.url().endsWith("/api/me/preferences") && answer.request().method() === "PATCH") saves++;
  });
  await page.route("**/api/me/preferences", async (route) => {
    if (route.request().method() === "PATCH") await new Promise((done) => setTimeout(done, 1500));
    await route.continue();
  });
  const [bluffs, night] = [page.getByLabel("Show the bluffs tray"), page.getByLabel("Night order beside each token")];
  await expect(bluffs).toBeEnabled();
  await bluffs.check();
  // While that is on its way, nothing else waits.
  await expect(night).toBeEnabled();
  await night.check();
  await expect(bluffs).toBeEnabled();
  // The second waited for the first, and then took both.
  await expect.poll(() => saves).toBe(2);
  await page.unrouteAll({ behavior: "wait" });
  await page.reload();
  await expect(bluffs).toBeChecked();
  await expect(night).toBeChecked();
});
