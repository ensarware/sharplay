use std::{path::Path, time::UNIX_EPOCH};

use lofty::{
    file::{AudioFile, TaggedFileExt},
    tag::Accessor,
};

use crate::library::Track;

pub const EXTENSIONS: &[&str] = &["mp3", "flac", "wav", "ogg", "oga", "m4a", "m4b", "mp4", "aac", "aif", "aiff"];

pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

pub fn stamp(path: &Path) -> (u64, u64) {
    std::fs::metadata(path)
        .map(|m| {
            let modified = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            (modified, m.len())
        })
        .unwrap_or_default()
}

pub fn read(path: &Path) -> Track {
    let (modified, size) = stamp(path);
    let mut track = Track {
        path: path.to_path_buf(),
        title: path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        artist: String::new(),
        album: String::new(),
        year: None,
        duration_secs: 0.0,
        modified,
        size,
    };
    let Ok(file) = lofty::read_from_path(path) else {
        return track;
    };
    track.duration_secs = file.properties().duration().as_secs_f64();
    if let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) {
        if let Some(title) = tag.title().filter(|t| !t.trim().is_empty()) {
            track.title = title.into_owned();
        }
        track.artist = tag.artist().map(|a| a.into_owned()).unwrap_or_default();
        track.album = tag.album().map(|a| a.into_owned()).unwrap_or_default();
        track.year = tag.year();
    }
    track
}

/// Gömülü kapak yoksa klasördeki cover/folder görseline bakılır.
pub fn cover_bytes(path: &Path) -> Option<Vec<u8>> {
    if let Ok(file) = lofty::read_from_path(path) {
        if let Some(picture) = file.tags().iter().flat_map(|t| t.pictures()).next() {
            return Some(picture.data().to_vec());
        };
    }
    let dir = path.parent()?;
    ["cover.jpg", "folder.jpg", "cover.png", "folder.png"]
        .iter()
        .find_map(|name| std::fs::read(dir.join(name)).ok())
}
