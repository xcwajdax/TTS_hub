//! Orchestrates the full avatar MP4 rendering pipeline:
//! 1. Avatar split (JPG → top PNG + bottom PNG)
//! 2. Physics simulation (words → per-frame animation data)
//! 3. Frame rendering (top PNG + bottom PNG + physics → PNG sequence)
//! 4. FFmpeg encode (PNG sequence + audio → MP4)
//! 5. FFmpeg composite (avatar MP4 + bottom + audio + subtitles → final MP4)
//!
//! Mirrors the `subtitle_export.rs` pattern: pure I/O, options struct,
//! optional progress callback, hard/soft subtitle modes.

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;

use anyhow::{anyhow, Context, Result};

use crate::audio::ensure_ffmpeg;
use crate::db::Generation;
use crate::minimax_subtitles::{format_srt, parse_minimax_subtitles_with_duration, TimedWord};
use crate::video_export::probe_audio_duration_ms;

use super::avatar_physics::{simulate, MouthPhysicsParams};
use super::avatar_render::{
    encode_frames_only, encode_frames_to_mp4, render_avatar_overlay_frames,
};
use super::avatar_split::split_avatar;

// ---------------------------------------------------------------------------
// Options
// ---------------------------------------------------------------------------

pub struct AvatarRenderOptions {
    /// Vertical position of the mouth split line (0.1–0.9, default 0.55).
    pub mouth_y_ratio: f32,
    /// Physics parameters. None = defaults.
    pub mouth_physics: Option<MouthPhysicsParams>,
    /// Subtitle embedding mode.
    pub subtitle_mode: AvatarExportMode,
    /// Background color: "white", "black", or "#rrggbb".
    pub background: Option<String>,
    /// FPS for the output video (default 30).
    pub fps: u32,
    /// Output width (default 720).
    pub width: u32,
    /// Output height (default 720).
    pub height: u32,
    /// Optional progress callback.
    pub progress: Option<Arc<dyn Fn(AvatarRenderProgress) + Send + Sync>>,
}

impl Default for AvatarRenderOptions {
    fn default() -> Self {
        Self {
            mouth_y_ratio: 0.55,
            mouth_physics: None,
            subtitle_mode: AvatarExportMode::SoftSubs,
            background: Some("white".to_string()),
            fps: 30,
            width: 720,
            height: 720,
            progress: None,
        }
    }
}

impl std::fmt::Debug for AvatarRenderOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AvatarRenderOptions")
            .field("mouth_y_ratio", &self.mouth_y_ratio)
            .field("mouth_physics", &self.mouth_physics)
            .field("subtitle_mode", &self.subtitle_mode)
            .field("background", &self.background)
            .field("fps", &self.fps)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("has_progress_cb", &self.progress.is_some())
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarExportMode {
    HardBurn,
    SoftSubs,
    NoSubs,
}

