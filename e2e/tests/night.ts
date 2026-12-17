// Where things are in the storytellers' tray and on a player's screen.
import type { Page } from "@playwright/test";

export const tray = (page: Page) =>
  page.getByRole("group", { name: "This game" }).getByRole("button", { name: /^Night messages/ });
export const pane = (page: Page) => page.getByRole("region", { name: "Night messages" });
export const list = (page: Page) => pane(page).getByRole("region", { name: "Messages", exact: true });
export const to = (page: Page, name: string) =>
  pane(page).getByRole("group", { name: "To", exact: true }).getByRole("button", { name, exact: true });
export const preset = (page: Page, name: string) => pane(page).getByLabel("Presets", { exact: true }).selectOption(name);
export const add = (page: Page, name: string) => pane(page).getByLabel("Add", { exact: true }).selectOption(name);
export const send = (page: Page) => pane(page).getByRole("button", { name: "Send", exact: true });
export const notice = (page: Page) => page.getByRole("button", { name: /from the storyteller$/ });
export const dialog = (page: Page) => page.getByRole("dialog", { name: "Night messages" });
