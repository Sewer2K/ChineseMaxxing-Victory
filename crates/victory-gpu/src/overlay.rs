//! The overlay on the picture: the compact F3 HUD, built with egui and drawn
//! by a painter of ours ([`paint`]) onto the swap chain's buffer right before
//! it is presented (`crate::host` presenter, `host/panel.rs`).
//!
//! `VICTORY_OVERLAY` (on unless `0`): with it off the HUD does not show and
//! F3 does nothing. The HUD starts hidden unless `VICTORY_PANEL=1`.

pub(crate) mod hud;
pub(crate) mod paint;

use std::sync::OnceLock;

/// Whether the overlay is there at all (`VICTORY_OVERLAY`, on unless `0`).
pub(crate) fn enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("VICTORY_OVERLAY").is_none_or(|v| v != "0"))
}

/// Pixels per egui point for a picture `height` lines high, at the scale
/// asked for (`VICTORY_OVERLAY_SCALE`).
pub(crate) fn pixels_per_point(height: u32, user: f32) -> f32 {
    ((height as f32 / 1080.0).clamp(0.75, 3.0) * user).clamp(0.5, 6.0)
}

/// The scale asked for (`VICTORY_OVERLAY_SCALE`, default 1).
pub(crate) fn scale() -> f32 {
    static SCALE: OnceLock<f32> = OnceLock::new();
    *SCALE.get_or_init(|| {
        std::env::var("VICTORY_OVERLAY_SCALE").ok().and_then(|v| v.trim().parse().ok()).filter(|s: &f32| *s > 0.0).unwrap_or(1.0)
    })
}
