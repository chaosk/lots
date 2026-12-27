// The only JavaScript in LOTS. It turns LiveKit and the browser's devices into a
// few calls and events, and decides nothing: that is for Rust, in
// `app/src/board/voice/`.
import {
  ConnectionQuality,
  DisconnectReason,
  LogLevel,
  Room,
  RoomEvent,
  Track,
  VideoPreset,
  setLogLevel,
} from "livekit-client";

setLogLevel(LogLevel.silent);

const SOUNDS = { echoCancellation: true, noiseSuppression: true, autoGainControl: true };
/** Someone who is elsewhere now is taken out by LOTS. This is for when it can't. */
const LEAVE_AFTER_MS = 2000;
const METER_MS = 80;
/** Whether this person hears nobody. */
let deaf = false;
/** Whether the browser holds back the sound until the page is pressed. */
let heldBack = false;
/** How often the numbers for debugging are counted, while they are shown. */
const NUMBERS_MS = 1000;
/** In decibels: what counts as hardly speaking, and as loud. */
const [QUIET, LOUD] = [-50, -15];

let tell = () => {};
const say = (event, more = {}) => tell(JSON.stringify({ event, ...more }));

let context;
const sounds = () => (context ??= new AudioContext({ latencyHint: "interactive" }));

/** iPhones ignore how loud an ordinary element should be. */
const ignoresVolume = (() => {
  const element = new Audio();
  element.volume = 0.5;
  return element.volume !== 0.5;
})();

// ---- This person's own devices ----

const microphone = { stream: null, source: null, gate: null, noise: { on: false, open: 0 } };
let camera = null;
/** How large and how often the camera's pictures are, as asked in the settings. */
let quality = { height: 720, rate: 30 };

async function openMicrophone(device) {
  const ctx = sounds();
  // Without a press just before, Safari answers this only once a microphone is open.
  ctx.resume().catch(() => {});
  const chosen = device ? { deviceId: { exact: device } } : {};
  const stream = await navigator.mediaDevices.getUserMedia({ audio: { ...SOUNDS, ...chosen } });
  if (!microphone.gate) {
    await ctx.audioWorklet.addModule("/voice-gate.js");
    microphone.gate = new AudioWorkletNode(ctx, "lots-gate", {
      channelCount: 1,
      channelCountMode: "explicit",
    });
    microphone.gate.port.postMessage(microphone.noise);
    microphone.gate.port.onmessage = ({ data }) => say("level", { level: data });
  }
  // Another microphone takes the place of the last one, behind the same gate.
  closeMicrophone();
  microphone.stream = stream;
  microphone.source = ctx.createMediaStreamSource(stream);
  microphone.source.connect(microphone.gate);
  stream.getAudioTracks()[0].onended = () => {
    closeMicrophone();
    say("microphoneGone");
  };
}

/** The mean power of what a meter heard last, from 0 to 1. */
function power(meter) {
  meter.listener.getFloatTimeDomainData(meter.samples);
  let sum = 0;
  for (const one of meter.samples) sum += one * one;
  return sum / meter.samples.length;
}

function closeMicrophone() {
  microphone.source?.disconnect();
  microphone.stream?.getTracks().forEach((track) => {
    track.onended = null;
    track.stop();
  });
  microphone.stream = microphone.source = null;
}

async function openCamera(device, height, rate) {
  quality = { height, rate };
  const chosen = device ? { deviceId: { exact: device } } : { facingMode: "user" };
  // Cameras that can't do it give what is nearest.
  const width = Math.round((height * 16) / 9);
  const picture = { width: { ideal: width }, height: { ideal: height }, frameRate: { ideal: rate } };
  const stream = await navigator.mediaDevices.getUserMedia({ video: { ...picture, ...chosen } });
  closeCamera();
  camera = stream;
  stream.getVideoTracks()[0].onended = () => {
    closeCamera();
    say("cameraGone");
  };
  showOwn();
  everywhere((conversation) => conversation.follow());
}

function closeCamera() {
  camera?.getTracks().forEach((track) => {
    track.onended = null;
    track.stop();
  });
  camera = null;
  showOwn();
  everywhere((conversation) => conversation.follow());
}

