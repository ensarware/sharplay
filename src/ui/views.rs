use std::{path::PathBuf, sync::atomic::Ordering, sync::Arc};

use eframe::egui::{self, RichText, ScrollArea};

use super::{home, icons, theme, widgets, Action, App, Sort, View};
use crate::{
    audio::{Command, Snapshot},
    i18n::{Lang, Strings},
    library::Track,
};

pub(super) fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(22.0).family(theme::bold()));
    ui.add_space(theme::S3);
}

fn muted(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).color(theme::MUTED));
}

pub fn onboarding(app: &mut App, ctx: &egui::Context, actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    let pages = [
        (text.hello, text.hello_text),
        (text.tour, text.tour_text),
        (text.welcome, text.welcome_hint),
    ];
    egui::Modal::new(egui::Id::new("onboarding")).show(ctx, |ui| {
        ui.set_width(420.0);
        let step = app.step.min(pages.len() - 1);
        let fade = ui.ctx().animate_bool_with_time(egui::Id::new(("step", step)), true, 0.2);
        ui.scope(|ui| {
            ui.set_opacity(fade);
            ui.set_min_height(120.0);
            heading(ui, pages[step].0);
            ui.label(pages[step].1);
            if step == 2 {
                ui.add_space(8.0);
                if ui.button(text.add_folder).clicked() {
                    actions.push(Action::AddFolder);
                    actions.push(Action::FinishOnboarding);
                }
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(text.skip).clicked() {
                actions.push(Action::FinishOnboarding);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let last = step + 1 == pages.len();
                if ui.add(widgets::primary(if last { text.finish } else { text.forward })).clicked() {
                    if last {
                        actions.push(Action::FinishOnboarding);
                    } else {
                        app.step = step + 1;
                    }
                }
                if ui.add_enabled(step > 0, egui::Button::new(text.back)).clicked() {
                    app.step = step - 1;
                }
                muted(ui, format!("{} / {}", step + 1, pages.len()));
            });
        });
    });
}

