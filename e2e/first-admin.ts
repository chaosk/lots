import { randomUUID } from "node:crypto";
import { main } from "./playwright.config";
import { linkSentTo } from "./tests/support";

/** Gives the main test server an admin, so that no test's person becomes one. */
export default async function firstAdmin() {
  const address = `first-${randomUUID()}@example.test`;
  const post = async (path: string, body: object) => {
    const response = await fetch(`${main}${path}`, {
      method: "POST",
      headers: { "Content-Type": "application/json", Origin: main },
      body: JSON.stringify(body),
    });
    if (!response.ok) throw new Error(`${path}: ${response.status} ${await response.text()}`);
  };
  await post("/api/auth/email", { address });
  const code = new URL(await linkSentTo(address)).hash.slice(1);
  await post("/api/auth/email/confirm", { code });
}