/**
 * How much a picture may take, by how many pixels a second it has. Smaller copies
 * go to those who show it small.
 */
function encoding(track) {
  const { width = 1280, height = 720, frameRate = quality.rate } = track.getSettings();
  const pixels = width * height * Math.min(frameRate, quality.rate);
  // About 1.7 Mb/s for 720p at 30, and at most 20 Mb/s.
  const maxBitrate = Math.round(Math.min(20e6, Math.max(300e3, pixels * 0.061)));
  return { maxBitrate, maxFramerate: quality.rate };
}

/**
 * The smaller copies sent besides the whole picture, for those who show it
 * smaller: as smooth as the whole one, and larger for larger pictures.
 */
function copies() {
  const lines = quality.height >= 2160 ? [540, 1080] : quality.height >= 1080 ? [360, 720] : [180, 360];
  return lines
    .filter((height) => height < quality.height)
    .map((height) => {
      const width = Math.round((height * 16) / 9);
      const bits = Math.round(Math.max(200e3, width * height * quality.rate * 0.061));
      return new VideoPreset(width, height, bits, quality.rate);
    });
}

// ---- Pictures on the page ----

/** Where each person's picture goes. `null` is one's own. */
const frames = new Map();

function frame(who, element) {
  const key = who ?? "";
  const all = frames.get(key) ?? new Set();
  all.add(element);
  frames.set(key, all);
  if (who) everywhere((conversation) => conversation.picture(who)?.attach(element));
  else element.srcObject = camera;
}

function unframe(who, element) {
  frames.get(who ?? "")?.delete(element);
  if (who) everywhere((conversation) => conversation.picture(who)?.detach(element));
  element.srcObject = null;
}

function showOwn() {
  for (const element of frames.get("") ?? []) element.srcObject = camera;
}

// ---- Conversations ----

/**
 * "here" is the main circle, a location or a chat. "aside" is a night chat.
 * "watch" is the main circle's cameras, by day from elsewhere: nothing is sent
 * there, nobody sees this person there, and no sound comes from it.
 */
const places = { here: null, aside: null, watch: null };
/** Goes up with every move, so that a slow one doesn't win over a later one. */
const turns = { here: 0, aside: 0, watch: 0 };
const leaving = new Set();
const volumes = new Map();

function everywhere(what) {
  for (const conversation of [places.here, places.aside, places.watch]) {
    if (conversation) what(conversation);
  }
}

class Conversation {
  speaks = false;
  /** Whether the others here are told that this person is muted. */
  muted = false;
  /** The status last told to the others here. */
  said = null;
  shows = false;
  hears = true;
  sound = null;
  published = {};
  /** What plays each person's sound. */
  players = new Map();
  speakers = [];
  /** How loud each of them is, as far as that was asked. */
  meters = new Map();
  measuring = null;
  /** The levels last told, so that silence isn't told again and again. */
  told = "";
  over = false;
  busy = Promise.resolve();

