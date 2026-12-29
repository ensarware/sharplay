use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread::{self, JoinHandle},
};

use lofty::{file::TaggedFileExt, tag::ItemKey};
use rodio::Source;

use super::{
    dsp::{TrackGain, REFERENCE_DB},
    source,
};

#[derive(Default)]
struct State {
    cache: HashMap<PathBuf, f32>,
    /// Ölçümü süren yollar ve sonucu bekleyen hedefler.
    pending: HashMap<PathBuf, Vec<TrackGain>>,
}

#[derive(Clone, Default)]
pub struct Loudness {
    state: Arc<Mutex<State>>,
}

/// Zehirlenen kilit kurtarılır: içerik yalnızca tekil ekleme/silme ile değiştiği için tutarlıdır.
fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(|poisoned: PoisonError<_>| {
        eprintln!("loudness: cache lock was poisoned, recovering");
        state.clear_poison();
        poisoned.into_inner()
    })
}

/// İşçi nasıl biterse bitsin (sonuç, hata, panik, başlatılamama) kaydı temizler.
struct InFlight {
    state: Arc<Mutex<State>>,
    path: PathBuf,
    result: Option<f32>,
}

impl Drop for InFlight {
    fn drop(&mut self) {
        let waiters = {
            let mut state = lock(&self.state);
            if let Some(db) = self.result {
                state.cache.insert(self.path.clone(), db);
            }
            state.pending.remove(&self.path).unwrap_or_default()
        };
        if let Some(db) = self.result {
            for target in waiters {
                target.set(db);
            }
        }
    }
}

impl Loudness {
    /// Etiket ya da ölçüm sonucu hazır olduğunda `target` içine yazılır.
    pub fn request(&self, path: &Path, target: TrackGain) {
        self.request_with(path, target, |p| from_tags(p).or_else(|| measure(p)));
    }

    fn request_with(
        &self,
        path: &Path,
        target: TrackGain,
        compute: impl FnOnce(&Path) -> Option<f32> + Send + 'static,
    ) -> Option<JoinHandle<()>> {
        {
            let mut state = lock(&self.state);
            if let Some(db) = state.cache.get(path).copied() {
                target.set(db);
                return None;
            }
            if let Some(waiters) = state.pending.get_mut(path) {
                waiters.push(target);
                return None;
            }
            state.pending.insert(path.to_path_buf(), vec![target]);
        }
        let job = InFlight { state: self.state.clone(), path: path.to_path_buf(), result: None };
        let spawned = thread::Builder::new().name("loudness".into()).spawn(move || {
            // Alan bazlı yakalamayı önlemek için kaydın tamamı taşınır.
            let mut job = job;
            job.result = compute(&job.path).filter(|db| db.is_finite());
            if job.result.is_none() {
                eprintln!("loudness: no usable gain path={:?}", job.path);
            }
        });
        spawned
            .map_err(|error| eprintln!("loudness: worker spawn failed path={path:?} error={error}"))
            .ok()
    }
}

/// Etiketin hiç olmaması olağandır; okunamayan dosya ve bozuk değer kaydedilir.
fn from_tags(path: &Path) -> Option<f32> {
    let file = match lofty::read_from_path(path) {
        Ok(file) => file,
        Err(error) => {
            eprintln!("loudness: tag read failed path={path:?} error={error}");
            return None;
        }
    };
    file.tags().iter().find_map(|tag| {
        let text = tag.get_string(&ItemKey::ReplayGainTrackGain)?;
        let gain = parse_gain(text);
        if gain.is_none() {
            eprintln!("loudness: invalid ReplayGain path={path:?} value={text:?}");
        }
        gain
    })
}

/// "NaN" ve "inf" de f32 olarak okunur; elenmezse ölçüm sessizce atlanır.
fn parse_gain(text: &str) -> Option<f32> {
    let value: f32 = text.split_whitespace().next()?.parse().ok()?;
    value.is_finite().then_some(value)
}

