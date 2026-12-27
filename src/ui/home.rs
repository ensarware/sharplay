use std::{collections::BTreeMap, sync::Arc};

use eframe::egui::{self, vec2, Align2, Rect, ScrollArea, Sense};

use super::{
    artwork::Art,
    icons, theme,
    views::{heading, menu, row, RowContext},
    widgets, Action, App, View,
};
use crate::{
    audio::{Command, Snapshot},
    library::Track,
};

const GAP: f32 = theme::S4;
const CARD: f32 = 148.0;

/// Seçili chip bir çalma listesiyse parçaları ona göre süzer.
pub fn filtered(app: &App, tracks: &[Arc<Track>]) -> Vec<Arc<Track>> {
    match app.chip.and_then(|id| app.playlists.get(id)) {
        Some(list) => tracks.iter().filter(|t| list.tracks.contains(&t.path)).cloned().collect(),
        None => tracks.to_vec(),
    }
}

fn title(ui: &mut egui::Ui, text: &str) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    widgets::heading(ui, rect.min, rect.width(), text, 20.0);
}

pub fn show(app: &mut App, ui: &mut egui::Ui, state: &Snapshot, actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    let mut tracks: Vec<Arc<Track>> = app.by_path.values().cloned().collect();
    tracks.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.path.cmp(&b.path)));
    let mut tracks = filtered(app, &tracks);
    tracks.truncate(30);
    heading(ui, text.discover);
    if tracks.is_empty() {
        ui.label(text.nothing_found);
        if app.settings.folders.is_empty() && ui.add(widgets::primary(text.add_folder)).clicked() {
            actions.push(Action::AddFolder);
        }
        return;
    }
    let featured = state.current.clone().unwrap_or_else(|| tracks[0].clone());
    let art = app.artwork.get(&featured.path);

    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, theme::S2);
        let width = ui.available_width() - theme::S3;
        hero(ui, width, &featured, art.as_ref(), text.play, text.unknown_artist, &tracks, actions);
        ui.add_space(theme::S4);
        carousel(app, ui, state, width, &tracks, actions);
        ui.add_space(theme::S4);
        recent_rows(app, ui, state, &tracks, actions);
    });
}

fn start(track: &Arc<Track>, list: &[Arc<Track>]) -> Command {
    match list.iter().position(|t| t.path == track.path) {
        Some(index) => Command::Load(list.to_vec(), index),
        None => Command::Load(vec![track.clone()], 0),
    }
}

#[allow(clippy::too_many_arguments)]
fn hero(
    ui: &mut egui::Ui,
    width: f32,
    track: &Arc<Track>,
    art: Option<&Art>,
    play: &str,
    unknown: &str,
    list: &[Arc<Track>],
    actions: &mut Vec<Action>,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 140.0), Sense::hover());
    ui.painter().rect_filled(rect, theme::RADIUS, theme::SIDE);
    let image = Rect::from_min_size(rect.min + vec2(theme::S3, theme::S3), vec2(116.0, 116.0));
    widgets::cover_fill(ui, image, art, theme::RADIUS);

    let left = image.right() + theme::S4;
    let text_width = rect.right() - left - theme::S4;
    let line = |top: f32, height: f32| {
        Rect::from_min_size(egui::pos2(left, rect.top() + top), vec2(text_width, height))
    };
    widgets::heading(ui, line(18.0, 32.0).min, text_width, &track.title, 24.0);
    let artist = if track.artist.is_empty() { unknown } else { &track.artist };
    let detail = if track.album.is_empty() { artist.to_owned() } else { format!("{artist} · {}", track.album) };
    widgets::clipped(ui, line(54.0, 20.0), Align2::LEFT_CENTER, &detail, 14.0, theme::MUTED);
    let button = Rect::from_min_size(egui::pos2(left, rect.top() + 92.0), vec2(96.0, 32.0));
    if ui.put(button, widgets::primary(play)).clicked() {
        actions.push(Action::Audio(start(track, list)));
    }
}