  constructor(name, looks = false) {
    this.name = name;
    /** Whether it is only for the cameras. Then it takes no sound at all. */
    this.looks = looks;
    this.hears = !looks;
    this.room = new Room({
      // A picture drawn 150 points wide on a 2x screen needs 300 pixels. Left
      // alone, LiveKit counts 2x screens as 1x and sends half of that.
      adaptiveStream: { pixelDensity: "screen" },
      dynacast: true,
      stopLocalTrackOnUnpublish: false,
      webAudioMix: ignoresVolume ? { audioContext: sounds() } : false,
      publishDefaults: { videoCodec: "vp8" },
    });
    const me = () => this.room.localParticipant.identity;
    this.room
      .on(RoomEvent.TrackSubscribed, (track, _, who) => {
        if (track.kind === Track.Kind.Audio) {
          this.silence(track);
          const element = track.attach();
          this.players.set(track, element);
          element.hidden = true;
          element.dataset.who = who.identity;
          element.muted = !this.hears;
          document.body.append(element);
          who.setVolume(volumes.get(who.identity) ?? 1);
        } else {
          for (const element of frames.get(who.identity) ?? []) track.attach(element);
          this.pictures();
        }
      })
      .on(RoomEvent.TrackUnsubscribed, (track) => {
        track.detach();
        this.silence(track);
        // It still counts as there while this runs.
        setTimeout(() => this.pictures());
      })
      .on(RoomEvent.TrackMuted, () => {
        this.pictures();
        this.status();
      })
      .on(RoomEvent.TrackUnmuted, () => {
        this.pictures();
        this.status();
      })
      .on(RoomEvent.TrackPublished, (publication) => {
        this.take(publication);
        this.status();
      })
      .on(RoomEvent.TrackUnpublished, () => this.status())
      .on(RoomEvent.ParticipantConnected, () => this.status())
      .on(RoomEvent.ParticipantDisconnected, () => this.status())
      .on(RoomEvent.ParticipantAttributesChanged, () => this.status())
      .on(RoomEvent.ConnectionQualityChanged, () => this.status())
      .on(RoomEvent.ActiveSpeakersChanged, (all) => {
        this.speakers = all.map((one) => one.identity);
        say("speaking", { conversation: this.name, who: this.speakers });
        this.measure();
      })
      .on(RoomEvent.AudioPlaybackStatusChanged, () => sayHeldBack())
      .on(RoomEvent.ParticipantPermissionsChanged, (_, who) => {
        if (who.identity === me()) this.follow();
      })
      .on(RoomEvent.LocalTrackUnpublished, ({ source, track }) => {
        // Not what has taken its place since.
        if (this.published[source] === track?.mediaStreamTrack) delete this.published[source];
        this.follow();
      })
      .on(RoomEvent.Reconnecting, () => say("shaky", { conversation: this.name }))
      .on(RoomEvent.Reconnected, () => say("connected", { conversation: this.name, again: true }))
      .on(RoomEvent.Disconnected, (reason) => {
        leaving.delete(this);
        if (!this.over) {
          this.end();
          const elsewhere = reason === DisconnectReason.DUPLICATE_IDENTITY;
          say("lost", { conversation: this.name, elsewhere });
        }
      });
  }

  /** When it only looks, only cameras. Otherwise LiveKit takes everything itself. */
  take(publication) {
    if (this.looks && publication.kind === Track.Kind.Video) publication.setSubscribed(true);
  }

  /** LiveKit may have let go of the element already, so it can't say which it was. */
  silence(track) {
    this.forget(this.players.get(track)?.dataset.who);
    this.players.get(track)?.remove();
    this.players.delete(track);
  }

  forget(who) {
    this.meters.get(who)?.source.disconnect();
    this.meters.delete(who);
  }

  meter(who) {
    const known = this.meters.get(who);
    if (known) return known;
    const own = who === this.room.localParticipant.identity;
    const track = [...this.players].find(([, element]) => element.dataset.who === who)?.[0];
    if (own ? !this.sound : !track) return undefined;
    const source = own
      ? new GainNode(sounds())
      : sounds().createMediaStreamSource(new MediaStream([track.mediaStreamTrack]));
    if (own) this.sound.gain.connect(source);
    const listener = new AnalyserNode(sounds(), { fftSize: 2048 });
    source.connect(listener);
    // Read many times a second, so it is made once.
    const samples = new Float32Array(listener.fftSize);
    const meter = { source, listener, samples, level: 0 };
    this.meters.set(who, meter);
    return meter;
  }

  /** From 0 to 1. It goes up at once and down slowly, as voices have gaps. */
  loudness(who) {
    // Before the first press there is no sound to measure, and browsers complain.
    const may = context || (navigator.userActivation?.hasBeenActive ?? false);
    if (may && !context) sounds().resume().catch(() => {});
    const meter = may ? this.meter(who) : undefined;
    if (!meter || context.state !== "running") return 0.5;
    const level = (10 * Math.log10(power(meter) + 1e-12) - QUIET) / (LOUD - QUIET);
    meter.level = Math.max(Math.min(level, 1), meter.level * 0.8, 0);
    return Math.round(meter.level * 20) / 20;
  }