pub fn sidebar(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    let item = |ui: &mut egui::Ui, selected: bool, icon: icons::Icon, label: &str| {
        let size = egui::vec2(ui.available_width(), 32.0);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        let hover = theme::hover(ui, &response);
        if selected {
            ui.painter().rect_filled(rect, theme::RADIUS, theme::HOVER);
            let bar = egui::Rect::from_min_size(rect.min + egui::vec2(0.0, 7.0), egui::vec2(3.0, 18.0));
            ui.painter().rect_filled(bar, 1.0, theme::ACCENT);
        } else {
            ui.painter().rect_filled(rect, theme::RADIUS, theme::HOVER.gamma_multiply(hover));
        }
        let color = if selected { theme::ACCENT } else { theme::MUTED };
        let glyph = egui::Rect::from_center_size(rect.left_center() + egui::vec2(18.0, 0.0), egui::vec2(15.0, 15.0));
        icons::paint(ui.painter(), glyph, icon, color);
        let area = egui::Rect::from_min_max(rect.min + egui::vec2(38.0, 0.0), rect.max - egui::vec2(8.0, 0.0));
        let ink = if selected || response.hovered() { theme::TEXT } else { theme::MUTED };
        widgets::clipped(ui, area, egui::Align2::LEFT_CENTER, label, 14.0, ink);
        theme::focus_ring(ui, &response, rect);
        response.clicked()
    };
    let group = |ui: &mut egui::Ui, label: &str| {
        ui.add_space(theme::S4);
        ui.label(RichText::new(label).size(12.0).family(theme::bold()).color(theme::MUTED));
    };
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let (mark, _) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::hover());
        ui.painter().rect_filled(mark, 8.0, theme::ACCENT);
        ui.painter().text(
            mark.center(),
            egui::Align2::CENTER_CENTER,
            "Sp",
            egui::FontId::new(16.0, theme::bold()),
            theme::BG,
        );
        ui.label(RichText::new(crate::brand::NAME).size(18.0).family(theme::bold()));
    });

    group(ui, text.browse);
    for (view, icon, label) in [
        (View::Home, icons::Icon::Home, text.discover),
        (View::Library, icons::Icon::Note, text.songs),
        (View::Lists, icons::Icon::Library, text.lists),
        (View::Artists, icons::Icon::Person, text.artists),
    ] {
        if item(ui, app.view == view, icon, label) {
            actions.push(Action::Open(view));
        }
    }
    group(ui, text.playlist_group);
    let favorites = app.favorites();
    let in_favorites = favorites.is_some_and(|id| app.view == View::Playlist(id));
    if item(ui, in_favorites, icons::Icon::Heart, text.favorites) {
        actions.push(Action::OpenFavorites);
    }
    if item(ui, app.view == View::Recent, icons::Icon::Clock, text.played) {
        actions.push(Action::Open(View::Recent));
    }
    if item(ui, app.view == View::Queue, icons::Icon::Queue, text.queue) {
        actions.push(Action::Open(View::Queue));
    }

    ui.horizontal(|ui| {
        ui.vertical(|ui| group(ui, text.my_music));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::BOTTOM), |ui| {
            if icons::button(ui, icons::Icon::Plus, 24.0, theme::MUTED, text.new_playlist).clicked() {
                actions.push(Action::CreatePlaylist);
            }
        });
    });
    let lists: Vec<_> = app
        .playlists
        .items
        .iter()
        .filter(|p| Some(p.id) != favorites)
        .map(|p| (p.id, p.name.clone(), p.tracks.len(), p.tracks.first().cloned()))
        .collect();
    for (id, name, count, first) in lists {
        let art = first.and_then(|p| app.artwork.get(&p));
        let size = egui::vec2(ui.available_width(), 44.0);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        let selected = app.view == View::Playlist(id);
        let fill = if selected { 1.0 } else { theme::hover(ui, &response) };
        ui.painter().rect_filled(rect, theme::RADIUS, theme::HOVER.gamma_multiply(fill));
        let image = egui::Rect::from_min_size(rect.min + egui::vec2(6.0, 5.0), egui::vec2(34.0, 34.0));
        widgets::cover_fill(ui, image, art.as_ref(), 4.0);
        let line = |top: f32| {
            egui::Rect::from_min_max(
                egui::pos2(image.right() + 10.0, rect.top() + top),
                egui::pos2(rect.right() - 6.0, rect.top() + top + 18.0),
            )
        };
        let ink = if selected { theme::ACCENT } else { theme::TEXT };
        widgets::clipped(ui, line(5.0), egui::Align2::LEFT_CENTER, &name, 13.5, ink);
        let detail = format!("{count} {}", text.tracks);
        widgets::clipped(ui, line(23.0), egui::Align2::LEFT_CENTER, &detail, 11.5, theme::MUTED);
        theme::focus_ring(ui, &response, rect);
        if response.clicked() {
            actions.push(Action::Open(View::Playlist(id)));
        }
    }
    ui.add_space(theme::S6);
    for (view, icon, label) in [
        (View::Sound, icons::Icon::Equalizer, text.sound),
        (View::Settings, icons::Icon::Settings, text.settings),
        (View::Donate, icons::Icon::Gift, text.donate),
        (View::About, icons::Icon::Info, text.about),
    ] {
        if item(ui, app.view == view, icon, label) {
            actions.push(Action::Open(view));
        }
    }
}

fn top_bar(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    ui.horizontal(|ui| {
        let search = egui::TextEdit::singleline(&mut app.search)
            .hint_text(text.search)
            .margin(egui::Margin::symmetric(12, 6))
            .desired_width(280.0);
        if ui.add(search).changed() {
            app.dirty = true;
            if app.view != View::Library {
                actions.push(Action::Open(View::Library));
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            scan_bar(app, ui, actions);
        });
    });
    if matches!(app.view, View::Home | View::Library) {
        ui.horizontal_wrapped(|ui| {
            if widgets::pill(ui, text.all, app.chip.is_none()).clicked() {
                app.chip = None;
            }
            for list in &app.playlists.items {
                if widgets::pill(ui, &list.name, app.chip == Some(list.id)).clicked() {
                    app.chip = Some(list.id);
                }
            }
        });
    }
    ui.add_space(8.0);
}

