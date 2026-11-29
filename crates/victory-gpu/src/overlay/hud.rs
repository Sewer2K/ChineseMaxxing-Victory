//! The compact HUD in the upper left corner (F3), matching the game's native
//! dusk-plum settings interface: a translucent violet card, a large frame
//! rate, a rose-pink frame-time graph and the run's numbers below it.
//!
//! The numbers come from the presenter's panel (`host/panel.rs`), which takes
//! them a few times a second; a frame itself only copies the primitives egui
//! made.

use std::collections::VecDeque;

use egui::epaint::Mesh;
use egui::{Align, Align2, Color32, FontId, Layout, Margin, Pos2, RichText, Sense, Stroke, StrokeKind, pos2, vec2};

/// The seconds of frames the graph shows.
pub(crate) const GRAPH_SECONDS: f32 = 10.0;

/// Const-friendly unmultiplied-to-premultiplied RGBA color constructor.
const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let a16 = a as u16;
    Color32::from_rgba_premultiplied(
        ((r as u16 * a16 + 127) / 255) as u8,
        ((g as u16 * a16 + 127) / 255) as u8,
        ((b as u16 * a16 + 127) / 255) as u8,
        a,
    )
}

const HUD_BG: Color32 = rgba(22, 13, 36, 224);
const PANEL_INNER: Color32 = rgba(14, 8, 24, 142);
const TEXT: Color32 = Color32::from_rgb(246, 242, 250);
const DIM: Color32 = Color32::from_rgb(176, 162, 194);
const ROSE: Color32 = Color32::from_rgb(246, 138, 178);
const ROSE_BRIGHT: Color32 = Color32::from_rgb(255, 114, 168);
const TEAL: Color32 = Color32::from_rgb(68, 218, 202);
const AMBER: Color32 = Color32::from_rgb(255, 198, 96);
const BAD: Color32 = Color32::from_rgb(255, 102, 128);
const HAIRLINE_SOFT: Color32 = rgba(255, 255, 255, 24);
const BORDER_CRISP: Color32 = rgba(255, 255, 255, 44);

const fn white_alpha(alpha: u8) -> Color32 {
    rgba(255, 255, 255, alpha)
}

/// The overlay's look, put on a context once.
pub(crate) fn apply_style(ctx: &egui::Context) {
    use egui::TextStyle;
    ctx.set_visuals(egui::Visuals::dark());
    ctx.style_mut(|s| {
        s.text_styles.insert(TextStyle::Heading, FontId::proportional(19.0));
        s.text_styles.insert(TextStyle::Body, FontId::proportional(13.5));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(12.5));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(11.0));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(11.5));
        let sp = &mut s.spacing;
        sp.item_spacing = vec2(8.0, 6.0);
        sp.button_padding = vec2(10.0, 5.0);
        sp.window_margin = Margin::same(0);
        sp.interact_size = vec2(32.0, 24.0);
        sp.slider_width = 130.0;
        sp.combo_width = 148.0;
        sp.icon_width = 14.0;
        sp.scroll.bar_width = 4.0;
        sp.scroll.floating = false;
        sp.scroll.foreground_color = false;

        let v = &mut s.visuals;
        v.window_fill = Color32::TRANSPARENT;
        v.panel_fill = Color32::TRANSPARENT;
        v.window_stroke = Stroke::NONE;
        v.window_corner_radius = egui::epaint::CornerRadius::same(4);
        v.menu_corner_radius = egui::epaint::CornerRadius::same(3);
        v.extreme_bg_color = Color32::from_rgba_unmultiplied(16, 10, 26, 200);
        v.faint_bg_color = white_alpha(12);
        v.code_bg_color = white_alpha(16);
        v.hyperlink_color = ROSE;
        v.selection.bg_fill = ROSE.gamma_multiply(0.75);
        v.selection.stroke = Stroke::new(1.0f32, Color32::WHITE);
        v.slider_trailing_fill = true;
        v.handle_shape = egui::style::HandleShape::Circle;

        let radius = egui::epaint::CornerRadius::same(2);
        let w = &mut v.widgets;
        w.noninteractive.bg_fill = PANEL_INNER;
        w.noninteractive.weak_bg_fill = PANEL_INNER;
        w.noninteractive.bg_stroke = Stroke::new(1.0f32, HAIRLINE_SOFT);
        w.noninteractive.fg_stroke = Stroke::new(1.0f32, TEXT);
        w.noninteractive.corner_radius = radius;

        w.inactive.bg_fill = white_alpha(24);
        w.inactive.weak_bg_fill = white_alpha(20);
        w.inactive.bg_stroke = Stroke::new(1.0f32, white_alpha(44));
        w.inactive.fg_stroke = Stroke::new(1.0f32, TEXT);
        w.inactive.corner_radius = radius;

        w.hovered.bg_fill = white_alpha(44);
        w.hovered.weak_bg_fill = white_alpha(38);
        w.hovered.bg_stroke = Stroke::new(1.0f32, white_alpha(110));
        w.hovered.fg_stroke = Stroke::new(1.25f32, Color32::WHITE);
        w.hovered.corner_radius = radius;
        w.hovered.expansion = 0.0;

        w.active.bg_fill = Color32::WHITE;
        w.active.weak_bg_fill = Color32::WHITE;
        w.active.bg_stroke = Stroke::new(1.0f32, Color32::WHITE);
        w.active.fg_stroke = Stroke::new(1.5f32, Color32::from_rgb(24, 16, 32));
        w.active.corner_radius = radius;
        w.active.expansion = 0.0;

        w.open = w.hovered;
    });
}

