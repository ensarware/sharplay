use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, FontFamily, Stroke};

// Yüzeyler: sıcak kömür, hafif zeytin tonlu
pub const BG: Color32 = Color32::from_rgb(0x17, 0x19, 0x14);
pub const SIDE: Color32 = Color32::from_rgb(0x14, 0x16, 0x11);
pub const SURFACE: Color32 = Color32::from_rgb(0x20, 0x22, 0x1D);
pub const CARD: Color32 = Color32::from_rgb(0x25, 0x27, 0x20);
pub const HOVER: Color32 = Color32::from_rgb(0x30, 0x34, 0x2A);
pub const BORDER: Color32 = Color32::from_rgb(0x34, 0x37, 0x2E);
// Metin ve vurgu (adaçayı yeşili)
pub const TEXT: Color32 = Color32::from_rgb(0xE7, 0xE8, 0xDF);
pub const MUTED: Color32 = Color32::from_rgb(0xA5, 0xA7, 0x9A);
pub const ACCENT: Color32 = Color32::from_rgb(0xA5, 0xC9, 0x89);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0xB8, 0xD8, 0x9E);
// 4 px tabanlı boşluk ölçeği
pub const S1: f32 = 4.0;
pub const S2: f32 = 8.0;
pub const S3: f32 = 12.0;
pub const S4: f32 = 16.0;
pub const S6: f32 = 24.0;
pub const RADIUS: f32 = 6.0;

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// Üzerine gelme durumunu 0..1 arasında, ease-out ile verir.
pub fn hover(ui: &egui::Ui, response: &egui::Response) -> f32 {
    ui.ctx().animate_bool_with_time_and_easing(
        response.id.with("hover"),
        response.hovered(),
        0.18,
        egui::emath::easing::cubic_out,
    )
}

/// Klavyeyle gezinirken özel çizilen öğelerde odak görünür kalsın.
pub fn focus_ring(ui: &egui::Ui, response: &egui::Response, rect: egui::Rect) {
    if response.has_focus() {
        let stroke = Stroke::new(1.5_f32, ACCENT_HOVER);
        ui.painter().rect_stroke(rect, RADIUS, stroke, egui::StrokeKind::Inside);
    }
}

pub fn apply(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut load = |name: &str, path: &str| {
        let Ok(bytes) = std::fs::read(path) else { return false };
        fonts.font_data.insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
        true
    };
    // exe yanındaki fonts klasöründe Inter varsa o, yoksa Segoe UI kullanılır.
    let local = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("fonts")))
        .unwrap_or_default();
    let inter = |file: &str| local.join(file).to_string_lossy().into_owned();
    let regular = load("regular", &inter("Inter-Regular.ttf"))
        || load("regular", r"C:\Windows\Fonts\segoeui.ttf");
    let semibold = load("semibold", &inter("Inter-SemiBold.ttf"))
        || load("semibold", r"C:\Windows\Fonts\seguisb.ttf");
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    if regular {
        proportional.insert(0, "regular".into());
    }
    let mut heavy = proportional.clone();
    if semibold {
        heavy.insert(0, "semibold".into());
    }
    fonts.families.insert(bold(), heavy);
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(S2, S2);
        style.spacing.button_padding = egui::vec2(S3, 6.0);
        style.interaction.selectable_labels = false;
        style.animation_time = 0.18;
        let v = &mut style.visuals;
        v.panel_fill = BG;
        v.window_fill = SURFACE;
        v.extreme_bg_color = SIDE;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = mix(SURFACE, ACCENT, 0.45);
        v.selection.stroke = Stroke::new(1.0_f32, TEXT);
        v.slider_trailing_fill = true;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = CornerRadius::same(6);
            w.bg_stroke = Stroke::new(1.0_f32, BORDER);
        }
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_HOVER);
        v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT);
        v.widgets.inactive.weak_bg_fill = HOVER;
        v.widgets.inactive.bg_fill = HOVER;
        v.widgets.hovered.weak_bg_fill = mix(HOVER, ACCENT, 0.18);
    });
}