pub fn content(app: &mut App, ui: &mut egui::Ui, state: &Snapshot, actions: &mut Vec<Action>) {
    top_bar(app, ui, actions);
    if let Some(error) = &state.error {
        muted(ui, error.clone());
    }
    match app.view {
        View::Home => home::show(app, ui, state, actions),
        View::Lists => home::lists(app, ui, actions),
        View::Artists => home::artists(app, ui, actions),
        View::Recent => home::recent(app, ui, state, actions),
        View::Library => library(app, ui, state, actions),
        View::Playlist(id) => playlist(app, ui, state, id, actions),
        View::Queue => queue(app, ui, state, actions),
        View::Settings => settings(app, ui, actions),
        View::About => about(app, ui),
        View::Donate => donate(app, ui),
        View::Sound => sound(app, ui, actions),
    }
}

pub(super) struct RowContext<'a> {
    pub(super) text: &'static Strings,
    pub(super) state: &'a Snapshot,
}

/// Ortak satır: çift tıklama listeyi o parçadan başlatır, sağ tık menüsü sıraya/listeye ekler.
pub(super) fn row(
    app: &mut App,
    ui: &mut egui::Ui,
    cx: &RowContext,
    list: &[Arc<Track>],
    index: usize,
    actions: &mut Vec<Action>,
    extra: impl FnOnce(&mut egui::Ui, &mut Vec<Action>),
) -> egui::Response {
    let track = &list[index];
    let shown = widgets::visible(ui, egui::vec2(ui.available_width(), widgets::ROW));
    let art = shown.then(|| app.artwork.get(&track.path)).flatten();
    let playing = cx.state.current.as_ref().is_some_and(|c| c.path == track.path);
    let response = widgets::track_row(ui, index + 1, track, art.as_ref(), cx.text.unknown_artist, playing);
    if response.clicked() {
        actions.push(Action::Audio(Command::Load(list.to_vec(), index)));
    }
    menu(app, &response, cx.text, list, index, actions, extra);
    response
}

pub(super) fn menu(
    app: &App,
    response: &egui::Response,
    text: &'static Strings,
    list: &[Arc<Track>],
    index: usize,
    actions: &mut Vec<Action>,
    extra: impl FnOnce(&mut egui::Ui, &mut Vec<Action>),
) {
    let track = &list[index];
    response.context_menu(|ui| {
        if ui.button(text.play).clicked() {
            actions.push(Action::Audio(Command::Load(list.to_vec(), index)));
            ui.close();
        }
        if ui.button(text.add_queue).clicked() {
            actions.push(Action::Audio(Command::Enqueue(track.clone())));
            ui.close();
        }
        if !app.playlists.items.is_empty() {
            ui.menu_button(text.add_to_playlist, |ui| {
                for target in &app.playlists.items {
                    if ui.button(&target.name).clicked() {
                        actions.push(Action::AddToPlaylist(target.id, track.path.clone()));
                        ui.close();
                    }
                }
            });
        }
        extra(ui, actions);
    });
}

fn library(app: &mut App, ui: &mut egui::Ui, state: &Snapshot, actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    heading(ui, text.library);
    ui.horizontal(|ui| {
        let options = [
            (Sort::Title, text.title),
            (Sort::Artist, text.artist),
            (Sort::Album, text.album),
            (Sort::Year, text.year),
            (Sort::Duration, text.duration),
            (Sort::Added, text.added),
        ];
        let selected = options.iter().find(|o| o.0 == app.sort).map_or("", |o| o.1);
        egui::ComboBox::from_id_salt("sort").selected_text(selected).show_ui(ui, |ui| {
            for (sort, label) in options {
                if ui.selectable_value(&mut app.sort, sort, label).clicked() {
                    app.dirty = true;
                }
            }
        });
        let direction = if app.descending { "Z – A" } else { "A – Z" };
        if ui.button(direction).clicked() {
            app.descending = !app.descending;
            app.dirty = true;
        }
    });
    ui.add_space(8.0);
    let all = std::mem::take(&mut app.visible);
    let list = home::filtered(app, &all);
    if list.is_empty() {
        muted(ui, text.nothing_found);
    }
    let cx = RowContext { text, state };
    widgets::track_header(ui, text.title, text.album, text.year, text.duration);
    ScrollArea::vertical().auto_shrink(false).show_rows(ui, widgets::ROW, list.len(), |ui, range| {
        for index in range {
            row(app, ui, &cx, &list, index, actions, |_, _| {});
        }
    });
    app.visible = all;
}