  /** Right now, in decibels below full scale, without smoothing. */
  decibels(who) {
    if (!context || context.state !== "running") return null;
    const meter = this.meter(who);
    if (!meter) return null;
    return Math.max(10 * Math.log10(power(meter) + 1e-12), -120);
  }

  /** Levels and bits per second, from the browser's own counts. Only this page knows. */
  async count() {
    const me = this.room.localParticipant.identity;
    const pcs = this.room.engine?.pcManager;
    const transports = [pcs?.publisher, pcs?.subscriber].filter(Boolean);
    const reports = await Promise.all(
      transports.map((one) => one.getStats()?.catch(() => undefined)),
    );
    if (this.over) return;
    const whose = new Map();
    for (const who of this.room.remoteParticipants.values()) {
      for (const { track } of who.trackPublications.values()) {
        if (track) whose.set(track.mediaStreamTrack.id, who.identity);
      }
    }
    const people = {};
    const one = (who) =>
      (people[who] ??= { decibels: null, audio: null, video: null, buffer: null });
    // Which codec, and how large and how often the pictures are. With several
    // layers of one camera, the largest that is moving. Browsers leave out how
    // many a second while none come, as when nobody watches a layer, so that is 0.
    const looks = (into, stat, report) => {
      const codec = report.get(stat.codecId)?.mimeType?.split("/")[1]?.toLowerCase();
      if (codec) into[`${stat.kind}Codec`] = codec;
      if (stat.kind !== "video" || !stat.frameWidth) return;
      const fps = stat.framesPerSecond ?? 0;
      const moving = fps > 0;
      const before = into.fps > 0;
      const better = moving !== before ? moving : stat.frameWidth > (into.width ?? 0);
      if (into.width && !better) return;
      into.width = stat.frameWidth;
      into.height = stat.frameHeight;
      into.fps = fps;
    };
    const add = (who, kind, bits) => {
      if (!who || bits === null || (kind !== "audio" && kind !== "video")) return;
      one(who)[kind] = (one(who)[kind] ?? 0) + bits;
    };
    let [up, down, trip] = [null, null, null];
    const sent = { audio: null, video: null };
    const sum = (total, bits) => (bits === null ? total : (total ?? 0) + bits);
    reports.forEach((report, at) => {
      if (!report) return;
      const all = [...report.values()];
      // Chromium counts whole connections; the others only the pairs of addresses in use.
      const lines = all.some((stat) => stat.type === "transport")
        ? all.filter((stat) => stat.type === "transport")
        : all.filter((stat) => stat.type === "candidate-pair" && stat.nominated);
      for (const stat of all) {
        const key = `${this.name}/${at}/${stat.id}`;
        if (stat.type === "inbound-rtp") {
          const who = whose.get(stat.trackIdentifier);
          add(who, stat.kind, rate(key, stat.bytesReceived, stat.timestamp));
          if (who) looks(one(who), stat, report);
          // How long their sound waits here before it is played, lately.
          const waited = rate(`${key}/waited`, stat.jitterBufferDelay, stat.timestamp);
          const played = rate(`${key}/played`, stat.jitterBufferEmittedCount, stat.timestamp);
          if (who && stat.kind === "audio" && waited !== null && played) {
            one(who).buffer = (waited / played) * 1000;
          }
        } else if (stat.type === "outbound-rtp") {
          const bits = rate(key, stat.bytesSent, stat.timestamp);
          add(me, stat.kind, bits);
          looks(sent, stat, report);
          if (bits !== null && stat.kind in sent) sent[stat.kind] = (sent[stat.kind] ?? 0) + bits;
        } else if (stat.type === "candidate-pair" && stat.nominated && stat.currentRoundTripTime) {
          trip = Math.max(trip ?? 0, stat.currentRoundTripTime * 1000);
        }
      }
      for (const line of lines) {
        const key = `${this.name}/${at}/${line.id}`;
        up = sum(up, rate(`${key}/up`, line.bytesSent, line.timestamp));
        down = sum(down, rate(`${key}/down`, line.bytesReceived, line.timestamp));
      }
    });
    // One's own is what the camera gives, whether or not anyone is sent it.
    const own = this.published[Track.Source.Camera]?.getSettings();
    if (own?.width) Object.assign(one(me), { width: own.width, height: own.height, fps: own.frameRate });
    const listened = [...this.room.remoteParticipants.keys()];
    if (this.sound) listened.push(me);
    for (const who of listened) one(who).decibels = this.decibels(who);
    say("numbers", { conversation: this.name, people, up, down, trip, sent });
  }

