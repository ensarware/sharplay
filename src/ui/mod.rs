mod artwork;
mod home;
mod icons;
mod player_bar;
mod theme;
mod views;
mod widgets;

use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use eframe::egui;
use walkdir::WalkDir;

use crate::{
    audio::{Command, Engine, Options, Snapshot},
    config::{self, Settings},
    library::{Library, Track},
    metadata,
    playlists::Playlists,
    storage::{JsonRepository, Repository},
    system_integration::{self, tray::Tray, window, DiscordConfig},
};

#[derive(Clone, Copy, PartialEq)]
pub enum View {
    Home,
    Library,
    Lists,
    Artists,
    Recent,
    Playlist(u64),
    Queue,
    Settings,
    About,
    Donate,
    Sound,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    Title,
    Artist,
    Album,
    Year,
    Duration,
    Added,
}

pub enum Action {
    Open(View),
    Audio(Command),
    CreatePlaylist,
    OpenFavorites,
    ToggleFavorite(PathBuf),
    Search(String),
    DeletePlaylist(u64),
    AddToPlaylist(u64, PathBuf),
    RemoveFromPlaylist(u64, usize),
    MoveInPlaylist(u64, usize, usize),
    PlaylistsChanged,
    AddFolder,
    RemoveFolder(usize),
    SettingsChanged,
    Rescan,
    DspChanged(bool),
    FinishOnboarding,
}

pub struct App {
    repo: Arc<dyn Repository>,
    settings: Settings,
    playlists: Playlists,
    library: Library,
    engine: Engine,
    artwork: artwork::Artwork,
    discord: Arc<Mutex<DiscordConfig>>,
    tray: Option<Tray>,
    hwnd: Option<isize>,
    quit: Arc<AtomicBool>,

    view: View,
    shown_view: View,
    view_since: f64,
    step: usize,
    chip: Option<u64>,
    page: usize,
    recent: VecDeque<PathBuf>,
    search: String,
    sort: Sort,
    descending: bool,
    scrub: Option<f64>,
    confirm_delete: bool,

