//! Reader border-crop eligibility and acceptance.
use anyhow::{Result, ensure};

/// Resolve one crop, invoking platform observations only when needed.
///
/// Elongated images bypass pixel detection.
/// Threshold multiplication and rectangle subtraction use `f32` and `i32` arithmetic.
///
/// # Errors
/// Propagates dimension/detection errors and rejects non-positive dimensions.
#[allow(
    clippy::cast_precision_loss,
    reason = "the threshold is computed in `f32`"
)]
pub fn plan_crop(
    dimensions: impl FnOnce() -> Result<(i32, i32)>,
    detect: impl FnOnce() -> Result<[i32; 4]>,
) -> Result<Option<[i32; 4]>> {
    let (width, height) = dimensions()?;
    ensure!(width > 0 && height > 0, "Invalid crop dimensions");
    let ratio = if height > width {
        height / width
    } else {
        width / height
    };
    if ratio >= 2 {
        return Ok(None);
    }
    let rect = detect()?;
    let accepted = rect[2].wrapping_sub(rect[0]) as f32 > width as f32 * 0.75
        && rect[3].wrapping_sub(rect[1]) as f32 > height as f32 * 0.75;
    Ok(accepted.then_some(rect))
}

#[cfg(test)]
mod tests;