/// 400 ms bloklar üzerinden kapılı RMS. K ağırlıklı LUFS değil, ona yakın bir tahmin.
fn measure(path: &Path) -> Option<f32> {
    let decoder = match source::open(path, false) {
        Ok(decoder) => decoder,
        Err(error) => {
            eprintln!("loudness: decoder open failed path={path:?} error={error}");
            return None;
        }
    };
    let per_second = decoder.sample_rate().get() as usize * usize::from(decoder.channels().get());
    let block = (per_second * 2 / 5).max(1);
    let expected = decoder.total_duration();
    let mut powers = Vec::new();
    let (mut sum, mut count, mut decoded) = (0.0f64, 0usize, 0usize);
    for sample in decoder {
        sum += f64::from(sample) * f64::from(sample);
        count += 1;
        decoded += 1;
        if count == block {
            powers.push(sum / count as f64);
            (sum, count) = (0.0, 0);
        }
    }
    // rodio akış ortasındaki çözme hatasını bildirmez, akış yalnızca erken biter.
    if let Some(expected) = expected {
        let seconds = decoded as f64 / per_second as f64;
        if seconds < expected.as_secs_f64() * 0.9 {
            eprintln!(
                "loudness: partial decode path={path:?} decoded_s={seconds:.1} expected_s={:.1}",
                expected.as_secs_f64()
            );
        }
    }
    let gain = gain_from_powers(powers);
    if gain.is_none() {
        eprintln!("loudness: nothing measurable (silent, too short or corrupt) path={path:?}");
    }
    gain
}

fn gain_from_powers(mut powers: Vec<f64>) -> Option<f32> {
    let mean = |v: &[f64]| (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64);
    powers.retain(|p| p.is_finite() && *p > 1e-6);
    let gate = mean(&powers)? * 0.1;
    powers.retain(|p| *p > gate);
    let gain = REFERENCE_DB - (10.0 * mean(&powers)?.log10()) as f32;
    gain.is_finite().then_some(gain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn rejects_non_finite_replay_gain() {
        assert_eq!(parse_gain("-7.5 dB"), Some(-7.5));
        for bad in ["NaN dB", "inf", "-inf dB", "", "loud"] {
            assert_eq!(parse_gain(bad), None, "{bad}");
        }
    }

    #[test]
    fn rejects_empty_or_non_finite_measurement() {
        assert_eq!(gain_from_powers(Vec::new()), None);
        assert_eq!(gain_from_powers(vec![0.0, f64::NAN, f64::INFINITY]), None);
        assert_eq!(gain_from_powers(vec![f64::MAX, f64::MAX]), None);
        assert!(gain_from_powers(vec![0.01, f64::INFINITY]).is_some_and(f32::is_finite));
    }

    #[test]
    fn one_worker_serves_every_waiter() {
        let loudness = Loudness::default();
        let path = Path::new("same.mp3");
        let (release, blocked) = mpsc::channel::<()>();
        let (first, second) = (TrackGain::default(), TrackGain::default());

        let worker = loudness.request_with(path, first.clone(), move |_| {
            blocked.recv().ok().map(|_| -3.0)
        });
        let duplicate = loudness.request_with(path, second.clone(), |_| Some(9.0));
        assert!(worker.is_some() && duplicate.is_none());

        assert!(release.send(()).is_ok());
        assert!(worker.is_some_and(|w| w.join().is_ok()));
        assert_eq!((first.get(), second.get()), (Some(-3.0), Some(-3.0)));
        assert!(lock(&loudness.state).pending.is_empty());
    }

    #[test]
    fn failed_worker_can_be_retried() {
        let loudness = Loudness::default();
        let path = Path::new("broken.mp3");
        let failed = loudness.request_with(path, TrackGain::default(), |_| None);
        assert!(failed.is_some_and(|w| w.join().is_ok()));
        let retry = loudness.request_with(path, TrackGain::default(), |_| Some(1.0));
        assert!(retry.is_some_and(|w| w.join().is_ok()));
    }

    #[test]
    fn recovers_poisoned_cache() {
        let loudness = Loudness::default();
        lock(&loudness.state).cache.insert("a.mp3".into(), -2.0);
        let state = loudness.state.clone();
        let poisoner = thread::spawn(move || {
            let _guard = lock(&state);
            std::panic::resume_unwind(Box::new("poison"));
        });
        assert!(poisoner.join().is_err());
        assert!(loudness.state.is_poisoned());

        let target = TrackGain::default();
        loudness.request(Path::new("a.mp3"), target.clone());
        assert_eq!(target.get(), Some(-2.0));
        assert!(!loudness.state.is_poisoned());
    }
}