    library_version: u64,
    by_path: HashMap<PathBuf, Arc<Track>>,
    external: HashMap<PathBuf, Arc<Track>>,
    visible: Vec<Arc<Track>>,
    dirty: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::apply(&cc.egui_ctx);
        let repo: Arc<dyn Repository> = Arc::new(JsonRepository::new(config::data_dir()));
        let mut settings = repo.load_settings();
        // Eski sürümden kalan uzun çapraz geçiş değerlerini yeni aralığa çek.
        if settings.crossfade_secs > 0.0 {
            settings.crossfade_secs = settings.crossfade_secs.clamp(1.0, 2.0);
        }
        let playlists = Playlists { items: repo.load_playlists() };
        let library = Library::start(repo.clone(), settings.folders.clone());
        // Önceki sürümden gelen kullanıcıya karşılama ekranı gösterme.
        if !settings.folders.is_empty() {
            settings.onboarded = true;
        }
        let engine = Engine::start(Options::from_settings(&settings), settings.volume, settings.dsp());
        // İşçi normalizasyon durumunu bu komutla öğrenir.
        engine.send(Command::Dsp(settings.dsp()));
        let discord = Arc::new(Mutex::new(DiscordConfig::from_settings(&settings)));
        let hwnd = window::handle(cc);
        system_integration::start(engine.clone(), hwnd, discord.clone());
        let quit = Arc::new(AtomicBool::new(false));
        let tray = hwnd.and_then(|h| {
            Tray::new(h, engine.clone(), cc.egui_ctx.clone(), quit.clone(), settings.language.strings())
        });
        let mut app = Self {
            repo,
            settings,
            playlists,
            library,
            engine,
            artwork: artwork::Artwork::new(cc.egui_ctx.clone()),
            discord,
            tray,
            hwnd,
            quit,
            view: View::Home,
            shown_view: View::Home,
            view_since: 0.0,
            step: 0,
            chip: None,
            page: 0,
            recent: VecDeque::new(),
            search: String::new(),
            sort: Sort::Title,
            descending: false,
            scrub: None,
            confirm_delete: false,
            library_version: 0,
            by_path: HashMap::new(),
            external: HashMap::new(),
            visible: Vec::new(),
            dirty: true,
        };
        app.add_files(std::env::args_os().skip(1).map(PathBuf::from).collect());
        app
    }

    fn resolve(&mut self, path: &PathBuf) -> Arc<Track> {
        if let Some(track) = self.by_path.get(path) {
            return track.clone();
        }
        self.external
            .entry(path.clone())
            .or_insert_with(|| Arc::new(metadata::read(path)))
            .clone()
    }

    // Favoriler ayrı bir state değil, ayrılmış adlı sıradan bir çalma listesi.
    fn favorites(&self) -> Option<u64> {
        self.playlists
            .items
            .iter()
            .find(|p| p.name == "Favoriler" || p.name == "Favorites")
            .map(|p| p.id)
    }

    fn favorites_or_create(&mut self) -> u64 {
        match self.favorites() {
            Some(id) => id,
            None => self.playlists.create(self.settings.language.strings().favorites),
        }
    }

    fn save_playlists(&self) {
        if let Err(error) = self.repo.save_playlists(&self.playlists.items) {
            eprintln!("playlists: {error}");
        }
    }

    fn save_settings(&self) {
        if let Err(error) = self.repo.save_settings(&self.settings) {
            eprintln!("settings: {error}");
        }
    }

    /// Bırakılan veya exe ile açılan dosyalar çalınmaz, yalnızca listeye eklenir.
    fn add_files(&mut self, paths: Vec<PathBuf>) {
        let files: Vec<PathBuf> = paths
            .iter()
            .flat_map(|p| WalkDir::new(p).sort_by_file_name().into_iter().filter_map(Result::ok))
            .filter(|e| e.file_type().is_file() && metadata::is_audio(e.path()))
            .map(|e| e.into_path())
            .collect();
        if files.is_empty() {
            return;
        }
        let id = match self.view {
            View::Playlist(id) => id,
            _ => {
                let name = self.settings.language.strings().dropped;
                let existing = self.playlists.items.iter().find(|p| p.name == name).map(|p| p.id);
                existing.unwrap_or_else(|| self.playlists.create(name))
            }
        };
        self.playlists.add(id, files);
        self.view = View::Playlist(id);
        self.save_playlists();
    }

    fn refresh(&mut self) {
        let version = self.library.shared.version();
        if version != self.library_version {
            self.library_version = version;
            self.by_path = self.library.shared.tracks().iter().map(|t| (t.path.clone(), t.clone())).collect();
            self.dirty = true;
        }
        if !std::mem::take(&mut self.dirty) {
            return;
        }
        let query = fold(&self.search);
        let mut list: Vec<Arc<Track>> = self
            .by_path
            .values()
            .filter(|t| query.is_empty() || fold(&t.title).contains(&query) || fold(&t.artist).contains(&query))
            .cloned()
            .collect();
        list.sort_by_cached_key(|t| {
            let text = match self.sort {
                Sort::Artist => fold(&t.artist),
                Sort::Album => fold(&t.album),
                _ => String::new(),
            };
            let number = match self.sort {
                Sort::Year => u64::from(t.year.unwrap_or(0)),
                Sort::Duration => (t.duration_secs * 1000.0) as u64,
                Sort::Added => t.modified,
                _ => 0,
            };
            (text, number, fold(&t.title), t.path.clone())
        });
        if self.descending {
            list.reverse();
        }
        self.visible = list;
    }

    fn apply(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Open(view) => {
                self.view = view;
                self.confirm_delete = false;
            }
            Action::Audio(command) => self.engine.send(command),
            Action::OpenFavorites => {
                let id = self.favorites_or_create();
                self.view = View::Playlist(id);
                self.save_playlists();
            }
            Action::ToggleFavorite(path) => {
                let id = self.favorites_or_create();
                if let Some(list) = self.playlists.get_mut(id) {
                    match list.tracks.iter().position(|p| *p == path) {
                        Some(at) => {
                            list.tracks.remove(at);
                        }
                        None => list.tracks.push(path),
                    }
                }
                self.save_playlists();
            }
            Action::Search(query) => {
                self.search = query;
                self.view = View::Library;
                self.dirty = true;
            }
            Action::Rescan => self.library.rescan(),
            Action::DspChanged(save) => {
                self.engine.send(Command::Dsp(self.settings.dsp()));
                if save {
                    self.save_settings();
                }
            }
            Action::FinishOnboarding => {
                self.settings.onboarded = true;
                self.save_settings();
            }
            Action::CreatePlaylist => {
                let name = self.settings.language.strings().playlist_name;
                let id = self.playlists.create(&format!("{name} {}", self.playlists.items.len() + 1));
                self.view = View::Playlist(id);
                self.save_playlists();
            }
            Action::DeletePlaylist(id) => {
                self.playlists.remove(id);
                self.view = View::Home;
                self.confirm_delete = false;
                self.save_playlists();
            }
            Action::AddToPlaylist(id, path) => {
                self.playlists.add(id, [path]);
                self.save_playlists();
            }
            Action::RemoveFromPlaylist(id, index) => {
                if let Some(list) = self.playlists.get_mut(id) {
                    if index < list.tracks.len() {
                        list.tracks.remove(index);
                    }
                }
                self.save_playlists();
            }
            Action::MoveInPlaylist(id, from, to) => {
                self.playlists.move_track(id, from, to);
                self.save_playlists();
            }
            Action::PlaylistsChanged => self.save_playlists(),
            Action::AddFolder => {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    if !self.settings.folders.contains(&folder) {
                        self.settings.folders.push(folder);
                        self.library.set_folders(self.settings.folders.clone());
                        self.save_settings();
                    }
                }
            }
            Action::RemoveFolder(index) => {
                if index < self.settings.folders.len() {
                    self.settings.folders.remove(index);
                    self.library.set_folders(self.settings.folders.clone());
                    self.save_settings();
                }
            }
            Action::SettingsChanged => {
                self.engine.send(Command::Options(Options::from_settings(&self.settings)));
                if let Ok(mut config) = self.discord.lock() {
                    *config = DiscordConfig::from_settings(&self.settings);
                }
                if let Some(tray) = &self.tray {
                    tray.relabel(self.settings.language.strings());
                }
                self.save_settings();
            }
        }
        ctx.request_repaint();
    }

    fn handle_window(&mut self, ctx: &egui::Context) {
        let (close, minimized) = ctx.input(|i| (i.viewport().close_requested(), i.viewport().minimized));
        // Tepsi simgesi yoksa pencereyi asla gizleme, geri getirilemez.
        let (Some(hwnd), Some(_)) = (self.hwnd, &self.tray) else { return };
        if close && self.settings.close_to_tray && !self.quit.load(Ordering::Acquire) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            window::hide(hwnd);
        } else if minimized == Some(true) && self.settings.minimize_to_tray {
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            window::hide(hwnd);
        }
    }

    fn player_bar(&mut self, ctx: &egui::Context, state: &Snapshot, actions: &mut Vec<Action>) {
        let text = self.settings.language.strings();
        let current = state.current.as_ref().map(|t| t.path.clone());
        let art = current.as_ref().and_then(|p| self.artwork.get(p));
        let liked = current.as_ref().is_some_and(|p| {
            self.favorites()
                .and_then(|id| self.playlists.get(id))
                .is_some_and(|list| list.tracks.contains(p))
        });
        let frame = egui::Frame::new().fill(theme::SIDE).inner_margin(egui::Margin::symmetric(16, 8));
        let out = egui::TopBottomPanel::bottom("player")
            .exact_height(88.0)
            .frame(frame)
            .show(ctx, |ui| player_bar::show(ui, state, art.as_ref(), text, &mut self.scrub, liked))
            .inner;
        for command in out.commands {
            if let Command::Volume(v) = command {
                self.settings.volume = v;
            }
            self.engine.send(command);
        }
        if out.volume_released {
            self.save_settings();
        }
        if out.queue {
            actions.push(Action::Open(View::Queue));
        }
        if let (true, Some(path)) = (out.favorite, current) {
            actions.push(Action::ToggleFavorite(path));
        }
    }
}

