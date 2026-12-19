//! Physics simulation for the South-Park-style puppet mouth animation.
//!
//! The avatar head (top half) bobs up/down and rotates slightly on each new word,
//! driven by a simple spring-mass system with gravity and damping.
//! The mouth-open amount is a simple heuristic based on vowel presence.

use serde::{Deserialize, Serialize};

/// Deterministic pseudo-random number generator using LCG.
/// Seeded for reproducibility — same seed + same sequence = same numbers.
#[derive(Debug, Clone)]
struct SimpleRng {
    state: u64,
}

impl SimpleRng {
    fn seed_from_u64(seed: u64) -> Self {
        Self {
            state: seed.wrapping_add(0x9e_37_79b9_7f4a_7c15),
        }
    }

    /// Returns a random f32 in [0, 1).
    fn next_f32(&mut self) -> f32 {
        // LCG: x_{n+1} = (a * x_n + c) mod m
        self.state = self
            .state
            .wrapping_mul(636_413_622_384_679_300_5)
            .wrapping_add(1);
        // Extract top 32 bits for float
        let bits = (self.state >> 32) as u32;
        (bits as f32) / (u32::MAX as f32)
    }

    /// Returns a random bool (true with 50% probability).
    fn next_bool(&mut self) -> bool {
        self.next_f32() < 0.5
    }

    /// Returns a random f32 in [lo, hi).
    fn range_f32(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.next_f32() * (hi - lo)
    }
}

use crate::minimax_subtitles::TimedWord;

/// Physics tuning parameters — stored per voice profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MouthPhysicsParams {
    /// How fast the head reacts to a new word (ms). 30 = snappy, 80 = heavy.
    pub reaction_time_ms: f32,
    /// How many pixels the head bounces up per word. 8–15 = subtle, 25–40 = comical.
    pub bounce_amplitude_px: f32,
    /// How many degrees the head rotates per word. 2–4° = realistic, 6–10° = exaggerated.
    pub rotation_deg: f32,
    /// Angular damping (0..1). 0.85 = snaps back quickly, 0.65 = oscillates.
    pub rotation_damping: f32,
    /// Gravitational pull pulling the head back down (px/s²). 800 = normal, 400 = moon-like.
    pub gravity_y: f32,
    /// Head mass (1.0 = standard). Higher = slower oscillation.
    pub mass: f32,
    /// Y-ratio of the rotation pivot (0 = top of head, 1 = chin). SP style ≈ 0.85.
    pub pivot_y_ratio: f32,
    /// RNG seed for reproducibility. Same seed + same words = same animation.
    pub rng_seed: u64,
}

impl Default for MouthPhysicsParams {
    fn default() -> Self {
        Self {
            reaction_time_ms: 50.0,
            bounce_amplitude_px: 18.0,
            rotation_deg: 4.0,
            rotation_damping: 0.85,
            gravity_y: 700.0,
            mass: 1.0,
            pivot_y_ratio: 0.85,
            rng_seed: 42,
        }
    }
}

/// A single animated frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Frame {
    /// Timestamp in milliseconds.
    pub t_ms: u64,
    /// Vertical offset of the top-half in pixels (negative = upward).
    pub top_y_offset_px: f32,
    /// Rotation of the top-half in degrees.
    pub top_rotation_deg: f32,
    /// Mouth openness in pixels (0 = closed, >0 = open).
    pub mouth_open_px: f32,
}