/// Frame generation's rates over the last second.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Generation {
    /// Frames the swap chain presented, real and generated.
    pub(crate) presented_fps: f64,
    /// The game's own frames.
    pub(crate) real_fps: f64,
    /// `presented_fps` is the swap chain's count, not real frames times the
    /// share of them a frame was generated for.
    pub(crate) measured: bool,
    /// The share of real frames a frame was generated before.
    pub(crate) share: f64,
}

/// What the HUD shows, taken a few times a second.
#[derive(Clone, Default)]
pub(crate) struct Stats {
    pub(crate) fps: f64,
    pub(crate) frame_ms: f64,
    pub(crate) p90_ms: f64,
    pub(crate) max_ms: f64,
    /// The card's busy share (percent) and the milliseconds that is a frame.
    pub(crate) card_busy: f64,
    pub(crate) card_ms: f64,
    /// The submitting thread's work per frame.
    pub(crate) submit_ms: f64,
    /// Bytes. A failed query is `None`, not 0.
    pub(crate) vram_local: Option<(u64, u64)>,
    /// Pipelines being made now.
    pub(crate) pipelines_making: u64,
    /// Frame times (ms) and when (seconds since the overlay began).
    pub(crate) history: VecDeque<(f32, f32)>,
    pub(crate) now: f32,
    /// With frame generation: its rates (`fps` above is the game's frames).
    pub(crate) generation: Option<Generation>,
}

/// The frame rate the HUD shows big, and what it says under "FPS": the
/// presented frames while frames are generated (the game's below), else the
/// game's.
pub(crate) fn shown_rate(s: &Stats) -> (f64, Option<String>) {
    match s.generation {
        Some(g) if g.share > 0.0 => {
            let estimated = if g.measured { "" } else { " · est." };
            (g.presented_fps, Some(format!("real {:.0}{estimated}", g.real_fps)))
        }
        _ => (s.fps, None),
    }
}

pub(crate) fn gib(bytes: u64) -> f64 {
    bytes as f64 / (1u64 << 30) as f64
}

/// Good, so so, bad: for frames a second.
fn fps_color(fps: f64) -> Color32 {
    if fps >= 28.0 {
        TEAL
    } else if fps >= 18.0 {
        AMBER
    } else {
        BAD
    }
}

/// For a frame time (ms).
fn frame_color(ms: f32) -> Color32 {
    if ms <= 38.0 {
        TEAL
    } else if ms <= 72.0 {
        AMBER
    } else {
        BAD
    }
}

/// For a share that is worse as it grows (percent): warn and bad from.
fn share_color(pct: f64, warn: f64, bad: f64) -> Color32 {
    if pct >= bad {
        BAD
    } else if pct >= warn {
        AMBER
    } else {
        TEXT
    }
}