/// Yalnızca sığan kartlar çizilir, böylece hiçbir kart yarım kalmaz.
fn carousel(app: &mut App, ui: &mut egui::Ui, state: &Snapshot, width: f32, list: &[Arc<Track>], actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    let count = (((width + GAP) / (CARD + GAP)) as usize).max(2);
    let card = (width - GAP * (count - 1) as f32) / count as f32;
    let pages = list.len().div_ceil(count);
    app.page = app.page.min(pages.saturating_sub(1));

    ui.horizontal(|ui| {
        ui.set_width(width);
        let heading = widgets::clipped;
        let (rect, _) = ui.allocate_exact_size(vec2(width - 100.0, 28.0), Sense::hover());
        heading(ui, rect, Align2::LEFT_CENTER, text.recent, 18.0, theme::TEXT);
        if icons::button(ui, icons::Icon::Previous, 28.0, theme::MUTED, text.previous).clicked() {
            app.page = app.page.saturating_sub(1);
        }
        if icons::button(ui, icons::Icon::Next, 28.0, theme::MUTED, text.next).clicked() {
            app.page = (app.page + 1).min(pages.saturating_sub(1));
        }
    });
    ui.horizontal(|ui| {
        for (index, track) in list.iter().enumerate().skip(app.page * count).take(count) {
            let art = app.artwork.get(&track.path);
            let artist = if track.artist.is_empty() { text.unknown_artist } else { &track.artist };
            let response = widgets::tile(ui, &track.title, artist, art.as_ref(), card, is_playing(state, track));
            if response.clicked() {
                actions.push(Action::Audio(Command::Load(list.to_vec(), index)));
            }
            menu(app, &response, text, list, index, actions, |_, _| {});
        }
    });
}

fn resolve_recent(app: &mut App) -> Vec<Arc<Track>> {
    let paths: Vec<_> = app.recent.iter().cloned().collect();
    paths.iter().map(|p| app.resolve(p)).collect()
}

/// Oturumda henüz bir şey çalınmadıysa son eklenenler gösterilir.
fn recent_rows(app: &mut App, ui: &mut egui::Ui, state: &Snapshot, fallback: &[Arc<Track>], actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    let played = resolve_recent(app);
    let (heading, list) = if played.is_empty() {
        (text.recent, fallback.to_vec())
    } else {
        (text.played, played)
    };
    title(ui, heading);
    ui.spacing_mut().item_spacing.y = 4.0;
    let cx = RowContext { text, state };
    for index in 0..list.len().min(5) {
        row(app, ui, &cx, &list, index, actions, |_, _| {});
    }
}

fn is_playing(state: &Snapshot, track: &Track) -> bool {
    state.playing && state.current.as_ref().is_some_and(|c| c.path == track.path)
}

fn grid<T>(ui: &mut egui::Ui, items: &[T], mut draw: impl FnMut(&mut egui::Ui, &T, f32)) {
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        let width = ui.available_width() - 12.0;
        let columns = (((width + GAP) / (CARD + GAP)) as usize).max(2);
        let card = (width - GAP * (columns - 1) as f32) / columns as f32;
        for chunk in items.chunks(columns) {
            ui.horizontal(|ui| {
                for item in chunk {
                    draw(ui, item, card);
                }
            });
        }
    });
}

pub fn lists(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    heading(ui, text.lists);
    let items: Vec<_> = app
        .playlists
        .items
        .iter()
        .map(|p| (p.id, p.name.clone(), p.tracks.len(), p.tracks.first().cloned()))
        .collect();
    grid(ui, &items, |ui, (id, name, count, first), width| {
        let art = first.as_ref().and_then(|p| app.artwork.get(p));
        let subtitle = format!("{count} {}", text.tracks);
        if widgets::tile(ui, name, &subtitle, art.as_ref(), width, false).clicked() {
            actions.push(Action::Open(View::Playlist(*id)));
        }
    });
}

pub fn artists(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    heading(ui, text.artists);
    let mut grouped: BTreeMap<String, (usize, std::path::PathBuf)> = BTreeMap::new();
    for track in app.by_path.values().filter(|t| !t.artist.is_empty()) {
        grouped.entry(track.artist.clone()).or_insert((0, track.path.clone())).0 += 1;
    }
    let items: Vec<_> = grouped.into_iter().collect();
    grid(ui, &items, |ui, (name, (count, first)), width| {
        let art = app.artwork.get(first);
        let subtitle = format!("{count} {}", text.tracks);
        if widgets::tile(ui, name, &subtitle, art.as_ref(), width, false).clicked() {
            actions.push(Action::Search(name.clone()));
        }
    });
}

pub fn recent(app: &mut App, ui: &mut egui::Ui, state: &Snapshot, actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    heading(ui, text.played);
    let list = resolve_recent(app);
    let cx = RowContext { text, state };
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for index in 0..list.len() {
            row(app, ui, &cx, &list, index, actions, |_, _| {});
        }
    });
}