impl AvatarExportMode {
    pub fn parse(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "hard" | "hard-burn" | "hardburn" => Self::HardBurn,
            "none" | "no" | "nosubs" | "no-subs" => Self::NoSubs,
            _ => Self::SoftSubs,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct AvatarRenderProgress {
    pub phase: String,
    pub percent: f32,
    pub message: String,
}

// ---------------------------------------------------------------------------
// Progress helper
// ---------------------------------------------------------------------------

fn emit(
    cb: Option<&(dyn Fn(AvatarRenderProgress) + Send + Sync)>,
    phase: &str,
    percent: f32,
    message: &str,
) {
    if let Some(cb) = cb {
        cb(AvatarRenderProgress {
            phase: phase.to_string(),
            percent: percent.clamp(0.0, 100.0),
            message: message.to_string(),
        });
    }
}

// ---------------------------------------------------------------------------
// Main render entry point
// ---------------------------------------------------------------------------

/// Render an avatar MP4 for a generation.
///
/// `gen` must have `file_path` pointing to a valid audio file.
/// If `subtitle_json_path` is provided it will be used for lip-sync timing.
/// If `settings` is provided, voice-specific mouth params will be loaded.
///
/// Returns the path to the rendered MP4.
pub fn render_avatar_mp4(
    gen: &Generation,
    avatar_path: &Path,
    subtitle_json_path: Option<&Path>,
    dest: &Path,
    opts: &AvatarRenderOptions,
) -> Result<()> {
    let params = opts.mouth_physics.clone().unwrap_or_default();
    let cb = opts.progress.as_deref();
    let fps = opts.fps;

    // 1. Load audio duration
    let audio_path = Path::new(&gen.file_path);
    if !audio_path.is_file() {
        anyhow::bail!("audio file not found: {}", gen.file_path);
    }
    let duration_ms = probe_audio_duration_ms(audio_path).context("probe audio duration")?;
    let duration_ms = duration_ms.max(1);

    emit(cb, "split", 5.0, "Dzielę awatar…");

    // 2. Split avatar into top/bottom
    let temp_dir = dest
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!("avatar_temp_{}", &gen.id[..8.min(gen.id.len())]));
    std::fs::create_dir_all(&temp_dir).context("create avatar temp dir")?;

    let split = split_avatar(avatar_path, &temp_dir, &gen.id, opts.mouth_y_ratio)
        .context("avatar split")?;

    emit(cb, "physics", 15.0, "Symuluję fizykę…");

    // 3. Load words for timing
    let words: Vec<TimedWord> = if let Some(sub_path) = subtitle_json_path {
        if sub_path.is_file() {
            let bytes = std::fs::read(sub_path).context("read subtitle json")?;
            parse_minimax_subtitles_with_duration(&bytes, Some(duration_ms))
                .unwrap_or_else(|_| Vec::new())
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    // 4. Simulate physics
    let frames = simulate(&words, duration_ms, fps, &params);

    emit(
        cb,
        "frames",
        25.0,
        &format!("Renderuję {} klatek…", frames.len()),
    );

    // 5. Render overlay frames → PNG sequence
    let frames_dir = temp_dir.join("frames");
    render_avatar_overlay_frames(
        &split.top_path,
        &split.bottom_path,
        &frames,
        split.mouth_y_pixel,
        &frames_dir,
        fps,
        &params,
    )
    .context("render avatar frames")?;

    emit(cb, "encoding", 60.0, "Koduję animację…");

    // 6. Encode frames to MP4 (top-half animated video)
    let top_anim_mp4 = temp_dir.join("avatar_top_anim.mp4");
    encode_frames_to_mp4(&frames_dir, fps, audio_path, &top_anim_mp4, 1024, 1024)
        .context("encode avatar frames to MP4")?;

    emit(cb, "compositing", 75.0, "Składam finalny MP4…");

    // 7. Write SRT if we have subtitles
    let srt_path = if !words.is_empty() {
        let p = temp_dir.join("temp_subtitles.srt");
        std::fs::write(&p, format_srt(&words)).context("write temp SRT")?;
        Some(p)
    } else {
        None
    };

    // 8. Final composite: top_anim + bottom + audio (+ subtitles)
    composite_final_mp4(
        &top_anim_mp4,
        &split.bottom_path,
        audio_path,
        srt_path.as_deref(),
        dest,
        opts,
    )
    .context("composite final MP4")?;

    emit(cb, "cleanup", 95.0, "Sprzątam…");

    // 9. Cleanup temp dir
    let _ = std::fs::remove_dir_all(&temp_dir);

    emit(cb, "done", 100.0, "Gotowe!");
    Ok(())
}

/// Pre-render only the animated avatar overlay as a self-contained MP4
/// (no karaoke compositing, no audio). Used by the Studio MP4 export
/// pipeline as the cover source for templates whose visible CoverLayer
/// has `mode == "animated_avatar"`.
///
/// The result is intentionally silent and unsubtitled — the parent
/// template adds karaoke + audio + footer + watermark around it via
/// the regular `export_still_video_with_audio` pipeline.
///
/// `overlay_dest` should point at a writable file (typically inside
/// the cache dir). The function writes its temp PNGs next to it and
/// cleans them up on the way out.
pub fn pre_render_avatar_overlay(
    gen: &Generation,
    avatar_path: &Path,
    subtitle_json_path: Option<&Path>,
    overlay_dest: &Path,
    opts: &AvatarRenderOptions,
) -> Result<()> {
    let params = opts.mouth_physics.clone().unwrap_or_default();
    let cb = opts.progress.as_deref();
    let fps = opts.fps;

    let audio_path = Path::new(&gen.file_path);
    if !audio_path.is_file() {
        anyhow::bail!("audio file not found: {}", gen.file_path);
    }
    let duration_ms = probe_audio_duration_ms(audio_path).context("probe audio duration")?;
    let duration_ms = duration_ms.max(1);

    emit(cb, "split", 5.0, "Dzielę awatar…");

    let temp_dir = overlay_dest
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!("avatar_overlay_{}", &gen.id[..8.min(gen.id.len())]));
    std::fs::create_dir_all(&temp_dir).context("create avatar overlay temp dir")?;

    let split = split_avatar(avatar_path, &temp_dir, &gen.id, opts.mouth_y_ratio)
        .context("avatar split")?;

    emit(cb, "physics", 15.0, "Symuluję fizykę…");

    let words: Vec<TimedWord> = if let Some(sub_path) = subtitle_json_path {
        if sub_path.is_file() {
            let bytes = std::fs::read(sub_path).context("read subtitle json")?;
            parse_minimax_subtitles_with_duration(&bytes, Some(duration_ms))
                .unwrap_or_else(|_| Vec::new())
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    let frames = simulate(&words, duration_ms, fps, &params);

    emit(
        cb,
        "frames",
        25.0,
        &format!("Renderuję {} klatek…", frames.len()),
    );

    let frames_dir = temp_dir.join("frames");
    render_avatar_overlay_frames(
        &split.top_path,
        &split.bottom_path,
        &frames,
        split.mouth_y_pixel,
        &frames_dir,
        fps,
        &params,
    )
    .context("render avatar frames")?;

    emit(cb, "encoding", 60.0, "Koduję overlay awatara…");

    // Silent encode — audio is composited later by the template pipeline.
    encode_frames_only(&frames_dir, fps, overlay_dest).context("encode avatar overlay to MP4")?;

    emit(cb, "cleanup", 95.0, "Sprzątam…");
    let _ = std::fs::remove_dir_all(&temp_dir);

    emit(cb, "done", 100.0, "Gotowe!");
    Ok(())
}

// ---------------------------------------------------------------------------
// FFmpeg composite
// ---------------------------------------------------------------------------

fn composite_final_mp4(
    top_anim_mp4: &Path,
    bottom_png: &Path,
    audio_mp3: &Path,
    srt_path: Option<&Path>,
    dest: &Path,
    opts: &AvatarRenderOptions,
) -> Result<()> {
    ensure_ffmpeg()?;

    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).ok();
    }

    let bg = opts
        .background
        .as_deref()
        .unwrap_or("white")
        .replace(',', "");

    let w = opts.width.max(64);
    let h = opts.height.max(64);

    // Build filtergraph based on subtitle mode
    let filtergraph =
        build_composite_filtergraph(top_anim_mp4, bottom_png, srt_path, w, h, &bg, opts);

    let mut cmd = Command::new("ffmpeg");
    cmd.arg("-y")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-i")
        .arg(top_anim_mp4)
        .arg("-i")
        .arg(bottom_png)
        .arg("-i")
        .arg(audio_mp3)
        .arg("-filter_complex")
        .arg(&filtergraph)
        .arg("-map")
        .arg("[vout]")
        .arg("-map")
        .arg("2:a:0")
        .arg("-c:v")
        .arg("libx264")
        .arg("-preset")
        .arg("fast")
        .arg("-crf")
        .arg("22")
        .arg("-pix_fmt")
        .arg("yuv420p")
        .arg("-c:a")
        .arg("aac")
        .arg("-b:a")
        .arg("192k")
        .arg("-ar")
        .arg("44100")
        .arg("-ac")
        .arg("2")
        .arg("-movflags")
        .arg("+faststart")
        .arg(dest);

    let output = cmd
        .stdin(Stdio::null())
        .output()
        .context("spawn ffmpeg composite")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(anyhow!(
            "ffmpeg composite failed (exit {:?}): {stderr}",
            output.status.code()
        ));
    }

    Ok(())
}

fn build_composite_filtergraph(
    _top_anim_mp4: &Path,
    _bottom_png: &Path,
    srt_path: Option<&Path>,
    w: u32,
    h: u32,
    _bg: &str,
    opts: &AvatarRenderOptions,
) -> String {
    // Strategy:
    // - Create color background (w×h)
    // - Scale bottom PNG to w×h and place at bottom (it's already 1024×1024)
    // - Overlay top_anim (which is 1024×1024) on top
    // - Optionally add subtitles
    //
    // The mouth_y_pixel in the animation tracks the split line visually.
    // The top_anim MP4 already has the mouth drawn in it, so we just overlay.

    let escaped_srt = srt_path.map(|p| p.to_string_lossy().replace('\\', "/").replace(':', "\\:"));

    let sub_filter = match (opts.subtitle_mode, &escaped_srt) {
        (AvatarExportMode::HardBurn, Some(srt)) => {
            format!(",subtitles='{srt}':force_style='FontName=Arial,FontSize=24,PrimaryColour=&HFFFFFF&'")
        }
        (AvatarExportMode::SoftSubs, Some(srt)) => {
            format!(",subtitles='{srt}'")
        }
        _ => String::new(),
    };

    // Use scale and overlay to compose:
    // [1:v] = bottom PNG (scaled to output size)
    // [0:v] = top anim (scaled to output size)
    // overlay at 0:0 with shortest=1
    // then format and optional subs

    let base = format!(
        "[1:v]scale={w}:{h},format=yuva420p[bot];\
         [0:v]scale={w}:{h},format=yuva420p[top];\
         [top][bot]overlay=0:0:shortest=1[composed];\
         [composed]format=yuv420p[vout]{}",
        sub_filter
    );

    base
}
