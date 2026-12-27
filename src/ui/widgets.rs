use std::time::Duration;

use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Sense};

use super::{artwork::Art, icons, theme};
use crate::library::Track;

pub const ROW: f32 = 56.0;

pub fn time(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

pub fn cover(ui: &egui::Ui, rect: Rect, art: Option<&Art>) {
    match art {
        Some(art) => {
            let source = egui::load::SizedTexture::new(art.texture.id(), rect.size());
            egui::Image::from_texture(source).corner_radius(4.0).paint_at(ui, rect);
        }
        None => {
            ui.painter().rect_filled(rect, 4.0, theme::HOVER);
            icons::paint(ui.painter(), rect.shrink(rect.width() * 0.28), icons::Icon::Note, theme::MUTED);
        }
    }
}

pub fn clipped(ui: &egui::Ui, area: Rect, align: Align2, text: &str, size: f32, color: Color32) {
    let anchor = align.pos_in_rect(&area);
    ui.painter()
        .with_clip_rect(area.intersect(ui.clip_rect()))
        .text(anchor, align, text, FontId::proportional(size), color);
}

pub fn track_row(
    ui: &mut egui::Ui,
    track: &Track,
    art: Option<&Art>,
    unknown: &str,
    active: Option<Color32>,
) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::click_and_drag());
    let hover = theme::hover(ui, &response);
    ui.painter().rect_filled(rect, theme::RADIUS, theme::SURFACE.gamma_multiply(hover));
    if active.is_some() {
        let bar = Rect::from_min_size(rect.min + vec2(0.0, 16.0), vec2(3.0, ROW - 32.0));
        ui.painter().rect_filled(bar, 1.0, theme::ACCENT);
    }
    theme::focus_ring(ui, &response, rect);
    let art_rect = Rect::from_min_size(rect.min + vec2(8.0, 6.0), vec2(44.0, 44.0));
    cover(ui, art_rect, art);
    if response.hovered() {
        ui.painter().rect_filled(art_rect, 4.0, Color32::from_black_alpha(130));
        icons::paint(ui.painter(), art_rect.shrink(15.0), icons::Icon::Play, theme::TEXT);
    }

    let left = art_rect.right() + 12.0;
    let right = rect.right() - 12.0;
    let usable = right - left - 64.0;
    let column = |from: f32, to: f32, top: f32, bottom: f32| {
        Rect::from_min_max(
            pos2(left + usable * from, rect.top() + top),
            pos2(left + usable * to - 12.0, rect.top() + bottom),
        )
    };
    let wide = width > 560.0;
    let title_end = if wide { 0.55 } else { 1.0 };
    let artist = if track.artist.is_empty() { unknown } else { &track.artist };
    let color = active.unwrap_or(theme::TEXT);
    clipped(ui, column(0.0, title_end, 8.0, 30.0), Align2::LEFT_CENTER, &track.title, 15.0, color);
    clipped(ui, column(0.0, title_end, 30.0, 49.0), Align2::LEFT_CENTER, artist, 12.5, theme::MUTED);
    if wide {
    clipped(ui, column(0.55, 0.9, 0.0, ROW), Align2::LEFT_CENTER, &track.album, 13.0, theme::MUTED);
    let year = track.year.map(|y| y.to_string()).unwrap_or_default();
    clipped(ui, column(0.9, 1.0, 0.0, ROW), Align2::LEFT_CENTER, &year, 13.0, theme::MUTED);
    }
    let length = time(Duration::from_secs_f64(track.duration_secs));
    let end = Rect::from_min_max(pos2(right - 60.0, rect.top()), pos2(right, rect.bottom()));
    clipped(ui, end, Align2::RIGHT_CENTER, &length, 13.0, theme::MUTED);
    if overflows(ui, &track.title, 15.0, usable * title_end - theme::S3) {
        response.on_hover_text(&track.title)
    } else {
        response
    }
}

