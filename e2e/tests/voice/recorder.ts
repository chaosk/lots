// Keeps everything that a page gets from LiveKit and from LOTS, so that a test can
// look for what its player could have found out with other software.
import type { Page } from "@playwright/test";
import { SignalResponse } from "@livekit/protocol";

type Log = {
  messages: { at: number; livekit: boolean; body: string }[];
  frames: { at: number; stream: string; kind: string; size: number; level: number | null }[];
};
type Recorded = Window & { recorded: Log };

function recorder() {
  const log: Log = { messages: [], frames: [] };
  Object.assign(window, { recorded: log });
  const Socket = WebSocket;
  window.WebSocket = class extends Socket {
    constructor(...args: ConstructorParameters<typeof WebSocket>) {
      super(...args);
      const livekit = this.url.includes("/rtc");
      this.addEventListener("message", async ({ data }) => {
        const at = Date.now();
        if (typeof data === "string") return log.messages.push({ at, livekit, body: data });
        const bytes = new Uint8Array(data instanceof Blob ? await data.arrayBuffer() : data);
        log.messages.push({ at, livekit, body: btoa(String.fromCharCode(...bytes)) });
      });
    }
  };
  type Encoded = { data: ArrayBuffer; getMetadata(): { audioLevel?: number } };
  type Streams = { readable: ReadableStream<Encoded>; writable: WritableStream<Encoded> };
  const Connection = RTCPeerConnection;
  window.RTCPeerConnection = class extends Connection {
    constructor(config?: RTCConfiguration) {
      super({ ...config, encodedInsertableStreams: true } as RTCConfiguration);
      const streams = new Map<RTCRtpReceiver, string>();
      this.addEventListener("track", ({ receiver, track, streams: [stream] }) => {
        const known = streams.has(receiver);
        // LiveKit names them "participant|track".
        streams.set(receiver, stream?.id.split("|")[0] ?? "");
        if (known) return;
        const { readable, writable } = (receiver as unknown as { createEncodedStreams(): Streams }).createEncodedStreams();
        const keep = new TransformStream<Encoded, Encoded>({
          transform(frame, next) {
            const level = frame.getMetadata().audioLevel ?? null;
            log.frames.push({ at: Date.now(), stream: streams.get(receiver)!, kind: track.kind, size: frame.data.byteLength, level });
            next.enqueue(frame);
          },
        });
        void readable.pipeThrough(keep).pipeTo(writable);
      });
    }
    setConfiguration(config: RTCConfiguration) {
      super.setConfiguration({ ...config, encodedInsertableStreams: true } as RTCConfiguration);
    }
  };
}

/** From the next time this page loads. */
export const record = (page: Page) => page.addInitScript(recorder);

/** What came, with the names that accounts have instead of LiveKit's. */
export async function recorded(page: Page) {
  const log = await page.evaluate(() => (window as unknown as Recorded).recorded);
  const names = new Map<string, string>();
  const signals = log.messages.filter((one) => one.livekit).map(({ at, body }) => {
    const { message } = SignalResponse.fromBinary(Buffer.from(body, "base64"));
    const people =
      message.case === "join" ? message.value.otherParticipants : message.case === "update" ? message.value.participants : [];
    for (const one of people) names.set(one.sid, one.identity);
    return { at, kind: message.case };
  });
  const frames = log.frames.map((one) => ({ ...one, who: names.get(one.stream) }));
  const lots = log.messages.filter((one) => !one.livekit);
  return { signals, frames, lots };
}
