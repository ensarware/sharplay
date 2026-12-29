use eframe::egui::{self, pos2, vec2, Color32, Pos2, Rect, Sense, Shape, Stroke};

use super::theme::{self, TEXT};

#[derive(Clone, Copy)]
pub enum Icon {
    Play,
    Pause,
    Next,
    Previous,
    Shuffle,
    Repeat,
    RepeatOne,
    Volume,
    Muted,
    Note,
    Home,
    Library,
    Plus,
    Queue,
    Settings,
    Heart,
    HeartFull,
    Info,
    Gift,
    Person,
    Clock,
    Equalizer,
}

pub fn button(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32, hint: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    if response.hovered() || response.has_focus() {
        ui.painter().circle_filled(rect.center(), size / 2.0, theme::HOVER);
    }
    let color = if response.hovered() { TEXT } else { color };
    paint(ui.painter(), rect.shrink(size * 0.24), icon, color);
    super::theme::focus_ring(ui, &response, rect);
    response.on_hover_text(hint)
}

/// Simgeler 0..1 koordinatlarında çizilir; emoji ya da simge fontu gerekmez.
pub fn paint(painter: &egui::Painter, r: Rect, icon: Icon, color: Color32) {
    let p = |x: f32, y: f32| -> Pos2 { pos2(r.left() + x * r.width(), r.top() + y * r.height()) };
    let stroke = Stroke::new(1.5_f32, color);
    let fill = |points: Vec<Pos2>| painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    let line = |points: Vec<Pos2>| painter.add(Shape::line(points, stroke));
    let bar = |x: f32, w: f32| painter.rect_filled(Rect::from_min_max(p(x, 0.05), p(x + w, 0.95)), 1.0, color);
    match icon {
        Icon::Play => {
            fill(vec![p(0.15, 0.0), p(0.95, 0.5), p(0.15, 1.0)]);
        }
        Icon::Pause => {
            bar(0.15, 0.24);
            bar(0.61, 0.24);
        }
        Icon::Next => {
            fill(vec![p(0.05, 0.05), p(0.75, 0.5), p(0.05, 0.95)]);
            bar(0.78, 0.16);
        }
        Icon::Previous => {
            fill(vec![p(0.95, 0.05), p(0.95, 0.95), p(0.25, 0.5)]);
            bar(0.06, 0.16);
        }
        Icon::Shuffle => {
            line(vec![p(0.0, 0.2), p(0.25, 0.2), p(0.7, 0.8), p(1.0, 0.8)]);
            line(vec![p(0.0, 0.8), p(0.25, 0.8), p(0.7, 0.2), p(1.0, 0.2)]);
            line(vec![p(0.82, 0.03), p(1.0, 0.2), p(0.82, 0.37)]);
            line(vec![p(0.82, 0.63), p(1.0, 0.8), p(0.82, 0.97)]);
        }
        Icon::Repeat | Icon::RepeatOne => {
            line(vec![p(0.05, 0.55), p(0.05, 0.2), p(0.95, 0.2)]);
            line(vec![p(0.95, 0.45), p(0.95, 0.8), p(0.05, 0.8)]);
            line(vec![p(0.78, 0.02), p(0.97, 0.2), p(0.78, 0.38)]);
            line(vec![p(0.22, 0.62), p(0.03, 0.8), p(0.22, 0.98)]);
            if matches!(icon, Icon::RepeatOne) {
                line(vec![p(0.42, 0.45), p(0.54, 0.38), p(0.54, 0.66)]);
            }
        }
        Icon::Volume | Icon::Muted => {
            painter.rect_filled(Rect::from_min_max(p(0.0, 0.32), p(0.22, 0.68)), 0.0, color);
            fill(vec![p(0.2, 0.32), p(0.5, 0.05), p(0.5, 0.95), p(0.2, 0.68)]);
            if matches!(icon, Icon::Volume) {
                line(vec![p(0.68, 0.3), p(0.78, 0.5), p(0.68, 0.7)]);
                line(vec![p(0.82, 0.12), p(1.0, 0.5), p(0.82, 0.88)]);
            } else {
                line(vec![p(0.65, 0.32), p(1.0, 0.68)]);
                line(vec![p(1.0, 0.32), p(0.65, 0.68)]);
            }
        }
        Icon::Home => {
            line(vec![p(0.0, 0.48), p(0.5, 0.05), p(1.0, 0.48)]);
            line(vec![p(0.14, 0.4), p(0.14, 0.95), p(0.86, 0.95), p(0.86, 0.4)]);
        }
        Icon::Library => {
            line(vec![p(0.1, 0.05), p(0.1, 0.95)]);
            line(vec![p(0.45, 0.05), p(0.45, 0.95)]);
            line(vec![p(0.7, 0.08), p(0.95, 0.93)]);
        }
        Icon::Plus => {
            line(vec![p(0.5, 0.05), p(0.5, 0.95)]);
            line(vec![p(0.05, 0.5), p(0.95, 0.5)]);
        }
        Icon::Queue => {
            line(vec![p(0.0, 0.2), p(1.0, 0.2)]);
            line(vec![p(0.0, 0.5), p(1.0, 0.5)]);
            line(vec![p(0.0, 0.8), p(0.6, 0.8)]);
        }
        Icon::Settings => {
            for (y, x) in [(0.2, 0.68), (0.5, 0.3), (0.8, 0.58)] {
                line(vec![p(0.0, y), p(1.0, y)]);
                painter.circle_filled(p(x, y), r.width() * 0.13, color);
            }
        }
        Icon::Heart | Icon::HeartFull => {
            let outline: Vec<Pos2> = (0..=32)
                .map(|step| {
                    let a = step as f32 / 32.0 * std::f32::consts::TAU;
                    let x = 16.0 * a.sin().powi(3);
                    let y = 13.0 * a.cos() - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos();
                    p(0.5 + x / 34.0, 0.45 - y / 34.0)
                })
                .collect();
            if matches!(icon, Icon::HeartFull) {
                let center = p(0.5, 0.45);
                for pair in outline.windows(2) {
                    fill(vec![center, pair[0], pair[1]]);
                }
            }
            line(outline);
        }
        Icon::Info => {
            painter.circle_stroke(r.center(), r.width() * 0.5, stroke);
            line(vec![p(0.5, 0.45), p(0.5, 0.75)]);
            painter.circle_filled(p(0.5, 0.27), 1.2, color);
        }
        Icon::Gift => {
            line(vec![p(0.05, 0.35), p(0.95, 0.35), p(0.95, 0.95), p(0.05, 0.95), p(0.05, 0.35)]);
            line(vec![p(0.5, 0.35), p(0.5, 0.95)]);
            line(vec![p(0.5, 0.35), p(0.25, 0.08), p(0.5, 0.35), p(0.75, 0.08)]);
        }
        Icon::Person => {
            painter.circle_stroke(p(0.5, 0.3), r.width() * 0.22, stroke);
            line(vec![p(0.08, 0.95), p(0.18, 0.68), p(0.82, 0.68), p(0.92, 0.95)]);
        }
        Icon::Clock => {
            painter.circle_stroke(r.center(), r.width() * 0.5, stroke);
            line(vec![p(0.5, 0.22), p(0.5, 0.5), p(0.72, 0.62)]);
        }
        Icon::Equalizer => {
            for (x, top) in [(0.1, 0.45), (0.5, 0.05), (0.9, 0.65)] {
                line(vec![p(x, top), p(x, 0.95)]);
            }
        }
        Icon::Note => {
            painter.circle_filled(p(0.3, 0.8), r.width() * 0.18, color);
            line(vec![p(0.45, 0.8), p(0.45, 0.1), p(0.85, 0.25)]);
        }
    }
}