fn playlist(app: &mut App, ui: &mut egui::Ui, state: &Snapshot, id: u64, actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    let Some(current) = app.playlists.get(id) else { return };
    let paths: Vec<PathBuf> = current.tracks.clone();
    let list: Vec<Arc<Track>> = paths.iter().map(|p| app.resolve(p)).collect();

    let art = list.first().and_then(|t| app.artwork.get(&t.path));
    let minutes = (list.iter().map(|t| t.duration_secs).sum::<f64>() / 60.0).round();
    let size = if ui.available_height() > 520.0 { 176.0 } else { 120.0 };
    ui.horizontal(|ui| {
        let (image, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
        widgets::cover_fill(ui, image, art.as_ref(), 8.0);
        ui.add_space(theme::S3);
        ui.vertical(|ui| {
            ui.add_space((size - 104.0).max(0.0));
            if let Some(entry) = app.playlists.get_mut(id) {
                let name = egui::TextEdit::singleline(&mut entry.name)
                    .frame(false)
                    .font(egui::FontId::new(32.0, theme::bold()))
                    .desired_width(f32::INFINITY);
                if ui.add(name).lost_focus() {
                    actions.push(Action::PlaylistsChanged);
                }
            }
            muted(ui, format!("{} {} · {minutes} {}", list.len(), text.tracks, text.minutes));
            ui.horizontal(|ui| {
                if ui.add_enabled(!list.is_empty(), widgets::primary(text.play)).clicked() {
                    home::play_all(actions, &list, state.shuffle, false);
                }
                if ui.add_enabled(!list.is_empty(), egui::Button::new(text.shuffle)).clicked() {
                    home::play_all(actions, &list, state.shuffle, true);
                }
                let label = if app.confirm_delete { text.confirm_delete } else { text.delete_playlist };
                if ui.add(egui::Button::new(label).frame_when_inactive(false)).clicked() {
                    if app.confirm_delete {
                        actions.push(Action::DeletePlaylist(id));
                    } else {
                        app.confirm_delete = true;
                    }
                }
            });
        });
    });
    ui.add_space(theme::S3);
    widgets::track_header(ui, text.title, text.album, text.year, text.duration);
    if list.is_empty() {
        muted(ui, text.drop_hint);
    }
    let cx = RowContext { text, state };
    let count = list.len();
    ScrollArea::vertical().auto_shrink(false).show_rows(ui, widgets::ROW, count, |ui, range| {
        for index in range {
            let response = row(app, ui, &cx, &list, index, actions, |ui, actions| {
                ui.separator();
                if index > 0 && ui.button(text.move_up).clicked() {
                    actions.push(Action::MoveInPlaylist(id, index, index - 1));
                    ui.close();
                }
                if index + 1 < count && ui.button(text.move_down).clicked() {
                    actions.push(Action::MoveInPlaylist(id, index, index + 1));
                    ui.close();
                }
                if ui.button(text.remove).clicked() {
                    actions.push(Action::RemoveFromPlaylist(id, index));
                    ui.close();
                }
            });
            response.dnd_set_drag_payload(index);
            if let Some(from) = response.dnd_release_payload::<usize>() {
                actions.push(Action::MoveInPlaylist(id, *from, index));
            }
            if !list[index].path.exists() {
                response.on_hover_text(text.missing);
            }
        }
    });
}

fn queue(app: &mut App, ui: &mut egui::Ui, state: &Snapshot, actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    heading(ui, text.queue);
    if state.upcoming.is_empty() {
        muted(ui, text.queue_empty);
    }
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        for (index, track) in state.upcoming.iter().enumerate() {
            let shown = widgets::visible(ui, egui::vec2(ui.available_width(), widgets::ROW));
            let art = shown.then(|| app.artwork.get(&track.path)).flatten();
            let response = widgets::track_row(ui, index + 1, track, art.as_ref(), text.unknown_artist, false);
            if response.clicked() {
                actions.push(Action::Audio(Command::PlayQueued(index)));
            }
            response.context_menu(|ui| {
                if ui.button(text.remove).clicked() {
                    actions.push(Action::Audio(Command::Dequeue(index)));
                    ui.close();
                }
            });
        }
    });
}

