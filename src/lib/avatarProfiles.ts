import type { CoverMouthPhysics } from "../types/videoTemplate";

/** Default physics for the puppet-mouth animation — mirrors
 *  `MouthPhysicsParams::default()` in `avatar_physics.rs`. */
export const DEFAULT_COVER_MOUTH_PHYSICS: Required<CoverMouthPhysics> = {
  reaction_time_ms: 50,
  bounce_amplitude_px: 18,
  rotation_deg: 4,
  rotation_damping: 0.85,
  gravity_y: 700,
  mass: 1,
  pivot_y_ratio: 0.85,
  rng_seed: 42,
};

/** Clamp mouth_y_ratio into the safe [0.1, 0.9] range. */
export function clampMouthYRatio(v: number | null | undefined): number {
  if (typeof v !== "number" || !Number.isFinite(v)) return 0.55;
  return Math.min(0.9, Math.max(0.1, v));
}

/** Merge a partial physics object with the defaults so callers never have to
 *  worry about missing fields when constructing a `MouthPhysicsParams`. */
export function withDefaultMouthPhysics(
  partial: Partial<CoverMouthPhysics> | undefined,
): CoverMouthPhysics {
  return { ...DEFAULT_COVER_MOUTH_PHYSICS, ...(partial ?? {}) };
}
