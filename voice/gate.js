// Passes a voice, and turns the noise of a room into exact silence. It also says
// how loud it is, while someone checks their microphone.
const HOLD = 0.3;
const FADE = 1 / 240;
const MEASURE = 0.05;

registerProcessor(
  "lots-gate",
  class extends AudioWorkletProcessor {
    on = false;
    open = 0;
    until = 0;
    level = 1;
    measuring = false;
    told = 0;
    loudest = 0;

    constructor() {
      super();
      this.port.onmessage = ({ data }) => Object.assign(this, data);
    }

    process([[input]], [[output]]) {
      if (!input) return true;
      let sum = 0;
      for (const one of input) sum += one * one;
      const loud = Math.sqrt(sum / input.length);
      if (this.measuring) {
        this.loudest = Math.max(this.loudest, loud);
        if (currentTime - this.told > MEASURE) {
          this.port.postMessage(this.loudest);
          this.told = currentTime;
          this.loudest = 0;
        }
      }
      if (loud > this.open) this.until = currentTime + HOLD;
      const target = !this.on || currentTime < this.until ? 1 : 0;
      for (let at = 0; at < input.length; at++) {
        const away = target - this.level;
        this.level += Math.sign(away) * Math.min(FADE, Math.abs(away));
        output[at] = input[at] * this.level;
      }
      return true;
    }
  },
);
