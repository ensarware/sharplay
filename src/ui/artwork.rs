use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    thread,
};

use crossbeam_channel::{unbounded, Receiver, Sender};
use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions};

use crate::metadata;

const LIMIT: usize = 80;

#[derive(Clone)]
pub struct Art {
    pub texture: TextureHandle,
}

type Loaded = (PathBuf, Option<ColorImage>);

pub struct Artwork {
    cache: HashMap<PathBuf, Option<Art>>,
    order: VecDeque<PathBuf>,
    requests: Sender<PathBuf>,
    results: Receiver<Loaded>,
}

impl Artwork {
    pub fn new(ctx: egui::Context) -> Self {
        let (requests, request_rx) = unbounded::<PathBuf>();
        let (result_tx, results) = unbounded();
        thread::spawn(move || {
            for path in request_rx {
                let loaded = load(&path);
                if result_tx.send((path, loaded)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self { cache: HashMap::new(), order: VecDeque::new(), requests, results }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok((path, loaded)) = self.results.try_recv() {
            let art = loaded.map(|image| Art {
                texture: ctx.load_texture("cover", image, TextureOptions::LINEAR),
            });
            self.cache.insert(path, art);
        }
        while self.order.len() > LIMIT {
            if let Some(old) = self.order.pop_front() {
                self.cache.remove(&old);
            }
        }
    }

    pub fn get(&mut self, path: &Path) -> Option<Art> {
        if let Some(entry) = self.cache.get(path) {
            return entry.clone();
        }
        self.cache.insert(path.to_path_buf(), None);
        self.order.push_back(path.to_path_buf());
        let _ = self.requests.send(path.to_path_buf());
        None
    }
}

fn load(path: &Path) -> Option<ColorImage> {
    let bytes = metadata::cover_bytes(path)?;
    let image = image::load_from_memory(&bytes)
        .ok()?
        .resize_to_fill(320, 320, image::imageops::FilterType::Triangle)
        .to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([320, 320], image.as_raw()))
}