  /**
   * How loud everyone this page hears is, as it hears them, so that Rust sees
   * speech start and stop at once. Those it can't measure are as loud as the
   * voice server's speakers. Only this page knows, and only changes are told.
   */
  measure() {
    if (this.over) {
      clearInterval(this.measuring);
      this.measuring = null;
      return;
    }
    this.measuring ??= setInterval(() => {
      const levels = {};
      const heard = [...this.room.remoteParticipants.keys()];
      if (this.sound) heard.push(this.room.localParticipant.identity);
      const running = context?.state === "running";
      for (const who of heard) {
        if (running && this.meter(who)) levels[who] = this.loudness(who);
      }
      for (const who of this.speakers) levels[who] ??= this.loudness(who);
      const told = JSON.stringify(levels);
      if (told === this.told) return;
      this.told = told;
      say("loudness", { conversation: this.name, levels });
    }, METER_MS);
  }

  /** Whether each of the others sends sound and pictures, hears anyone, and has a good line. */
  status() {
    if (this.over) return;
    const people = {};
    for (const one of this.room.remoteParticipants.values()) {
      const on = (source) => {
        const publication = one.getTrackPublication(source);
        return !!publication && !publication.isMuted;
      };
      const quality = one.connectionQuality;
      people[one.identity] = {
        microphone: on(Track.Source.Microphone),
        camera: on(Track.Source.Camera),
        deaf: one.attributes?.deaf === "1",
        held: one.attributes?.held === "1",
        muted: one.attributes?.muted === "1",
        poor: quality === ConnectionQuality.Poor || quality === ConnectionQuality.Lost,
      };
    }
    say("status", { conversation: this.name, people });
  }

  /** Tells the others whether this person hears nobody, chose to be muted, and
   * can't hear anyone yet. */
  sayDeaf() {
    if (this.over || this.looks) return;
    const attributes = { deaf: deaf ? "1" : "0", muted: this.muted ? "1" : "0", held: heldBack ? "1" : "0" };
    // Saying it again would still reach everyone here, just as night chats begin
    // and end, and so say who is in one.
    const said = JSON.stringify(attributes);
    if (said === this.said) return;
    this.said = said;
    this.room.localParticipant.setAttributes(attributes).catch(() => {});
  }

  mute(on) {
    if (this.muted === on) return;
    this.muted = on;
    this.sayDeaf();
  }

  pictures() {
    if (this.over) return;
    const who = [...this.room.remoteParticipants.values()]
      .filter((one) => this.picture(one.identity))
      .map((one) => one.identity);
    say("pictures", { conversation: this.name, who });
  }

  picture(who) {
    const publication = this.room.remoteParticipants
      .get(who)
      ?.getTrackPublication(Track.Source.Camera);
    return publication?.isMuted ? undefined : publication?.videoTrack;
  }

  /** Sends what it should and may, one change at a time. */
  follow() {
    this.busy = this.busy.then(() => this.catchUp()).catch(() => say("notSent"));
  }

