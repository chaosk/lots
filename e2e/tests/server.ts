import { type ChildProcess, spawn } from "node:child_process";
import { fileURLToPath } from "node:url";
import { test as base } from "./support";

const root = fileURLToPath(new URL("../..", import.meta.url));

/** A LOTS server of the test's own, which it may stop as rudely as it likes. */
export class Server {
  readonly url: string;
  private readonly database: string;
  private process?: ChildProcess;
  private readonly settings: Record<string, string>;

  constructor(index: number, settings: Record<string, string> = {}) {
    this.settings = settings;
    this.url = `http://127.0.0.1:${4110 + index}`;
    this.database = `lots_e2e_crash_${index}`;
  }

  /** Starts with an empty database, or the one it had before it stopped. */
  async start(empty = false) {
    const env = {
      ...process.env,
      DATABASE_URL: `postgres://lots:lots@127.0.0.1:5433/${this.database}`,
      LOTS_PUBLIC_URL: this.url,
      LOTS_LISTEN: new URL(this.url).host,
      LOTS_SMTP_URL: "smtp://127.0.0.1:1025",
      LOTS_MAIL_FROM: "LOTS <lots@localhost>",
      LOTS_TRUSTED_PROXIES: "127.0.0.0/8",
      LEPTOS_OUTPUT_NAME: "lots",
      LEPTOS_SITE_ROOT: `${process.env.LOTS_E2E_BUILD}/site`,
      LOTS_DISCORD_CLIENT_ID: "",
      LOTS_DISCORD_CLIENT_SECRET: "",
      LOTS_GUESTS: "",
      ...this.settings,
    };
    const [command, args] = empty ? ["e2e/serve", [this.database]] : [`${process.env.LOTS_E2E_BUILD}/lots`, []];
    this.process = spawn(command as string, args as string[], { cwd: root, env, stdio: "ignore" });
    for (let tries = 0; tries < 100; tries++) {
      const ready = await fetch(`${this.url}/readyz`).then((answer) => answer.ok, () => false);
      if (ready) return;
      await new Promise((later) => setTimeout(later, 100));
    }
    // Left running, it would answer in place of the next test's server.
    await this.kill();
    throw new Error("the server didn't start");
  }

  /** Pulls the plug: the process gets no chance to finish anything. */
  async kill() {
    const running = this.process;
    if (!running || running.exitCode !== null || running.signalCode !== null) return;
    const gone = new Promise((done) => running.once("exit", done));
    running.kill("SIGKILL");
    await gone;
  }
}

export const test = base.extend<{ settings: Record<string, string>; server: Server }>({
  /** What this server does differently. */
  settings: [{}, { option: true }],
  server: async ({ settings }, use, info) => {
    const server = new Server(info.parallelIndex, settings);
    await server.start(true);
    await use(server);
    await server.kill();
  },
  baseURL: async ({ server }, use) => use(server.url),
});
