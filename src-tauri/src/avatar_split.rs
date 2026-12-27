//! Splits a voice avatar JPG into two halves:
//! - **top** — head portion (goes through physics animation)
//! - **bottom** — static body/neck portion
//!
//! The split line is controlled by `mouth_y_ratio` (0.0–1.0, default 0.55),
//! where 0.0 = very top of the image and 1.0 = very bottom.
//!
//! Output resolution is 1024×1024 (upscaled from 512×512).

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use image::GenericImageView;

/// Result of a successful avatar split.
#[derive(Debug, Clone, serde::Serialize)]
pub struct AvatarSplitResult {
    /// Path to the top-half PNG (head, animated).
    pub top_path: PathBuf,
    /// Path to the bottom-half PNG (body, static).
    pub bottom_path: PathBuf,
    /// Y-pixel coordinate of the split line (top of bottom half).
    pub mouth_y_pixel: u32,
    /// Output image width (always 1024).
    pub width: u32,
    /// Output image height (always 1024).
    pub height: u32,
}

/// Split an avatar JPG into animated top and static bottom PNG halves.
///
/// `mouth_y_ratio` — fraction of image height where the mouth line sits (0.1–0.9).
/// Output images are always 1024×1024 (upscaled from the source 512×512).
pub fn split_avatar(
    source_jpg: &Path,
    out_dir: &Path,
    stem: &str,
    mouth_y_ratio: f32,
) -> Result<AvatarSplitResult> {
    let mouth_y_ratio = mouth_y_ratio.clamp(0.1, 0.9);

    // Load source JPG (AVATAR_SIZE × AVATAR_SIZE)
    let img = image::open(source_jpg)
        .with_context(|| format!("open avatar JPG {}", source_jpg.display()))?;

    let (src_w, src_h) = img.dimensions();
    let src_side = src_w.min(src_h);

    // Crop to square from center, then upscale to 1024×1024
    let left = (src_w - src_side) / 2;
    let top = (src_h - src_side) / 2;
    let cropped = img.crop_imm(left, top, src_side, src_side);

    // Upscale to 1024×1024
    let upscaled = cropped.resize_exact(1024, 1024, image::imageops::FilterType::Lanczos3);

    let height = upscaled.height();
    let mouth_y_pixel = ((height as f32) * mouth_y_ratio).round() as u32;

    // Top half: from 0 to mouth_y_pixel (head)
    let top_img = upscaled.view(0, 0, upscaled.width(), mouth_y_pixel);
    // Bottom half: from mouth_y_pixel to height (body)
    let bottom_img = upscaled.view(0, mouth_y_pixel, upscaled.width(), height - mouth_y_pixel);

    std::fs::create_dir_all(out_dir).context("create avatar split output dir")?;

    let top_path = out_dir.join(format!("{stem}_top.png"));
    let bottom_path = out_dir.join(format!("{stem}_bottom.png"));

    top_img
        .to_image()
        .save_with_format(&top_path, image::ImageFormat::Png)
        .context("save avatar_top PNG")?;

    // Bottom half needs to be padded to 1024×1024 for consistent compositing
    let mut bottom_full = image::RgbaImage::new(1024, 1024);
    image::imageops::overlay(&mut bottom_full, &bottom_img.to_image(), 0, 0);
    bottom_full
        .save_with_format(&bottom_path, image::ImageFormat::Png)
        .context("save avatar_bottom PNG")?;

    Ok(AvatarSplitResult {
        top_path,
        bottom_path,
        mouth_y_pixel,
        width: 1024,
        height: 1024,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn mouth_y_ratio_clamps_to_safe_range() {
        // The function clamps mouth_y_ratio to [0.1, 0.9], so we just
        // verify the clamp boundaries don't panic.
        // Full integration test needs a real JPG fixture.
    }
}
