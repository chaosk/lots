// What the tests about voice share. They use a real LiveKit, and microphones that
// make a sound only when a test says so.
import { expect, type Page } from "@playwright/test";
import { EIGHT, seat, sessionFor, sitDown } from "../board";

/** A quiet room in place of this page's microphone, in which `say` makes a sound. */
function pretendMicrophone() {
  // On the prototype, because WebKit forgets what is set on `mediaDevices` itself.
  const real = MediaDevices.prototype.getUserMedia;
  MediaDevices.prototype.getUserMedia = async function (wanted) {
    if (!wanted?.audio) return real.call(this, wanted);
    if ("refused" in window) throw new DOMException("no", "NotAllowedError");
    const context = new AudioContext();
    const out = context.createMediaStreamDestination();
    const voice = new GainNode(context, { gain: 0 });
    const tone = new OscillatorNode(context, { frequency: 440 });
    tone.connect(voice).connect(out);
    tone.start();
    const noise = context.createBuffer(1, context.sampleRate, context.sampleRate);
    const samples = noise.getChannelData(0);
    for (let at = 0; at < samples.length; at++) samples[at] = (Math.random() - 0.5) * 0.002;
    const room = new AudioBufferSourceNode(context, { buffer: noise, loop: true });
    room.connect(out);
    room.start();
    Object.assign(window, { say: (loud: number) => (voice.gain.value = loud) });
    return out.stream;
  };
}

/** Comes back with that microphone, having tried it before. */
export async function ready(page: Page, tried = true) {
  await page.addInitScript(pretendMicrophone);
  await page.evaluate((tried) => {
    localStorage.setItem("lots-voice", JSON.stringify({ checked: tried, looked: tried }));
  }, tried);
  await page.reload();
  await expect(page.locator("[data-seat]").first()).toBeVisible();
  await expect(button(page, "Microphone")).toBeEnabled();
}

/** A storyteller and some players, in the seats of Ada, Bo, Cy and so on. */
export async function gather(page: Page, address: string, guest: (name: string) => Promise<Page>, names: string[]) {
  const code = await sessionFor(page, address, EIGHT);
  const players = await sitDown(page, code, guest, names, EIGHT);
  await Promise.all([page, ...players].map((one) => ready(one)));
  return { code, players };
}

/** A spectator, who has no microphone to wait for. */
export async function watch(page: Page, code: string) {
  await page.goto(`/sessions/${code}`);
  await expect(page.locator("[data-seat]").first()).toBeVisible();
  // Any press lets the browser play sounds.
  await page.locator("main").click({ position: { x: 5, y: 5 } });
}

export const button = (page: Page, name: "Microphone" | "Camera") => page.getByRole("button", { name, exact: true });

export async function turn(page: Page, what: "Microphone" | "Camera", on: boolean) {
  const pressed = String(on);
  if ((await button(page, what).getAttribute("aria-pressed")) !== pressed) await button(page, what).click();
  await expect(button(page, what)).toHaveAttribute("aria-pressed", pressed);
}

export const say = (page: Page, on: boolean, loud = 0.5) =>
  page.evaluate((loud) => (window as unknown as { say(loud: number): void }).say(loud), on ? loud : 0);

export const me = (page: Page) =>
  page.evaluate(() => JSON.parse(document.getElementById("lots-state")!.textContent!).me.id as string);

/** How loud someone is in this page's loudspeakers during the next moment. */
async function loudness(page: Page, who: Page) {
  return page.evaluate(async (who) => {
    // At night there is one for the circle and one for a private chat.
    const players = [...document.querySelectorAll<HTMLAudioElement>(`audio[data-who="${who}"]`)];
    const context = new AudioContext();
    const listener = context.createAnalyser();
    for (const player of players) {
      if (!player.srcObject || player.muted || player.paused) continue;
      const volume = new GainNode(context, { gain: player.volume });
      context.createMediaStreamSource(player.srcObject as MediaStream).connect(volume).connect(listener);
    }
    const heard = new Float32Array(listener.fftSize);
    let loudest = 0;
    for (let moment = 0; moment < 20; moment++) {
      await new Promise((next) => setTimeout(next, 25));
      listener.getFloatTimeDomainData(heard);
      loudest = Math.max(loudest, ...heard.map(Math.abs));
    }
    await context.close();
    return loudest;
  }, await me(who));
}

export const hears = async (page: Page, who: Page) =>
  expect.poll(() => loudness(page, who), { timeout: 15_000 }).toBeGreaterThan(0.1);

/** Not now, and not a little later either. */
export async function hearsNothingOf(page: Page, who: Page) {
  await expect.poll(() => loudness(page, who), { timeout: 10_000 }).toBeLessThan(0.01);
  expect(await loudness(page, who)).toBeLessThan(0.01);
}

/** The picture at someone's seat, once it moves. */
export async function seesAt(page: Page, name: string) {
  const picture = seat(page, name).locator("video");
  await expect.poll(() => picture.evaluate((video: HTMLVideoElement) => video.videoWidth), { timeout: 15_000 }).toBeGreaterThan(0);
}

export const seesNobodyAt = (page: Page, name: string) => expect(seat(page, name).locator("video")).toHaveCount(0);

export async function openVoice(page: Page) {
  const tray = page.locator(".tray").getByRole("button", { name: /^Voice/ });
  if ((await tray.getAttribute("aria-expanded")) !== "true") await tray.click();
  return page.getByRole("region", { name: "Voice" });
}

/** The session's details, with everyone in it and what can be done about their voice. */
export async function openSession(page: Page) {
  const dialog = page.getByRole("dialog", { name: "This session" });
  if (!(await dialog.isVisible())) await page.getByRole("button", { name: /^Session,/ }).click();
  return dialog;
}

/** Someone's line in the session's list of people. */
export const personIn = async (page: Page, name: string) =>
  (await openSession(page)).locator(".people li").filter({ has: page.getByText(name, { exact: true }) });

/** Goes to a location or a chat in the list. */
export async function go(page: Page, where: string) {
  await (await openVoice(page)).getByRole("button", { name: where }).click();
}

/** Back to the circle from any chat, with Backspace. */
export async function back(page: Page) {
  await page.locator("body").press("Backspace");
}

/** After Enter, the speech bubbles on someone's token. The cameras of a chat cover
 * the circle until they are made smaller. */
export async function ask(page: Page, name: string) {
  const smaller = page.getByRole("button", { name: "Smaller", exact: true });
  if (await smaller.isVisible()) await smaller.click();
  await page.locator("body").press("Enter");
  await page.getByRole("button", { name: `Voice chat with ${name}` }).click();
}
