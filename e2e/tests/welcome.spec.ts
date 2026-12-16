import { chooseName, expect, signIn, test } from "./support";

const welcome = "What should we call you?";

test("a new person chooses a name before anything else", async ({ page, address }) => {
  await signIn(page, address);
  await expect(page.getByRole("heading", { name: welcome })).toBeVisible();

  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.getByRole("main").getByRole("alert")).not.toBeEmpty();

  await chooseName(page, "Robin");
  await expect(page.getByRole("banner")).toContainText("Robin");
  await page.reload();
  await expect(page.getByRole("heading", { name: "Hello, Robin" })).toBeVisible();
});

test("leaving before choosing a name asks again on return", async ({ page, address, context }) => {
  await signIn(page, address);
  await expect(page.getByRole("heading", { name: welcome })).toBeVisible();
  await page.close();

  const later = await context.newPage();
  await later.goto("/");
  await expect(later.getByRole("heading", { name: welcome })).toBeVisible();
  await chooseName(later, "Robin");
});

test("a name made of markup stays text", async ({ page, address }) => {
  const name = "</script><img src=x onerror=1>";
  await signIn(page, address);
  await chooseName(page, name);
  await page.reload();
  await expect(page.getByRole("heading", { name: `Hello, ${name}` })).toBeVisible();
  await expect(page.locator("img")).toHaveCount(0);
});

test("the longest name fits the screen", async ({ page, address }) => {
  await signIn(page, address);
  await chooseName(page, "W".repeat(40));
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
});

test("what was typed before the page woke up is kept", async ({ page, address }) => {
  let wake = () => {};
  const held = new Promise<void>((resolve) => (wake = resolve));
  await page.route("**/*.wasm", async (route) => {
    await held;
    await route.continue();
  });
  const send = page.getByRole("button", { name: "Email me a link" });
  await page.goto("/");
  await page.getByLabel("Email address").fill(address);
  await expect(send).toBeDisabled();
  wake();
  await send.click();
  await expect(page.getByRole("status")).toContainText(address);

  // Going back to the form keeps the address too.
  await page.getByRole("button", { name: "Use another address" }).click();
  await expect(page.getByLabel("Email address")).toHaveValue(address);
});