  async catchUp() {
    if (this.over || this.room.state !== "connected") return;
    const me = this.room.localParticipant;
    const may = (source, kind) => {
      const sources = me.permissions?.canPublishSources ?? [];
      return me.permissions?.canPublish && (!sources.length || sources.includes(kind)) && source;
    };
    // Once it is there, silence is sent rather than nothing, so that nobody can
    // tell who turned it off, and when. 1 and 2 are LiveKit's camera and microphone.
    const { Microphone, Camera } = Track.Source;
    if (this.speaks && may(Microphone, 2) && !this.published[Microphone] && microphone.gate) {
      this.sound ??= this.output();
      this.published[Microphone] = this.sound.track;
      await me.publishTrack(this.sound.track, { source: Microphone });
    }
    const picture = this.shows && may(Camera, 1) ? camera?.getVideoTracks()[0] : undefined;
    const before = this.published[Camera];
    if (before && before !== picture) {
      delete this.published[Camera];
      await me.unpublishTrack(before);
    }
    if (picture && this.published[Camera] !== picture) {
      this.published[Camera] = picture;
      await me.publishTrack(picture, {
        source: Camera,
        videoEncoding: encoding(picture),
        videoSimulcastLayers: copies(),
      });
    }
  }

  output() {
    const gain = new GainNode(sounds(), { gain: this.speaks ? 1 : 0 });
    const out = new MediaStreamAudioDestinationNode(sounds(), { channelCount: 1 });
    microphone.gate.connect(gain).connect(out);
    return { gain, track: out.stream.getAudioTracks()[0] };
  }

  /** Only here. LiveKit isn't told. */
  speak(on) {
    this.speaks = on;
    if (this.sound) {
      const { gain } = this.sound.gain;
      const now = sounds().currentTime;
      gain.cancelScheduledValues(now);
      gain.setTargetAtTime(on ? 1 : 0, now, 0.01);
      // In the end exactly nothing.
      if (!on) gain.setValueAtTime(0, now + 0.08);
    }
    this.follow();
  }

  show(on) {
    this.shows = on;
    this.follow();
  }

  hear(on) {
    this.hears = on;
    for (const who of this.room.remoteParticipants.values()) {
      for (const { audioTrack } of who.audioTrackPublications.values()) {
        for (const element of audioTrack?.attachedElements ?? []) element.muted = !on;
        if (ignoresVolume) audioTrack?.setVolume(on ? (volumes.get(who.identity) ?? 1) : 0);
      }
    }
  }

  end() {
    this.over = true;
    this.measure();
    for (const who of [...this.meters.keys()]) this.forget(who);
    this.sound?.gain.disconnect();
    for (const who of this.room.remoteParticipants.values()) {
      for (const { track } of who.trackPublications.values()) track?.detach();
    }
    for (const track of [...this.players.keys()]) this.silence(track);
  }

  leave() {
    if (this.over) return;
    this.hear(false);
    this.end();
    leaving.add(this);
    setTimeout(() => leaving.has(this) && this.room.disconnect(false), LEAVE_AFTER_MS);
  }
}

/** Bytes counted before, to make bits per second of the next count. */
const counted = new Map();
let counting = null;

function rate(key, bytes, at) {
  if (typeof bytes !== "number" || typeof at !== "number") return null;
  const before = counted.get(key);
  counted.set(key, { bytes, at });
  if (!before || at <= before.at || bytes < before.bytes) return null;
  return ((bytes - before.bytes) * 8 * 1000) / (at - before.at);
}

function sayHeldBack() {
  const open = [places.here, places.aside].filter(Boolean);
  const held = open.some((one) => !one.room.canPlaybackAudio);
  if (held !== heldBack) {
    heldBack = held;
    everywhere((one) => one.sayDeaf());
  }
  say("heldBack", { heldBack });
}