fn group(ui: &mut egui::Ui, title: &str) {
    ui.label(RichText::new(title).size(15.0).family(theme::bold()));
    ui.add_space(theme::S1);
}

fn settings(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    let [library, playback, window] = match app.settings.language {
        Lang::Tr => ["Kütüphane", "Oynatma", "Pencere ve Tepsi"],
        Lang::En => ["Library", "Playback", "Window & Tray"],
    };
    heading(ui, text.settings);
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        let width = (ui.available_width() - theme::S3).min(960.0);
        ui.set_max_width(width);
        let count = if width >= 700.0 { 2 } else { 1 };
        let mut changed = false;
        ui.spacing_mut().item_spacing.x = 48.0;
        ui.columns(count, |columns| {
            for column in columns.iter_mut() {
                column.spacing_mut().item_spacing = egui::vec2(theme::S2, theme::S2);
            }

            let ui = &mut columns[0];
            group(ui, library);
            for (index, folder) in app.settings.folders.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(text.remove).clicked() {
                            actions.push(Action::RemoveFolder(index));
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let path = folder.display().to_string();
                            ui.add(egui::Label::new(&path).truncate()).on_hover_text(path);
                        });
                    });
                });
            }
            if ui.button(text.add_folder).clicked() {
                actions.push(Action::AddFolder);
            }

            ui.add_space(theme::S6);
            group(ui, playback);
            let s = &mut app.settings;
            changed |= ui.checkbox(&mut s.gapless, text.gapless).changed();
            changed |= transition(ui, &mut s.fade_secs, text.fade, text.seconds);
            changed |= transition(ui, &mut s.crossfade_secs, text.crossfade, text.seconds);

            // Dar pencerede ikinci grup aynı sütunun altına iner.
            let last = columns.len() - 1;
            let ui = &mut columns[last];
            if last == 0 {
                ui.add_space(theme::S6);
            }
            group(ui, window);
            changed |= ui.checkbox(&mut s.close_to_tray, text.close_tray).changed();
            changed |= ui.checkbox(&mut s.minimize_to_tray, text.minimize_tray).changed();
            ui.horizontal(|ui| {
                ui.label(text.language);
                changed |= ui.selectable_value(&mut s.language, Lang::Tr, "Türkçe").changed();
                changed |= ui.selectable_value(&mut s.language, Lang::En, "English").changed();
            });

            ui.add_space(theme::S6);
            group(ui, "Discord");
            changed |= ui.checkbox(&mut s.discord_enabled, text.discord).changed();
            if s.discord_enabled {
                ui.label(text.discord_id);
                let field = egui::TextEdit::singleline(&mut s.discord_app_id).desired_width(f32::INFINITY);
                changed |= ui.add(field).lost_focus();
            }
        });
        if changed {
            actions.push(Action::SettingsChanged);
        }
    });
}

fn transition(ui: &mut egui::Ui, secs: &mut f32, label: &str, unit: &str) -> bool {
    let mut on = *secs > 0.0;
    let mut changed = ui.checkbox(&mut on, label).changed();
    if changed {
        *secs = if on { 1.5 } else { 0.0 };
    }
    if on {
        let slider = egui::Slider::new(secs, 1.0..=5.0)
            .step_by(0.1)
            .fixed_decimals(1)
            .suffix(format!(" {unit}"));
        changed |= ui.add(slider).changed();
    }
    changed
}

fn about(app: &App, ui: &mut egui::Ui) {
    let text = app.settings.language.strings();
    heading(ui, crate::brand::NAME);
    ui.label(RichText::new(crate::brand::SLOGAN).size(16.0).color(theme::ACCENT_HOVER));
    ui.add_space(8.0);
    ui.label(text.about_text);
    muted(ui, format!("{} {}", text.version, env!("CARGO_PKG_VERSION")));
}

