use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
};

use lofty::{file::TaggedFileExt, tag::ItemKey};
use rodio::Source;

use super::{
    dsp::{TrackGain, REFERENCE_DB},
    source,
};

#[derive(Clone, Default)]
pub struct Loudness {
    cache: Arc<Mutex<HashMap<PathBuf, f32>>>,
}

impl Loudness {
    /// Etiket ya da ölçüm sonucu hazır olduğunda `target` içine yazılır.
    pub fn request(&self, path: &Path, target: TrackGain) {
        if let Some(db) = self.cache.lock().ok().and_then(|c| c.get(path).copied()) {
            target.set(db);
            return;
        }
        let cache = self.cache.clone();
        let path = path.to_path_buf();
        thread::spawn(move || {
            let Some(db) = from_tags(&path).or_else(|| measure(&path)) else { return };
            target.set(db);
            if let Ok(mut c) = cache.lock() {
                c.insert(path, db);
            }
        });
    }
}

fn from_tags(path: &Path) -> Option<f32> {
    let file = lofty::read_from_path(path).ok()?;
    file.tags().iter().find_map(|tag| {
        let text = tag.get_string(&ItemKey::ReplayGainTrackGain)?;
        text.split_whitespace().next()?.parse().ok()
    })
}

/// 400 ms bloklar üzerinden kapılı RMS. K ağırlıklı LUFS değil, ona yakın bir tahmin.
fn measure(path: &Path) -> Option<f32> {
    let decoder = source::open(path, false).ok()?;
    let block = (decoder.sample_rate().get() as usize * usize::from(decoder.channels().get()) * 2) / 5;
    let mut powers = Vec::new();
    let (mut sum, mut count) = (0.0f64, 0usize);
    for sample in decoder {
        sum += f64::from(sample) * f64::from(sample);
        count += 1;
        if count == block {
            powers.push(sum / count as f64);
            (sum, count) = (0.0, 0);
        }
    }
    let mean = |v: &[f64]| (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64);
    powers.retain(|p| *p > 1e-6);
    let gate = mean(&powers)? * 0.1;
    powers.retain(|p| *p > gate);
    let db = 10.0 * mean(&powers)?.log10();
    Some(REFERENCE_DB - db as f32)
}
