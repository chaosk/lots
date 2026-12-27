// Getting into someone's session, sitting down, and being kept out.
// FR-001 to FR-006, FR-022, FR-038 of specs/003-remote-sessions.
import { EIGHT, sessionFor, seat } from "./board";
import { expect, linkSentTo, test } from "./support";

test("people come in by link or code, and sit down", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, ["Seat 1", "Seat 2"]);
  const [cy, dee] = [await guest("Cy"), await guest("Dee")];
  await cy.goto(`/sessions/${code}`);
  // Nothing to enter but the code, however it is typed.
  await dee.getByLabel("Code from the storyteller").fill(` ${code.toUpperCase().replace("-", " ")}`);
  await dee.getByRole("button", { name: "Enter", exact: true }).click();
  await dee.waitForURL(`/sessions/${code}`);

  // They watch first, without anything to change.
  for (const them of [cy, dee]) {
    await expect(them.getByText("Select an empty seat to sit down")).toBeVisible();
    await expect(them.getByRole("button", { name: "Setup", exact: true })).toHaveCount(0);
    await expect(them.getByRole("button", { name: "Go to night" })).toHaveCount(0);
    await expect(them.getByRole("button", { name: "First night" })).toHaveCount(0);
  }
  await seat(cy, "Seat 2").click();
  for (const them of [page, cy, dee]) await expect(seat(them, "Cy")).toBeVisible();
  await expect(seat(cy, "Cy")).toHaveAttribute("aria-label", /^Cy, your seat/);
  await expect(seat(dee, "Cy")).not.toHaveAttribute("aria-label", /sit here/);
  await expect(page.locator(".standing")).toContainText("1 watching");

  // A seat that is taken says who has it, and can't be had.
  await seat(dee, "Cy").click();
  await expect(seat(dee, "Cy")).toHaveAttribute("aria-pressed", "false");
  await dee.keyboard.press("Escape");
  await seat(dee, "Seat 1").click();
  await expect(seat(cy, "Dee")).toBeVisible();

  await seat(dee, "Dee").click();
  await dee.getByRole("button", { name: "Leave your seat" }).click();
  await expect(dee.getByText("Select an empty seat to sit down")).toBeVisible();
  // The seat has its number again.
  await expect(seat(cy, "Seat 1")).toHaveAttribute("aria-label", /empty/);
});

test("someone new gets to the session after signing up, and learns only the link's preview before", async ({
  page,
  address,
  browser,
  extraHTTPHeaders,
}) => {
  const code = await sessionFor(page, address, EIGHT);
  const context = await browser.newContext({ extraHTTPHeaders });
  const them = await context.newPage();
  await them.goto(`/sessions/${code}`);
  await expect(them.getByRole("heading", { name: "Sign in or sign up" })).toBeVisible();
  // Only what chat apps show for the link (FR-069): no names and no board.
  const before = await them.content();
  for (const name of EIGHT) expect(before).not.toMatch(new RegExp(`\\b${name}\\b`));
  await expect(them.locator("[data-seat]")).toHaveCount(0);
  await them.getByLabel("Email address").fill(`new-${address}`);
  await them.getByRole("button", { name: "Email me a link" }).click();
  await expect(them.getByRole("heading", { name: "Check your email" })).toBeVisible();
  await them.goto(await linkSentTo(`new-${address}`));
  await them.getByRole("button", { name: "Sign in" }).click();
  await them.getByLabel("Display name").fill("Nell");
  await them.getByRole("button", { name: "Continue" }).click();
  await expect(seat(them, "Hal")).toBeVisible();
  expect(new URL(them.url()).pathname).toBe(`/sessions/${code}`);
  await context.close();
});

test("a storyteller removes someone, and lets them back in", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, ["Seat 1", "Seat 2"]);
  const cy = await guest("Cy");
  await cy.goto(`/sessions/${code}`);
  await seat(cy, "Seat 1").click();
  await expect(seat(page, "Cy")).toBeVisible();

  const session = page.getByRole("dialog", { name: "This session" });
  await page.getByRole("button", { name: /^Session,/ }).click();
  await session.getByRole("button", { name: "Remove from the session: Cy" }).click();
  await expect(cy.getByRole("heading", { name: "You were removed from this session" })).toBeVisible();
  await expect(seat(page, "Seat 1")).toHaveAttribute("aria-label", /^Seat 1, no character/);
  await cy.goto(`/sessions/${code}`);
  await expect(cy.getByRole("heading", { name: "You were removed from this session" })).toBeVisible();
  await session.getByRole("button", { name: "Let Cy back in" }).click();
  await expect(session.getByRole("button", { name: "Let Cy back in" })).toHaveCount(0);
  await cy.goto(`/sessions/${code}`);
  await expect(cy.getByText("Select an empty seat to sit down")).toBeVisible();
});

test("a new code replaces the old one, and everyone stays", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, ["Seat 1"]);
  const cy = await guest("Cy");
  await cy.goto(`/sessions/${code}`);
  await expect(seat(cy, "Seat 1")).toBeVisible();

  await page.getByRole("button", { name: /^Session,/ }).click();
  const session = page.getByRole("dialog", { name: "This session" });
  await session.getByRole("button", { name: "Change the code" }).click();
  await session.getByRole("button", { name: "Make one up" }).click();
  const renewed = await session.getByLabel("New code").inputValue();
  await session.getByRole("button", { name: "Change", exact: true }).click();
  await expect(session.getByText("Code changed.")).toBeVisible();
  for (const them of [page, cy]) await expect.poll(() => new URL(them.url()).pathname).toBe(`/sessions/${renewed}`);
  await cy.reload();
  await expect(seat(cy, "Seat 1")).toBeVisible();

  const dee = await guest("Dee");
  await dee.goto(`/sessions/${code}`);
  await expect(dee.getByRole("heading", { name: "There's no session here" })).toBeVisible();
  await dee.goto(`/sessions/${renewed}`);
  await expect(seat(dee, "Seat 1")).toBeVisible();
});

test("two people who want the same seat don't both get it", async ({ page, address, guest }) => {
  const code = await sessionFor(page, address, ["Seat 1"]);
  const people = [await guest("Cy"), await guest("Dee")];
  for (const them of people) {
    await them.goto(`/sessions/${code}`);
    await expect(seat(them, "Seat 1")).toBeVisible();
  }
  await Promise.all(people.map((them) => seat(them, "Seat 1").click({ noWaitAfter: true })));
  await expect(seat(page, "Seat 1")).toHaveCount(0);
  const sitting = async () => Promise.all(people.map((them) => them.locator(".seat.own").count()));
  await expect.poll(async () => (await sitting()).sort()).toEqual([0, 1]);
});