/// Simulate the full animation timeline given timed words and physics params.
///
/// Returns a `Vec<Frame>` at the given `fps` (typically 30).
///
/// The simulation is fully deterministic given the same `params.rng_seed`.
pub fn simulate(
    words: &[TimedWord],
    duration_ms: u64,
    fps: u32,
    params: &MouthPhysicsParams,
) -> Vec<Frame> {
    let frame_dt_ms = 1000.0 / fps as f64;
    let total_frames = (duration_ms as f64 / frame_dt_ms).ceil() as usize;

    let mut rng = SimpleRng::seed_from_u64(params.rng_seed);

    let mut frames = Vec::with_capacity(total_frames);

    // Physics state
    let mut vy: f32 = 0.0; // vertical velocity (px/ms)
    let mut vrot: f32 = 0.0; // angular velocity (deg/ms)
    let mut rot: f32 = 0.0; // current rotation (deg)
    let mut last_word_idx: Option<usize> = None;

    // Reaction time accumulator (ms) — head waits before reacting to new word
    let mut reaction_accum: f32 = 0.0;

    for frame_i in 0..total_frames {
        let t_ms = (frame_i as f64 * frame_dt_ms) as u64;

        // Find the currently active word
        let active_word = words.iter().find(|w| t_ms >= w.start_ms && t_ms < w.end_ms);

        // Detect word transitions
        let current_word_idx = active_word.and_then(|w| {
            words
                .iter()
                .position(|x| x.text == w.text && x.start_ms == w.start_ms)
        });

        let new_word = current_word_idx.is_some() && current_word_idx != last_word_idx;

        if new_word {
            if let Some(idx) = current_word_idx {
                // Accumulate reaction time — we delay the impulse
                reaction_accum += params.reaction_time_ms;
                last_word_idx = Some(idx);
            }
        }

        // Apply impulse once reaction time has elapsed
        if reaction_accum > 0.0 {
            // Impulse magnitude with small random variation
            let sign: f32 = if rng.next_bool() { 1.0 } else { -1.0 };
            let amp = params.bounce_amplitude_px + rng.range_f32(-3.0, 3.0);

            vy -= amp; // upward impulse
            vrot += sign * params.rotation_deg; // rotational impulse

            reaction_accum = 0.0; // reset accumulator
        }

        // Physics integration (Euler)
        let dt = (frame_dt_ms / 1000.0) as f32; // convert ms → s

        // Gravity pulls the head back down
        vy += params.gravity_y * dt / params.mass;

        // Angular damping — rotational velocity decays
        vrot *= params.rotation_damping.powf((dt * 60.0) as f32);
        // Linear damping — vertical velocity decays (~0.92 per frame @ 60fps equivalent)
        vy *= 0.92_f32.powf(dt * 60.0);

        // Update position
        let dy = vy * dt; // displacement this frame
        let drot = vrot * dt; // rotation this frame

        // Clamp to safe ranges
        let top_y_offset_px = dy.clamp(-30.0, 5.0);
        let top_rotation_deg = (rot + drot).clamp(-15.0, 15.0);
        rot = top_rotation_deg; // advance rotation state

        // Mouth open — simple phoneme heuristic
        let mouth_open_px = match active_word {
            None => 0.0,
            Some(w) => {
                let offset_ms = t_ms - w.start_ms;
                let total_ms = w.end_ms.saturating_sub(w.start_ms).max(1);
                classify_phoneme(&w.text, offset_ms, total_ms)
            }
        };

        frames.push(Frame {
            t_ms,
            top_y_offset_px,
            top_rotation_deg,
            mouth_open_px,
        });
    }

    frames
}

