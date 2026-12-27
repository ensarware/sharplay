use std::{fs, io, path::PathBuf};

use serde::{de::DeserializeOwned, Serialize};

use crate::{config::Settings, library::Track, playlists::Playlist};

/// SQLite'a geçerken yalnızca bu trait'i yeniden uygulamak yeterli.
pub trait Repository: Send + Sync {
    fn load_settings(&self) -> Settings;
    fn save_settings(&self, value: &Settings) -> io::Result<()>;
    fn load_playlists(&self) -> Vec<Playlist>;
    fn save_playlists(&self, value: &[Playlist]) -> io::Result<()>;
    fn load_index(&self) -> Vec<Track>;
    fn save_index(&self, value: &[&Track]) -> io::Result<()>;
}

pub struct JsonRepository {
    dir: PathBuf,
}

impl JsonRepository {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn read<T: DeserializeOwned + Default>(&self, name: &str) -> T {
        let path = self.dir.join(name);
        let Ok(bytes) = fs::read(&path) else {
            return T::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            // Bozuk dosyanın üstüne yazmadan önce bir kopyasını sakla.
            let _ = fs::copy(&path, path.with_extension("bak"));
            T::default()
        })
    }

    fn write<T: Serialize + ?Sized>(&self, name: &str, value: &T) -> io::Result<()> {
        let target = self.dir.join(name);
        let temp = target.with_extension("tmp");
        fs::write(&temp, serde_json::to_vec_pretty(value)?)?;
        fs::rename(temp, target)
    }
}

impl Repository for JsonRepository {
    fn load_settings(&self) -> Settings {
        self.read("settings.json")
    }
    fn save_settings(&self, value: &Settings) -> io::Result<()> {
        self.write("settings.json", value)
    }
    fn load_playlists(&self) -> Vec<Playlist> {
        self.read("playlists.json")
    }
    fn save_playlists(&self, value: &[Playlist]) -> io::Result<()> {
        self.write("playlists.json", value)
    }
    fn load_index(&self) -> Vec<Track> {
        self.read("library.json")
    }
    fn save_index(&self, value: &[&Track]) -> io::Result<()> {
        self.write("library.json", value)
    }
}
