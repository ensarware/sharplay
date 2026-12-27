#![allow(dead_code)]

use std::{path::Path, time::Duration};

pub struct LyricLine {
    pub at: Duration,
    pub text: String,
}

/// İleride `.lrc` okuyucu bu arayüzü uygulayacak.
pub trait LyricsProvider {
    fn lyrics_for(&self, track: &Path) -> Option<Vec<LyricLine>>;
}