/// Frame-time line graph styled in rose-pink over translucent dusk plum.
fn graph(ui: &mut egui::Ui, stats: &Stats, height: f32) {
    let width = ui.available_width().max(120.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect(rect, 2.0, PANEL_INNER, Stroke::new(1.0f32, HAIRLINE_SOFT), StrokeKind::Inside);
    let peak = stats.history.iter().map(|h| h.1).fold(40.0f32, f32::max).min(250.0);
    let top = [50.0f32, 100.0, 133.0, 200.0, 250.0].into_iter().find(|t| peak <= *t).unwrap_or(250.0);
    let y = |ms: f32| rect.bottom() - 4.0 - (ms / top).clamp(0.0, 1.0) * (rect.height() - 8.0);
    for (ms, text) in [(16.7f32, "60 FPS"), (33.3, "30 FPS"), (66.7, "15 FPS")] {
        if ms < top {
            let at = y(ms);
            painter.line_segment(
                [pos2(rect.left() + 4.0, at), pos2(rect.right() - 4.0, at)],
                Stroke::new(1.0f32, white_alpha(26)),
            );
            if ms / top > 0.16 {
                painter.text(pos2(rect.right() - 6.0, at - 2.0), Align2::RIGHT_BOTTOM, text, FontId::proportional(9.5), DIM);
            }
        }
    }
    let x = |t: f32| rect.right() - 3.0 - (stats.now - t) / GRAPH_SECONDS * (rect.width() - 6.0);
    let points: Vec<Pos2> = stats
        .history
        .iter()
        .filter(|(t, _)| stats.now - t <= GRAPH_SECONDS)
        .map(|&(t, ms)| pos2(x(t), y(ms)))
        .collect();
    if points.len() >= 2 {
        let mut fill = Mesh::default();
        let base = rect.bottom() - 2.0;
        for p in &points {
            fill.colored_vertex(*p, ROSE_BRIGHT.gamma_multiply(0.32));
            fill.colored_vertex(pos2(p.x, base), ROSE_BRIGHT.gamma_multiply(0.0));
        }
        for i in 0..points.len() as u32 - 1 {
            let (a, b, c, d) = (2 * i, 2 * i + 1, 2 * i + 2, 2 * i + 3);
            fill.add_triangle(a, b, c);
            fill.add_triangle(c, b, d);
        }
        painter.add(egui::Shape::mesh(fill));
        painter.add(egui::Shape::line(points, Stroke::new(1.6f32, ROSE)));
    }
    for &(t, ms) in stats.history.iter().filter(|(t, ms)| stats.now - t <= GRAPH_SECONDS && *ms > 72.0) {
        painter.circle_filled(pos2(x(t), y(ms)), 2.4, frame_color(ms));
    }
}

/// The compact HUD in the upper left corner (matching the Night minimap glass).
pub(crate) fn hud(ctx: &egui::Context, stats: &Stats) {
    egui::Area::new(egui::Id::new("victory hud"))
        .anchor(Align2::LEFT_TOP, vec2(16.0, 16.0))
        .interactable(false)
        .order(egui::Order::Background)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(HUD_BG)
                .stroke(Stroke::new(1.0f32, BORDER_CRISP))
                .corner_radius(6.0)
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_width(214.0);
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.horizontal(|ui| {
                        let (fps, real) = shown_rate(stats);
                        ui.label(RichText::new(format!("{fps:.0}")).size(29.0).strong().color(fps_color(fps)));
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.add_space(if real.is_some() { 3.0 } else { 6.0 });
                            ui.label(RichText::new("FPS").size(10.0).strong().color(ROSE));
                            if let Some(real) = real {
                                ui.label(RichText::new(real).size(9.5).color(DIM));
                            }
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.vertical(|ui| {
                                ui.with_layout(Layout::top_down(Align::Max), |ui| {
                                    ui.label(RichText::new(format!("{:.1} ms", stats.frame_ms)).size(13.0).color(TEXT));
                                    ui.label(
                                        RichText::new(format!("p90 {:.0} · max {:.0}", stats.p90_ms, stats.max_ms))
                                            .size(10.0)
                                            .color(DIM),
                                    );
                                });
                            });
                        });
                    });
                    graph(ui, stats, 34.0);
                    ui.add_space(3.0);
                    let row = |ui: &mut egui::Ui, key: &str, value: String, color: Color32| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(key).size(11.5).color(DIM));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.label(RichText::new(value).size(11.5).color(color));
                            });
                        });
                    };
                    row(
                        ui,
                        "GPU busy",
                        format!("{:.0}% · {:.1} ms", stats.card_busy, stats.card_ms),
                        share_color(stats.card_busy, 90.0, 99.0),
                    );
                    row(ui, "Submit", format!("{:.1} ms", stats.submit_ms), if stats.submit_ms > 30.0 { AMBER } else { TEXT });
                    if let Some((used, budget)) = stats.vram_local {
                        let pct = used as f64 * 100.0 / budget.max(1) as f64;
                        row(
                            ui,
                            "VRAM",
                            format!("{:.1} / {:.1} GB · {pct:.0}%", gib(used), gib(budget)),
                            share_color(pct, 93.0, 100.0),
                        );
                    }
                    if stats.pipelines_making > 0 {
                        row(ui, "Pipelines", format!("{} compiling", stats.pipelines_making), AMBER);
                    }
                });
        });
}
