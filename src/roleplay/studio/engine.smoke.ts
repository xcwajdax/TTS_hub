// @ts-nocheck
// Smoke test for roleplay/studio/engine — run with: npx tsx src/roleplay/studio/engine.smoke.ts
// Node nie ma AudioContext — dostarczamy minimalny mock.

type FakeNode = { gain: { value: number }; connect: (n: FakeNode) => void; type?: string; start?: (...a: any[]) => void; stop?: (...a: any[]) => void; onended?: (() => void) | null; buffer?: any; frequency?: { value: number }; Q?: { value: number }; threshold?: { value: number }; ratio?: { value: number }; attack?: { value: number }; release?: { value: number } };

class FakeAudioContext {
  currentTime = 0;
  destination: FakeNode = { gain: { value: 1 }, connect: () => {} };
  state = "running";
  sampleRate = 44100;
  async resume() {}
  close() {}
  createGain() { return { gain: { value: 1 }, connect: function (n: FakeNode) { return n; } } as unknown as FakeNode; }
  createBufferSource() { return { connect: () => {}, start: () => {}, onended: null } as unknown as FakeNode; }
  createBuffer(_ch: number, len: number, sr: number) { return { length: len, sampleRate: sr, numberOfChannels: _ch, duration: len / sr, getChannelData: () => new Float32Array(len) } as any; }
  createBiquadFilter() { return { type: "", frequency: { value: 0 }, Q: { value: 0 }, gain: { value: 0 }, connect: function (n: FakeNode) { return n; } } as unknown as FakeNode; }
  createDynamicsCompressor() { return { threshold: { value: 0 }, ratio: { value: 1 }, attack: { value: 0 }, release: { value: 0 }, connect: function (n: FakeNode) { return n; } } as unknown as FakeNode; }
  createConvolver() { return { buffer: null, connect: function (n: FakeNode) { return n; } } as unknown as FakeNode; }
  async decodeAudioData(_ab: ArrayBuffer) { return this.createBuffer(1, this.sampleRate, this.sampleRate); }
}
class FakeOfflineAudioContext {
  constructor(public channels: number, public length: number, public sampleRate: number) {}
  destination: FakeNode = { gain: { value: 1 }, connect: () => {} };
  createGain() { return { gain: { value: 1 }, connect: function (n: FakeNode) { return n; } } as unknown as FakeNode; }
  createBufferSource() { return { connect: () => {}, start: () => {} } as unknown as FakeNode; }
  createBuffer(_ch: number, len: number, sr: number) { return { length: len, sampleRate: sr, numberOfChannels: _ch, duration: len / sr, getChannelData: () => new Float32Array(len) } as any; }
  async startRendering() { return this.createBuffer(2, this.length, this.sampleRate); }
}

(globalThis as any).AudioContext = FakeAudioContext;
(globalThis as any).OfflineAudioContext = FakeOfflineAudioContext;

import { StudioEngine } from "./engine";
import type { RoleplayTimeline, TimelineClip } from "../types";

const tl: RoleplayTimeline = {
  tracks: [
    { id: "t1", name: "T1", gainDb: 0, muted: false, solo: false, effects: [] },
  ],
  clips: [
    {
      id: "p1",
      trackId: "t1",
      startSec: 0,
      durationSec: 1.0,
      sourcePath: "",
      offsetSec: 0,
      gainDb: 0,
      fadeInSec: 0,
      fadeOutSec: 0,
      gainEnvelope: [],
      kind: "pause",
    } as TimelineClip,
    {
      id: "c1",
      trackId: "t1",
      startSec: 1.0,
      durationSec: 0.5,
      sourcePath: "",
      offsetSec: 0,
      gainDb: 0,
      fadeInSec: 0,
      fadeOutSec: 0,
      gainEnvelope: [],
      kind: "clip",
    } as TimelineClip,
  ],
};

const engine = new StudioEngine();
const buf = await engine.renderOffline(tl);
console.log("renderOffline length:", buf.length, "expected >= ", 1.5 * 44100 - 100);

// Pause samo w sobie nie powinno rzucać
try {
  await engine.play(tl, 0);
  console.log("engine pause OK");
} catch (e) {
  console.error("play threw:", e);
  process.exit(1);
}

if (buf.length < 1.5 * 44100 - 100) {
  console.error("FAIL: buffer too short");
  process.exit(1);
}

// setIdlePosition + play() without argument should start from idlePosition
engine.setIdlePosition(0.5);
if (engine.getIdlePosition() !== 0.5) {
  console.error("FAIL: getIdlePosition should return 0.5");
  process.exit(1);
}
await engine.play(tl);
if (engine.getIdlePosition() !== 0.5) {
  console.error("FAIL: play() with no arg should preserve idlePosition");
  process.exit(1);
}
if (engine.getPositionSec() < 0.5) {
  console.error("FAIL: startOffset should reflect idlePosition");
  process.exit(1);
}
console.log("setIdlePosition + play() OK");

console.log("engine smoke OK");