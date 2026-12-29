use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        Arc, Mutex, RwLock,
    },
    thread,
    time::Duration,
};

use crossbeam_channel::{unbounded, Receiver, RecvTimeoutError, Sender};
use notify::{EventKind, RecursiveMode, Watcher};
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::{metadata, storage::Repository};

#[derive(Clone, Serialize, Deserialize)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: Option<u32>,
    pub duration_secs: f64,
    pub modified: u64,
    pub size: u64,
}

#[derive(Default)]
pub struct Shared {
    tracks: RwLock<Arc<Vec<Arc<Track>>>>,
    version: AtomicU64,
    pub scanning: AtomicBool,
    pub done: AtomicUsize,
    pub total: AtomicUsize,
    pub report: Mutex<Option<Report>>,
}

#[derive(Clone, Copy)]
pub struct Report {
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
}

impl Shared {
    pub fn tracks(&self) -> Arc<Vec<Arc<Track>>> {
        self.tracks.read().map(|t| t.clone()).unwrap_or_default()
    }
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }
    fn publish(&self, list: Vec<Arc<Track>>) {
        if let Ok(mut slot) = self.tracks.write() {
            *slot = Arc::new(list);
        }
        self.version.fetch_add(1, Ordering::Release);
    }
}

enum Message {
    Folders(Vec<PathBuf>),
    Changed,
    Rescan,
}

pub struct Library {
    pub shared: Arc<Shared>,
    tx: Sender<Message>,
}

impl Library {
    pub fn start(repo: Arc<dyn Repository>, folders: Vec<PathBuf>) -> Self {
        let shared = Arc::new(Shared::default());
        let (tx, rx) = unbounded();
        let worker_shared = shared.clone();
        let watch_tx = tx.clone();
        let _ = tx.send(Message::Folders(folders));
        thread::spawn(move || worker(repo, worker_shared, rx, watch_tx));
        Self { shared, tx }
    }

    pub fn set_folders(&self, folders: Vec<PathBuf>) {
        let _ = self.tx.send(Message::Folders(folders));
    }

    pub fn rescan(&self) {
        self.shared.scanning.store(true, Ordering::Release);
        let _ = self.tx.send(Message::Rescan);
    }
}

fn worker(repo: Arc<dyn Repository>, shared: Arc<Shared>, rx: Receiver<Message>, tx: Sender<Message>) {
    let mut cache: HashMap<PathBuf, Arc<Track>> = repo
        .load_index()
        .into_iter()
        .map(|t| (t.path.clone(), Arc::new(t)))
        .collect();
    shared.publish(cache.values().cloned().collect());

    let mut folders = Vec::new();
    let mut _watcher = None;
    while let Ok(mut message) = rx.recv() {
        let mut new_folders = None;
        // Kopyalama sırasında gelen olay yağmuru bitene kadar bekle.
        loop {
            if let Message::Folders(f) = message {
                new_folders = Some(f);
            }
            match rx.recv_timeout(Duration::from_millis(800)) {
                Ok(next) => message = next,
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        if let Some(f) = new_folders {
            folders = f;
            _watcher = watch(&folders, tx.clone());
        }
        shared.scanning.store(true, Ordering::Release);
        let report = scan(&folders, &mut cache, &shared);
        if let Ok(mut slot) = shared.report.lock() {
            *slot = Some(report);
        }
        let list: Vec<Arc<Track>> = cache.values().cloned().collect();
        let refs: Vec<&Track> = list.iter().map(Arc::as_ref).collect();
        if let Err(error) = repo.save_index(&refs) {
            eprintln!("index: {error}");
        }
        shared.publish(list);
        shared.scanning.store(false, Ordering::Release);
    }
}

fn watch(folders: &[PathBuf], tx: Sender<Message>) -> Option<notify::RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if event.is_ok_and(|e| !matches!(e.kind, EventKind::Access(_))) {
            let _ = tx.send(Message::Changed);
        }
    })
    .ok()?;
    for folder in folders {
        if let Err(error) = watcher.watch(folder, RecursiveMode::Recursive) {
            eprintln!("watch {}: {error}", folder.display());
        }
    }
    Some(watcher)
}

fn scan(folders: &[PathBuf], cache: &mut HashMap<PathBuf, Arc<Track>>, shared: &Shared) -> Report {
    shared.done.store(0, Ordering::Release);
    shared.total.store(0, Ordering::Release);
    let files: Vec<PathBuf> = folders
        .iter()
        .flat_map(|f| WalkDir::new(f).into_iter().filter_map(Result::ok))
        .filter(|e| e.file_type().is_file() && metadata::is_audio(e.path()))
        .map(|e| e.into_path())
        .collect();
    shared.total.store(files.len(), Ordering::Release);

    let mut report = Report { added: 0, updated: 0, removed: 0 };
    let mut found = HashMap::new();
    for path in files {
        let track = match cache.get(&path) {
            Some(old) if (old.modified, old.size) == metadata::stamp(&path) => old.clone(),
            old => {
                if old.is_some() {
                    report.updated += 1;
                } else {
                    report.added += 1;
                }
                Arc::new(metadata::read(&path))
            }
        };
        found.insert(path, track);
        shared.done.fetch_add(1, Ordering::AcqRel);
    }
    report.removed = cache.keys().filter(|p| !found.contains_key(*p)).count();
    *cache = found;
    report
}