fn donate(app: &App, ui: &mut egui::Ui) {
    let text = app.settings.language.strings();
    heading(ui, text.donate);
    if crate::donation::OPTIONS.is_empty() {
        muted(ui, text.donate_soon);
    }
    for option in crate::donation::OPTIONS {
        ui.hyperlink_to(option.label, option.url);
    }
}

fn scan_bar(app: &App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    let shared = &app.library.shared;
    let scanning = shared.scanning.load(Ordering::Acquire);
    ui.horizontal(|ui| {
        let button = egui::Button::new(text.rescan).frame_when_inactive(false);
        if ui.add_enabled(!scanning, button).clicked() {
            actions.push(Action::Rescan);
        }
        if scanning {
            let done = shared.done.load(Ordering::Acquire);
            let total = shared.total.load(Ordering::Acquire);
            let ratio = if total == 0 { 0.0 } else { done as f32 / total as f32 };
            ui.add(egui::ProgressBar::new(ratio).desired_width(160.0).text(format!("{done} / {total}")));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        } else if let Some(r) = shared.report.lock().ok().and_then(|r| *r) {
            muted(
                ui,
                format!(
                    "{} {}, {} {}, {} {}",
                    r.added, text.new_count, r.updated, text.changed_count, r.removed, text.removed_count
                ),
            );
        }
    });
}

const PRESETS: [(&str, [f32; 10]); 6] = [
    ("Flat", [0.0; 10]),
    ("Bass Boost", [6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Vocal", [-2.0, -2.0, -1.0, 1.0, 3.0, 4.0, 3.0, 2.0, 0.0, -1.0]),
    ("Rock", [4.0, 3.0, 2.0, 0.0, -1.0, -1.0, 1.0, 3.0, 4.0, 4.0]),
    ("Pop", [-1.0, 0.0, 2.0, 3.0, 4.0, 3.0, 1.0, 0.0, -1.0, -1.0]),
    ("Classical", [3.0, 2.0, 1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 2.0, 3.0]),
];

fn sound(app: &mut App, ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let text = app.settings.language.strings();
    heading(ui, text.sound);
    let s = &mut app.settings;
    let (mut changed, mut save) = (false, false);
    // Kaydırıcı sürüklenirken diske yazılmaz.
    let mut track = |r: egui::Response| {
        changed |= r.changed();
        save |= r.drag_stopped() || (r.changed() && !r.dragged());
    };
    ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        track(ui.checkbox(&mut s.eq_enabled, text.eq_on));
        ui.horizontal_wrapped(|ui| {
            for (name, gains) in PRESETS {
                let mut response = widgets::pill(ui, name, s.eq_gains == gains);
                if response.clicked() {
                    s.eq_gains = gains;
                    s.eq_enabled = true;
                    response.mark_changed();
                }
                track(response);
            }
            let mut reset = ui.button(text.reset);
            if reset.clicked() {
                s.eq_gains = [0.0; 10];
                s.preamp_db = 0.0;
                reset.mark_changed();
            }
            track(reset);
        });
        ui.add_enabled_ui(s.eq_enabled, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().slider_width = 160.0;
                for (gain, frequency) in s.eq_gains.iter_mut().zip(crate::audio::dsp::BANDS) {
                    ui.vertical(|ui| {
                        ui.set_width(40.0);
                        ui.label(format!("{:+.0}", *gain));
                        track(ui.add(egui::Slider::new(gain, -12.0..=12.0).vertical().step_by(0.5).show_value(false)));
                        let label = if frequency >= 1000.0 {
                            format!("{}k", frequency / 1000.0)
                        } else {
                            format!("{frequency}")
                        };
                        muted(ui, label);
                    });
                }
            });
            ui.label(text.preamp);
            track(ui.add(egui::Slider::new(&mut s.preamp_db, -12.0..=12.0).step_by(0.5).suffix(" dB")));
        });
        ui.separator();
        track(ui.checkbox(&mut s.normalize, text.normalize));
        ui.add_enabled_ui(s.normalize, |ui| {
            ui.label(text.target);
            track(ui.add(egui::Slider::new(&mut s.target_db, -23.0..=-11.0).step_by(1.0).suffix(" dB")));
        });
    });
    if changed || save {
        actions.push(Action::DspChanged(save));
    }
}
