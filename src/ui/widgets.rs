use std::time::Duration;

use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Sense};

use super::{artwork::Art, icons, theme};
use crate::library::Track;

pub const ROW: f32 = 48.0;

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

struct Columns {
    album: Option<(f32, f32)>,
    year: Option<f32>,
    title: (f32, f32),
}

/// Satır ve başlık aynı sütun hesabını kullanır.
fn columns(rect: Rect) -> Columns {
    let left = rect.left() + 92.0;
    let end = rect.right() - 68.0;
    let year = (rect.width() > 620.0).then(|| end - 48.0);
    let end = year.unwrap_or(end) - 12.0;
    let album = (rect.width() > 700.0).then(|| (left + (end - left) * 0.6, end));
    let title_end = album.map_or(end, |a| a.0 - 12.0);
    Columns { album, year, title: (left, title_end) }
}

fn cell(rect: Rect, from: f32, to: f32, top: f32, bottom: f32) -> Rect {
    Rect::from_min_max(pos2(from, rect.top() + top), pos2(to, rect.top() + bottom))
}

pub fn track_header(ui: &mut egui::Ui, title: &str, album: &str, year: &str, duration: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.0), Sense::hover());
    let c = columns(rect);
    let put = |from: f32, to: f32, align: Align2, text: &str| {
        clipped(ui, cell(rect, from, to, 0.0, 22.0), align, text, 12.0, theme::MUTED);
    };
    put(rect.left() + 8.0, rect.left() + 34.0, Align2::CENTER_CENTER, "#");
    put(c.title.0, c.title.1, Align2::LEFT_CENTER, title);
    if let Some((from, to)) = c.album {
        put(from, to, Align2::LEFT_CENTER, album);
    }
    if let Some(x) = c.year {
        put(x, x + 48.0, Align2::LEFT_CENTER, year);
    }
    put(rect.right() - 66.0, rect.right() - 12.0, Align2::RIGHT_CENTER, duration);
    ui.painter().hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1.0_f32, theme::BORDER));
}

pub fn track_row(
    ui: &mut egui::Ui,
    number: usize,
    track: &Track,
    art: Option<&Art>,
    unknown: &str,
    current: bool,
) -> egui::Response {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::click_and_drag());
    let hover = theme::hover(ui, &response);
    let base = if current { theme::CARD } else { Color32::TRANSPARENT };
    ui.painter().rect_filled(rect, theme::RADIUS, base);
    ui.painter().rect_filled(rect, theme::RADIUS, theme::HOVER.gamma_multiply(hover));
    theme::focus_ring(ui, &response, rect);

    let slot = Rect::from_min_size(rect.min + vec2(8.0, 0.0), vec2(26.0, ROW));
    let glyph = Rect::from_center_size(slot.center(), vec2(12.0, 12.0));
    if response.hovered() {
        icons::paint(ui.painter(), glyph, icons::Icon::Play, theme::TEXT);
    } else if current {
        icons::paint(ui.painter(), glyph, icons::Icon::Equalizer, theme::ACCENT);
    } else {
        clipped(ui, slot, Align2::CENTER_CENTER, &number.to_string(), 13.0, theme::MUTED);
    }
    let art_rect = Rect::from_min_size(rect.min + vec2(42.0, 5.0), vec2(38.0, 38.0));
    cover(ui, art_rect, art);

    let c = columns(rect);
    let artist = if track.artist.is_empty() { unknown } else { &track.artist };
    let color = if current { theme::ACCENT } else { theme::TEXT };
    let (from, to) = c.title;
    clipped(ui, cell(rect, from, to, 5.0, 25.0), Align2::LEFT_CENTER, &track.title, 14.5, color);
    clipped(ui, cell(rect, from, to, 25.0, 43.0), Align2::LEFT_CENTER, artist, 12.5, theme::MUTED);
    if let Some((from, to)) = c.album {
        clipped(ui, cell(rect, from, to, 0.0, ROW), Align2::LEFT_CENTER, &track.album, 13.0, theme::MUTED);
    }
    if let Some(x) = c.year {
        let year = track.year.map(|y| y.to_string()).unwrap_or_default();
        clipped(ui, cell(rect, x, x + 48.0, 0.0, ROW), Align2::LEFT_CENTER, &year, 13.0, theme::MUTED);
    }
    let length = time(Duration::from_secs_f64(track.duration_secs));
    let end = cell(rect, rect.right() - 66.0, rect.right() - 12.0, 0.0, ROW);
    clipped(ui, end, Align2::RIGHT_CENTER, &length, 13.0, theme::MUTED);
    if overflows(ui, &track.title, 14.5, to - from) {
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
    ui.painter().rect_filled(filled, 2.0, accent);
    if active {
        ui.painter().circle_filled(pos2(filled.right(), rect.center().y), 6.0, theme::TEXT);
    }
    response
}

pub fn round_play(painter: &egui::Painter, center: egui::Pos2, radius: f32, icon: icons::Icon, fill: Color32) {
    painter.circle_filled(center, radius, fill);
    let glyph = Rect::from_center_size(center, vec2(radius * 0.8, radius * 0.8));
    // Açık yeşil zemin üzerinde koyu, koyu zemin üzerinde açık simge.
    let ink = if fill == theme::ACCENT || fill == theme::ACCENT_HOVER { theme::BG } else { theme::TEXT };
    icons::paint(painter, glyph, icon, ink);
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
    let text = egui::RichText::new(label).color(theme::BG);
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

/// Sıradaki öğe ekranda görünecek mi? Görünmeyenlerin kapağı istenmez,
/// yoksa sınırlı önbellek her karede boşalıp yeniden dolar.
pub fn visible(ui: &egui::Ui, size: egui::Vec2) -> bool {
    ui.is_rect_visible(Rect::from_min_size(ui.cursor().min, size))
}