window.lotsVoice = {
  start(callback) {
    tell = callback;
  },

  async devices() {
    const all = await navigator.mediaDevices.enumerateDevices();
    const known = all.filter((one) => one.deviceId && one.kind !== "audiooutput");
    return JSON.stringify(
      known.map(({ kind, deviceId, label }) => ({
        camera: kind === "videoinput",
        id: deviceId,
        name: label,
      })),
    );
  },

  openMicrophone,
  closeMicrophone,
  openCamera,
  closeCamera,

  /**
   * The most the open camera can do, as lines and pictures a second, where the
   * browser says. Lines are the shorter side, whichever way it is turned.
   */
  cameraCan() {
    const can = camera?.getVideoTracks()[0]?.getCapabilities?.();
    const lines = Math.min(can?.width?.max ?? Infinity, can?.height?.max ?? Infinity);
    const rate = can?.frameRate?.max;
    return JSON.stringify(Number.isFinite(lines) && rate ? [lines, rate] : null);
  },
  frame,
  unframe,

  /** Whether this person hears nobody, for the others to see. */
  deaf(on) {
    deaf = on;
    everywhere((one) => one.sayDeaf());
  },

  /** The numbers for debugging, every second while on. */
  numbers(on) {
    clearInterval(counting);
    counting = null;
    counted.clear();
    if (on) counting = setInterval(() => everywhere((one) => one.count()), NUMBERS_MS);
  },

  measure(on) {
    microphone.gate?.port.postMessage({ measuring: on });
  },

  /** `open` is how loud it has to be to pass, from 0 to 1. */
  gate(on, open) {
    microphone.noise = { on, open };
    microphone.gate?.port.postMessage(microphone.noise);
  },

  /** Enters a conversation, and leaves the one that was in this place. */
  async connect(slot, name, url, pass) {
    const before = places[slot];
    // What is said from now on is meant for the next one.
    before?.speak(false);
    const turn = ++turns[slot];
    const next = new Conversation(name, slot === "watch");
    try {
      // LiveKit has a public address of its own. No other company is asked for one.
      const options = { rtcConfig: { iceServers: [] }, autoSubscribe: !next.looks };
      await next.room.connect(url, pass, options);
    } catch {
      next.over = true;
      if (turn === turns[slot]) say("lost", { conversation: name, elsewhere: false });
      return;
    }
    if (turn !== turns[slot]) {
      next.over = true;
      next.room.disconnect(false);
      return;
    }
    places[slot] = next;
    before?.leave();
    for (const who of next.room.remoteParticipants.values()) {
      for (const publication of who.trackPublications.values()) next.take(publication);
    }
    // Some pictures may have come before it was in its place.
    for (const [who, elements] of frames) {
      for (const element of elements) next.picture(who)?.attach(element);
    }
    say("connected", { conversation: name });
    next.measure();
    next.pictures();
    next.status();
    if (deaf || next.muted || heldBack) next.sayDeaf();
    sayHeldBack();
  },

  leave(slot) {
    turns[slot]++;
    places[slot]?.leave();
    places[slot] = null;
    sayHeldBack();
  },

  speak: (slot, on) => places[slot]?.speak(on),
  show: (slot, on) => places[slot]?.show(on),
  hear: (slot, on) => places[slot]?.hear(on),
  mute: (slot, on) => places[slot]?.mute(on),

  volume(who, level) {
    volumes.set(who, level);
    everywhere((one) => one.room.remoteParticipants.get(who)?.setVolume(level));
  },

  /** After a press, browsers let a page make sounds. */
  async allowSound() {
    await context?.resume();
    await Promise.allSettled(
      [places.here, places.aside].filter(Boolean).map((one) => one.room.startAudio()),
    );
    sayHeldBack();
  },

  /** Calls people back: two soft notes of our own. */
  async ring() {
    const ctx = sounds();
    const late = new Promise((then) => setTimeout(then, 500));
    await Promise.race([ctx.resume(), late]);
    if (ctx.state !== "running") return;
    for (const [at, pitch] of [[0, 523.25], [0.35, 392]]) {
      const start = ctx.currentTime + at;
      const note = new OscillatorNode(ctx, { type: "triangle", frequency: pitch });
      const loud = new GainNode(ctx, { gain: 0 });
      loud.gain.setValueAtTime(0, start);
      loud.gain.linearRampToValueAtTime(0.35, start + 0.02);
      loud.gain.exponentialRampToValueAtTime(0.001, start + 1.2);
      note.connect(loud).connect(ctx.destination);
      note.start(start);
      note.stop(start + 1.3);
    }
  },

  stop() {
    for (const slot of ["here", "aside", "watch"]) {
      turns[slot]++;
      places[slot]?.end();
      places[slot]?.room.disconnect(false);
      places[slot] = null;
    }
    closeMicrophone();
    closeCamera();
    frames.clear();
    window.lotsVoice.numbers(false);
    tell = () => {};
  },
};
