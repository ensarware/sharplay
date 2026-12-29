use std::time::Duration;

use eframe::egui::{self, vec2, Align, Align2, Layout, Rect, UiBuilder};

use super::{artwork::Art, icons, theme, widgets};
use crate::{
    audio::{Command, Repeat, Snapshot},
    i18n::Strings,
};

pub struct BarOutput {
    pub commands: Vec<Command>,
    pub volume_released: bool,
    pub favorite: bool,
    pub queue: bool,
}

pub fn show(
    ui: &mut egui::Ui,
    state: &Snapshot,
    art: Option<&Art>,
    text: &Strings,
    scrub: &mut Option<f64>,
    liked: bool,
) -> BarOutput {
    let mut out = BarOutput { commands: Vec::new(), volume_released: false, favorite: false, queue: false };
    let accent = theme::ACCENT;
    let full = ui.available_rect_before_wrap();
    let side = (full.width() * 0.27).clamp(200.0, 320.0);
    let left = Rect::from_min_size(full.min, vec2(side, full.height()));
    let right = Rect::from_min_max(egui::pos2(full.right() - side, full.top()), full.max);
    let middle = Rect::from_min_max(egui::pos2(left.right(), full.top()), egui::pos2(right.left(), full.bottom()));

    if let Some(track) = &state.current {
        let art_rect = Rect::from_min_size(left.min + vec2(0.0, (left.height() - 56.0) / 2.0), vec2(56.0, 56.0));
        widgets::cover(ui, art_rect, art);
        let info = Rect::from_min_max(egui::pos2(art_rect.right() + 12.0, art_rect.top()), left.max - vec2(44.0, 0.0));
        let (top, bottom) = (
            Rect::from_min_size(info.min + vec2(0.0, 6.0), vec2(info.width(), 22.0)),
            Rect::from_min_size(info.min + vec2(0.0, 30.0), vec2(info.width(), 18.0)),
        );
        widgets::clipped(ui, top, Align2::LEFT_CENTER, &track.title, 14.5, theme::TEXT);
        let artist = if track.artist.is_empty() { text.unknown_artist } else { &track.artist };
        widgets::clipped(ui, bottom, Align2::LEFT_CENTER, artist, 12.5, theme::MUTED);
        let spot = Rect::from_center_size(egui::pos2(left.right() - 24.0, left.center().y), vec2(28.0, 28.0));
        let heart = if liked { icons::Icon::HeartFull } else { icons::Icon::Heart };
        let color = if liked { accent } else { theme::MUTED };
        ui.scope_builder(UiBuilder::new().max_rect(spot), |ui| {
            out.favorite = icons::button(ui, heart, 28.0, color, text.favorites).clicked();
        });
    }

    ui.scope_builder(UiBuilder::new().max_rect(middle).layout(Layout::top_down(Align::Center)), |ui| {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = theme::S4;
            ui.add_space((ui.available_width() - 5.0 * 32.0 - 4.0 * theme::S4 - 8.0).max(0.0) / 2.0);
            let on = |active: bool| if active { accent } else { theme::MUTED };
            if icons::button(ui, icons::Icon::Shuffle, 32.0, on(state.shuffle), text.shuffle).clicked() {
                out.commands.push(Command::ToggleShuffle);
            }
            if icons::button(ui, icons::Icon::Previous, 32.0, theme::TEXT, text.previous).clicked() {
                out.commands.push(Command::Previous);
            }
            let play = if state.playing { icons::Icon::Pause } else { icons::Icon::Play };
            let (rect, response) = ui.allocate_exact_size(vec2(40.0, 40.0), egui::Sense::click());
            let radius = if response.is_pointer_button_down_on() { 17.0 } else { 18.0 };
            theme::focus_ring(ui, &response, rect);
            let fill = if response.hovered() { theme::ACCENT_HOVER } else { theme::ACCENT };
            if state.loading {
                ui.painter().circle_filled(rect.center(), radius, fill);
                let spinner = egui::Spinner::new().color(theme::BG);
                spinner.paint_at(ui, Rect::from_center_size(rect.center(), vec2(18.0, 18.0)));
            } else {
                widgets::round_play(ui.painter(), rect.center(), radius, play, fill);
            }
            if response.on_hover_text(text.play_pause).clicked() {
                out.commands.push(Command::Toggle);
            }
            if icons::button(ui, icons::Icon::Next, 32.0, theme::TEXT, text.next).clicked() {
                out.commands.push(Command::Next);
            }
            let repeat = if state.repeat == Repeat::One { icons::Icon::RepeatOne } else { icons::Icon::Repeat };
            if icons::button(ui, repeat, 32.0, on(state.repeat != Repeat::Off), text.repeat).clicked() {
                out.commands.push(Command::CycleRepeat);
            }
        });
        ui.horizontal(|ui| {
            let total = state.duration.as_secs_f64();
            let mut at = scrub.unwrap_or_else(|| state.position.as_secs_f64().min(total));
            ui.add_space(12.0);
            ui.label(widgets::time(Duration::from_secs_f64(at)));
            let width = (ui.available_width() - 64.0).max(60.0);
            let response = widgets::slider(ui, &mut at, total, width, accent);
            // Sürüklerken sürekli sarmak yerine bırakınca tek seferde atla.
            if response.dragged() {
                *scrub = Some(at);
            } else if response.drag_stopped() || response.clicked() {
                out.commands.push(Command::Seek(Duration::from_secs_f64(at)));
                *scrub = None;
            }
            ui.label(widgets::time(state.duration));
        });
    });

    ui.scope_builder(UiBuilder::new().max_rect(right).layout(Layout::right_to_left(Align::Center)), |ui| {
        out.queue = icons::button(ui, icons::Icon::Queue, 32.0, theme::MUTED, text.queue).clicked();
        ui.add_space(theme::S4);
        let mut volume = if state.muted { 0.0 } else { f64::from(state.volume) };
        let response = widgets::slider(ui, &mut volume, 1.0, 110.0, accent);
        if response.changed() {
            out.commands.push(Command::Volume(volume as f32));
        }
        out.volume_released = response.drag_stopped() || (response.changed() && !response.dragged());
        let icon = if state.muted || state.volume == 0.0 { icons::Icon::Muted } else { icons::Icon::Volume };
        if icons::button(ui, icon, 32.0, theme::MUTED, text.mute).clicked() {
            out.commands.push(Command::ToggleMute);
        }
    });
    out
}
