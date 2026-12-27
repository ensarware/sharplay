use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub id: u64,
    pub name: String,
    pub tracks: Vec<PathBuf>,
}

#[derive(Default)]
pub struct Playlists {
    pub items: Vec<Playlist>,
}

impl Playlists {
    pub fn create(&mut self, name: &str) -> u64 {
        let id = self.items.iter().map(|p| p.id).max().unwrap_or(0) + 1;
        self.items.push(Playlist { id, name: name.to_owned(), tracks: Vec::new() });
        id
    }

    pub fn get(&self, id: u64) -> Option<&Playlist> {
        self.items.iter().find(|p| p.id == id)
    }

    pub fn get_mut(&mut self, id: u64) -> Option<&mut Playlist> {
        self.items.iter_mut().find(|p| p.id == id)
    }

    pub fn remove(&mut self, id: u64) {
        self.items.retain(|p| p.id != id);
    }

    pub fn add(&mut self, id: u64, paths: impl IntoIterator<Item = PathBuf>) {
        if let Some(list) = self.get_mut(id) {
            list.tracks.extend(paths);
        }
    }

    pub fn move_track(&mut self, id: u64, from: usize, to: usize) {
        if let Some(list) = self.get_mut(id) {
            if from < list.tracks.len() && to < list.tracks.len() {
                let item = list.tracks.remove(from);
                list.tracks.insert(to, item);
            }
        }
    }
}