/// Heuristic mouth-open amount based on word content and position in the word.
///
/// Returns a value from 0.0 (closed) to ~1.0 (fully open).
fn classify_phoneme(word: &str, offset_ms: u64, total_ms: u64) -> f32 {
    let vowels = [
        'a', 'e', 'i', 'o', 'u', 'y', 'ą', 'ę', 'ó', 'A', 'E', 'I', 'O', 'U', 'Y', 'Ą', 'Ę', 'Ó',
    ];
    let lower = word.to_lowercase();
    let has_vowel = lower.chars().any(|c| vowels.contains(&c));

    if !has_vowel {
        return 0.4; // consonants only — slightly open (consonant sounds)
    }

    if offset_ms < total_ms / 3 || offset_ms > 2 * total_ms / 3 {
        0.5 // beginning or end of word — partially open
    } else {
        1.0 // middle of vowel-rich syllable — fully open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_params() -> MouthPhysicsParams {
        MouthPhysicsParams {
            reaction_time_ms: 50.0,
            bounce_amplitude_px: 18.0,
            rotation_deg: 4.0,
            rotation_damping: 0.85,
            gravity_y: 700.0,
            mass: 1.0,
            pivot_y_ratio: 0.85,
            rng_seed: 42,
        }
    }

    #[test]
    fn simulate_is_deterministic_with_fixed_seed() {
        let words = vec![
            TimedWord {
                text: "Cześć".into(),
                start_ms: 0,
                end_ms: 500,
            },
            TimedWord {
                text: "świecie".into(),
                start_ms: 500,
                end_ms: 1000,
            },
            TimedWord {
                text: "test".into(),
                start_ms: 1000,
                end_ms: 1400,
            },
        ];

        let frames1 = simulate(&words, 1400, 30, &default_params());
        let frames2 = simulate(&words, 1400, 30, &default_params());
        assert_eq!(
            frames1, frames2,
            "same seed should produce identical animation"
        );
    }

    #[test]
    fn bounce_clamps_to_safe_range() {
        let words = vec![
            TimedWord {
                text: "Ala".into(),
                start_ms: 0,
                end_ms: 100,
            },
            TimedWord {
                text: "ma".into(),
                start_ms: 100,
                end_ms: 200,
            },
            TimedWord {
                text: "kota".into(),
                start_ms: 200,
                end_ms: 300,
            },
            TimedWord {
                text: "i".into(),
                start_ms: 300,
                end_ms: 350,
            },
            TimedWord {
                text: "psa".into(),
                start_ms: 350,
                end_ms: 500,
            },
        ];

        let params = MouthPhysicsParams {
            bounce_amplitude_px: 40.0, // intentionally high
            ..default_params()
        };

        let frames = simulate(&words, 500, 30, &params);
        for frame in &frames {
            assert!(
                frame.top_y_offset_px >= -35.0,
                "y offset {} below minimum -35",
                frame.top_y_offset_px
            );
            assert!(
                frame.top_y_offset_px <= 5.0,
                "y offset {} above maximum 5",
                frame.top_y_offset_px
            );
            assert!(
                frame.top_rotation_deg >= -15.0,
                "rotation {} below minimum -15",
                frame.top_rotation_deg
            );
            assert!(
                frame.top_rotation_deg <= 15.0,
                "rotation {} above maximum 15",
                frame.top_rotation_deg
            );
        }
    }

    #[test]
    fn classify_phoneme_vowel_rich_middle_is_max() {
        // "ala" — all vowels, middle of word should be fully open
        let open = classify_phoneme("ala", 50, 100); // middle
        assert!(
            (open - 1.0).abs() < 0.01,
            "vowel-rich middle should be 1.0, got {open}"
        );
    }

    #[test]
    fn classify_phoneme_no_vowel_is_partially_open() {
        // "mmm" — no vowels
        let val = classify_phoneme("mmm", 50, 100);
        assert!(
            (val - 0.4).abs() < 0.01,
            "no-vowel should be 0.4, got {val}"
        );
    }

    #[test]
    fn classify_phoneme_vowel_start_or_end_is_half_open() {
        // "ala" at start (1/3) or end (2/3) should be 0.5
        let start = classify_phoneme("ala", 10, 100);
        assert!(
            (start - 0.5).abs() < 0.01,
            "start of vowel word should be 0.5, got {start}"
        );
    }

    #[test]
    fn mouth_closed_when_no_word() {
        let words = vec![TimedWord {
            text: "hi".into(),
            start_ms: 0,
            end_ms: 200,
        }];
        let frames = simulate(&words, 500, 30, &default_params());
        // After word ends, mouth should be 0
        for frame in frames.iter().filter(|f| f.t_ms >= 200) {
            assert!(
                frame.mouth_open_px < 0.1,
                "mouth should be closed after word ends"
            );
        }
    }
}
