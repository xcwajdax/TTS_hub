// @ts-nocheck
// Smoke test for roleplay/types — run with: npx tsx src/roleplay/types.smoke.ts
import { normalizeTimeline, timelineToJson, makePauseClip } from "./types";

const raw = {
  tracks: [],
  clips: [
    { id: "p1", track_id: "t1", start_sec: 0, duration_sec: 1.0, kind: "pause" },
    { id: "c1", track_id: "t1", start_sec: 1.0, offset_sec: 0, duration_sec: 2.0 },
  ],
};
const tl = normalizeTimeline(raw);
console.assert(tl.clips[0].kind === "pause", "pause kind");
console.assert(tl.clips[1].kind === "clip", "clip default kind");

const out = JSON.parse(timelineToJson(tl));
console.assert(out.clips[0].kind === "pause", "round-trip pause");
console.assert(out.clips[1].kind === "clip", "round-trip clip default");

const p = makePauseClip("t1", 5.0, 2.0);
console.assert(p.kind === "pause" && p.durationSec === 2.0, "helper");

if (tl.clips[0].kind !== "pause") {
  console.error("FAIL: pause kind");
  process.exit(1);
}
if (tl.clips[1].kind !== "clip") {
  console.error("FAIL: clip default kind");
  process.exit(1);
}
if (out.clips[0].kind !== "pause" || out.clips[1].kind !== "clip") {
  console.error("FAIL: round-trip");
  process.exit(1);
}
if (p.kind !== "pause" || p.durationSec !== 2.0) {
  console.error("FAIL: helper");
  process.exit(1);
}
console.log("types smoke OK");