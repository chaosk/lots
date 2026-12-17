// Night messages: the window of a player, for the storytellers and for themselves.
import { expect, type Page } from "@playwright/test";
import { choose, seat } from "./board";

export const messages = (page: Page) => page.getByRole("dialog", { name: "Night messages" });
export const said = (page: Page) => messages(page).getByRole("log", { name: "Messages" }).getByRole("article");
export const draft = (page: Page) => messages(page).getByRole("group", { name: "Message", exact: true });
/** One of the buttons that add a part: an answer, a number, or a choice. */
export const part = (page: Page, name: string) =>
  messages(page).getByRole("group", { name: "Add", exact: true }).getByRole("button", { name, exact: true });
export const ready = (page: Page, name: string) =>
  messages(page).getByRole("group", { name: "Ready messages" }).getByRole("button", { name, exact: true });
export const send = (page: Page) => messages(page).getByRole("button", { name: "Send", exact: true });
/** What the mark on a token says, which is also in its name. */
export const told = (page: Page, name: string, says: RegExp) =>
  expect(seat(page, name)).toHaveAttribute("aria-label", says);
export const SENT = /night message sent/;
export const UNDERSTOOD = /understood the night message/;
export const ANSWERED = /new answer/;

/** Opens a player's window from their token. */
export async function wake(page: Page, name: string) {
  // A mark on the token is in the way of it, and opens the window itself.
  const mark = page.getByRole("button", { name: `${name}: night messages` });
  if (await mark.isVisible()) {
    await mark.click();
  } else {
    await choose(page, name);
    await page.getByRole("button", { name: /^Wake/ }).click();
  }
  await expect(messages(page).getByRole("heading", { level: 2 })).toHaveText(`Wake ${name}`);
}

export async function write(page: Page, text: string) {
  await part(page, "Custom").click();
  await messages(page).getByRole("textbox", { name: "Your own words" }).fill(text);
  await messages(page).getByRole("button", { name: "Add", exact: true }).click();
}

/** Closes the window the way a keyboard does. */
export async function close(page: Page) {
  await page.keyboard.press("Escape");
  await expect(messages(page)).toBeHidden();
}