/// Türkçe İ/I eşlemesini de gözeten, büyük-küçük harf duyarsız karşılaştırma anahtarı.
fn fold(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'İ' | 'I' | 'ı' => 'i',
            other => other.to_lowercase().next().unwrap_or(other),
        })
        .collect()
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.handle_window(ctx);
        self.artwork.poll(ctx);
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            self.add_files(dropped);
        }
        self.refresh();
        let state = self.engine.snapshot();
        let mut actions = Vec::new();
        if let Some(track) = state.current.as_ref().filter(|_| state.playing) {
            if self.recent.front() != Some(&track.path) {
                self.recent.retain(|p| p != &track.path);
                self.recent.push_front(track.path.clone());
                self.recent.truncate(30);
            }
        }

        self.player_bar(ctx, &state, &mut actions);
        egui::SidePanel::left("nav")
            .exact_width(208.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(theme::SIDE).inner_margin(12))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink(false)
                    .show(ui, |ui| views::sidebar(self, ui, &mut actions));
            });

        let now = ctx.input(|i| i.time);
        if self.shown_view != self.view {
            self.shown_view = self.view;
            self.view_since = now;
        }
        // Yalnızca geçiş sürerken yeniden çizim istenir.
        let progress = ((now - self.view_since) / 0.2).clamp(0.0, 1.0) as f32;
        if progress < 1.0 {
            ctx.request_repaint();
        }
        let eased = 1.0 - (1.0 - progress).powi(3);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::symmetric(24, 16)))
            .show(ctx, |ui| {
                ui.set_opacity(eased);
                ui.add_space((1.0 - eased) * 8.0);
                views::content(self, ui, &state, &mut actions);
            });
        if !self.settings.onboarded {
            views::onboarding(self, ctx, &mut actions);
        }

        for action in actions {
            self.apply(action, ctx);
        }
        ctx.request_repaint_after(Duration::from_millis(if state.playing { 200 } else { 500 }));
    }
}