/// İnce ilerleme çubuğu; tutamaç yalnızca üzerine gelince görünür.
pub fn slider(ui: &mut egui::Ui, value: &mut f64, max: f64, width: f32, accent: Color32) -> egui::Response {
    let sense = if max > 0.0 { Sense::click_and_drag() } else { Sense::hover() };
    let (rect, mut response) = ui.allocate_exact_size(vec2(width, 16.0), sense);
    if response.dragged() || response.clicked() {
        if let Some(pointer) = response.interact_pointer_pos() {
            *value = f64::from(((pointer.x - rect.left()) / rect.width()).clamp(0.0, 1.0)) * max;
            response.mark_changed();
        }
    }
    let ratio = if max > 0.0 { (*value / max).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let track = Rect::from_center_size(rect.center(), vec2(rect.width(), 4.0));
    let filled = Rect::from_min_size(track.min, vec2(track.width() * ratio, 4.0));
    let active = response.hovered() || response.dragged();
    ui.painter().rect_filled(track, 2.0, theme::HOVER);
    ui.painter().rect_filled(filled, 2.0, if active { accent } else { theme::TEXT });
    if active {
        ui.painter().circle_filled(pos2(filled.right(), rect.center().y), 6.0, theme::TEXT);
    }
    response
}

pub fn round_play(painter: &egui::Painter, center: egui::Pos2, radius: f32, icon: icons::Icon, fill: Color32) {
    painter.circle_filled(center, radius, fill);
    let glyph = Rect::from_center_size(center, vec2(radius * 0.8, radius * 0.8));
    icons::paint(painter, glyph, icon, theme::TEXT);
}

/// Kapağı en-boy oranını bozmadan alanı dolduracak şekilde kırpar.
pub fn cover_fill(ui: &egui::Ui, rect: Rect, art: Option<&Art>, radius: f32) {
    let Some(art) = art else {
        ui.painter().rect_filled(rect, radius, theme::HOVER);
        let glyph = Rect::from_center_size(rect.center(), vec2(32.0, 32.0));
        icons::paint(ui.painter(), glyph, icons::Icon::Note, theme::MUTED);
        return;
    };
    let size = art.texture.size_vec2();
    let ratio = (size.x / size.y) / (rect.width() / rect.height());
    let uv = if ratio > 1.0 {
        vec2(1.0 / ratio, 1.0)
    } else {
        vec2(1.0, ratio)
    };
    egui::Image::from_texture(egui::load::SizedTexture::new(art.texture.id(), rect.size()))
        .uv(Rect::from_center_size(pos2(0.5, 0.5), uv))
        .corner_radius(radius)
        .paint_at(ui, rect);
}

pub fn heading(ui: &egui::Ui, at: egui::Pos2, width: f32, text: &str, size: f32) {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        text,
        0.0,
        egui::TextFormat {
            font_id: FontId::new(size, theme::bold()),
            color: theme::TEXT,
            extra_letter_spacing: -size * 0.02,
            ..Default::default()
        },
    );
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(at, galley, theme::TEXT);
}

pub fn pill(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let fill = if active { theme::HOVER } else { Color32::TRANSPARENT };
    let edge = if active { theme::ACCENT } else { theme::BORDER };
    let text = egui::RichText::new(label).color(if active { theme::TEXT } else { theme::MUTED });
    ui.add(
        egui::Button::new(text)
            .fill(fill)
            .stroke(egui::Stroke::new(1.0_f32, edge))
            .min_size(vec2(0.0, 28.0)),
    )
}

/// Ekrandaki ana eylem. İkincil butonlar tema varsayılanını kullanır.
pub fn primary(label: &str) -> egui::Button<'_> {
    let text = egui::RichText::new(label).color(Color32::WHITE);
    egui::Button::new(text).fill(theme::ACCENT).min_size(vec2(96.0, 32.0))
}

fn overflows(ui: &egui::Ui, text: &str, size: f32, width: f32) -> bool {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(size), theme::TEXT);
    galley.size().x > width
}

fn two_lines(ui: &egui::Ui, at: egui::Pos2, width: f32, text: &str, color: Color32) -> bool {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), FontId::proportional(13.5), color, width);
    job.wrap.max_rows = 2;
    let galley = ui.painter().layout_job(job);
    let cut = galley.elided;
    ui.painter().galley(at, galley, color);
    cut
}

pub fn tile(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    art: Option<&Art>,
    width: f32,
    playing: bool,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(width, width + 68.0), Sense::click());
    let hover = theme::hover(ui, &response);
    ui.painter().rect_filled(rect, theme::RADIUS, theme::SURFACE.gamma_multiply(hover));
    let inner = width - theme::S2 * 2.0;
    let image = Rect::from_min_size(rect.min + vec2(theme::S2, theme::S2), vec2(inner, inner));
    cover_fill(ui, image, art, theme::RADIUS);
    if response.hovered() || response.has_focus() || playing {
        let fill = if playing { theme::ACCENT } else { Color32::from_black_alpha(200) };
        let glyph = if playing { icons::Icon::Equalizer } else { icons::Icon::Play };
        round_play(ui.painter(), image.right_bottom() - vec2(20.0, 20.0), 14.0, glyph, fill);
    }
    let color = if playing { theme::ACCENT_HOVER } else { theme::TEXT };
    let at = pos2(image.left(), image.bottom() + theme::S2);
    let cut = two_lines(ui, at, inner, title, color);
    let line = Rect::from_min_size(pos2(image.left(), rect.bottom() - 22.0), vec2(inner, 18.0));
    clipped(ui, line, Align2::LEFT_CENTER, subtitle, 12.5, theme::MUTED);
    theme::focus_ring(ui, &response, rect);
    if cut {
        response.on_hover_text(title)
    } else {
        response
    }
}
