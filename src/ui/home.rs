use std::{
    collections::{BTreeMap, HashMap},
    sync::Arc,
};

use eframe::egui::{self, vec2, Align2, Rect, ScrollArea, Sense};

use super::{
    artwork::Art,
    theme,
    views::{heading, row, RowContext},
    widgets, Action, App, View,
};
use crate::{
    audio::{Command, Snapshot},
    i18n::Strings,
    library::Track,
};

const GAP: f32 = theme::S3;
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

/// Karıştır düğmesi motorun mevcut karıştırma ayarını açıp listeyi yükler.
pub fn play_all(actions: &mut Vec<Action>, list: &[Arc<Track>], shuffle_on: bool, shuffled: bool) {
    if list.is_empty() {
        return;
    }
    if shuffle_on != shuffled {
        actions.push(Action::Audio(Command::ToggleShuffle));
    }
    let start = if shuffled { rand::random_range(0..list.len()) } else { 0 };
    actions.push(Action::Audio(Command::Load(list.to_vec(), start)));
}

struct Album {
    name: String,
    artist: String,
    tracks: Vec<Arc<Track>>,
}

/// En son eklenen parçaya göre sıralı albümler. `tracks` yeniden eskiye gelmeli.
fn albums(tracks: &[Arc<Track>]) -> Vec<Album> {
    let mut index: HashMap<&str, usize> = HashMap::new();
    let mut albums: Vec<Album> = Vec::new();
    for track in tracks.iter().filter(|t| !t.album.is_empty()) {
        let at = *index.entry(&track.album).or_insert_with(|| {
            albums.push(Album { name: track.album.clone(), artist: track.artist.clone(), tracks: Vec::new() });
            albums.len() - 1
        });
        albums[at].tracks.push(track.clone());
    }
    for album in &mut albums {
        album.tracks.sort_by(|a, b| a.path.cmp(&b.path));
    }
    albums
}

pub fn show(app: &mut App, ui: &mut egui::Ui, state: &Snapshot, actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    let mut all: Vec<Arc<Track>> = app.by_path.values().cloned().collect();
    all.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.path.cmp(&b.path)));
    let all = filtered(app, &all);
    heading(ui, text.discover);
    if all.is_empty() {
        ui.label(text.nothing_found);
        if app.settings.folders.is_empty() && ui.add(widgets::primary(text.add_folder)).clicked() {
            actions.push(Action::AddFolder);
        }
        return;
    }
    let albums = albums(&all);
    let recent: Vec<Arc<Track>> = all.iter().take(60).cloned().collect();
    let featured = state.current.clone().unwrap_or_else(|| recent[0].clone());
    let art = app.artwork.get(&featured.path);
    let short = ui.available_height() < 560.0;

    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(GAP, theme::S1);
        let width = ui.available_width() - theme::S2;
        let height = if short { 140.0 } else { 188.0 };
        hero(ui, width, height, state, &featured, art.as_ref(), text, &recent, actions);
        ui.add_space(theme::S4);

        let split = width >= 860.0 && !albums.is_empty();
        if split {
            let side = (width * 0.32).clamp(300.0, 520.0);
            let main = width - side - theme::S4;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = theme::S4;
                ui.vertical(|ui| {
                    ui.set_width(main);
                    track_list(app, ui, state, &recent, actions);
                });
                ui.vertical(|ui| {
                    ui.set_width(side);
                    album_grid(app, ui, state, &albums, side, 18, actions);
                });
            });
        } else {
            if !albums.is_empty() {
                let columns = ((width + GAP) / (CARD + GAP)).max(2.0) as usize;
                album_grid(app, ui, state, &albums, width, columns * 2, actions);
                ui.add_space(theme::S4);
            }
            track_list(app, ui, state, &recent, actions);
        }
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
    height: f32,
    state: &Snapshot,
    track: &Arc<Track>,
    art: Option<&Art>,
    text: &Strings,
    list: &[Arc<Track>],
    actions: &mut Vec<Action>,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    ui.painter().rect_filled(rect, 10.0, theme::SURFACE);
    let pad = theme::S3;
    let image = Rect::from_min_size(rect.min + vec2(pad, pad), vec2(height - pad * 2.0, height - pad * 2.0));
    widgets::cover_fill(ui, image, art, 8.0);

    let left = image.right() + 20.0;
    let text_width = rect.right() - left - theme::S4;
    let at = |from_bottom: f32, h: f32| {
        Rect::from_min_size(egui::pos2(left, image.bottom() - from_bottom), vec2(text_width, h))
    };
    let size = if height > 160.0 { 34.0 } else { 26.0 };
    widgets::heading(ui, at(104.0, 44.0).min, text_width, &track.title, size);
    let artist = if track.artist.is_empty() { text.unknown_artist } else { &track.artist };
    let mut detail = artist.to_owned();
    if !track.album.is_empty() {
        detail = format!("{detail} · {}", track.album);
    }
    if let Some(year) = track.year {
        detail = format!("{detail} · {year}");
    }
    widgets::clipped(ui, at(60.0, 20.0), Align2::LEFT_CENTER, &detail, 14.0, theme::MUTED);
    let play = Rect::from_min_size(egui::pos2(left, image.bottom() - 32.0), vec2(96.0, 32.0));
    if ui.put(play, widgets::primary(text.play)).clicked() {
        actions.push(Action::Audio(start(track, list)));
    }
    let shuffle = Rect::from_min_size(play.right_top() + vec2(8.0, 0.0), vec2(96.0, 32.0));
    if ui.put(shuffle, egui::Button::new(text.shuffle)).clicked() {
        play_all(actions, list, state.shuffle, true);
    }
}

fn track_list(app: &mut App, ui: &mut egui::Ui, state: &Snapshot, list: &[Arc<Track>], actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    title(ui, text.recent);
    widgets::track_header(ui, text.title, text.album, text.year, text.duration);
    let cx = RowContext { text, state };
    for index in 0..list.len() {
        row(app, ui, &cx, list, index, actions, |_, _| {});
    }
}

fn album_grid(
    app: &mut App,
    ui: &mut egui::Ui,
    state: &Snapshot,
    albums: &[Album],
    width: f32,
    limit: usize,
    actions: &mut Vec<Action>,
) {
    let text = app.settings.language.strings();
    title(ui, text.albums);
    let columns = (((width + GAP) / (CARD + GAP)) as usize).max(2);
    let card = (width - GAP * (columns - 1) as f32) / columns as f32;
    let shown = &albums[..albums.len().min(limit)];
    for chunk in shown.chunks(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for album in chunk {
                let shown = widgets::visible(ui, vec2(card, card + 68.0));
                let art = shown.then(|| app.artwork.get(&album.tracks[0].path)).flatten();
                let playing = album.tracks.iter().any(|t| is_playing(state, t));
                let artist = if album.artist.is_empty() { text.unknown_artist } else { &album.artist };
                let response = widgets::tile(ui, &album.name, artist, art.as_ref(), card, playing);
                if response.clicked() {
                    actions.push(Action::Audio(Command::Load(album.tracks.clone(), 0)));
                }
            }
        });
    }
}

fn resolve_recent(app: &mut App) -> Vec<Arc<Track>> {
    let paths: Vec<_> = app.recent.iter().cloned().collect();
    paths.iter().map(|p| app.resolve(p)).collect()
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
        let shown = widgets::visible(ui, vec2(width, width + 68.0));
        let art = first.as_ref().filter(|_| shown).and_then(|p| app.artwork.get(p));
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
        let shown = widgets::visible(ui, vec2(width, width + 68.0));
        let art = shown.then(|| app.artwork.get(first)).flatten();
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
