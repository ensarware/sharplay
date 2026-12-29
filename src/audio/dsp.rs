use std::{
    f32::consts::PI,
    sync::{
        atomic::{AtomicU32, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};

use rodio::{source::SeekError, ChannelCount, Sample, SampleRate, Source};

pub const BANDS: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
/// ReplayGain etiketlerinin yaklaşık referans seviyesi.
pub const REFERENCE_DB: f32 = -18.0;
const CEILING: f32 = 0.98;
const REFRESH: usize = 1024;

#[derive(Clone, Copy)]
pub struct DspParams {
    pub eq_on: bool,
    pub gains: [f32; 10],
    pub preamp_db: f32,
    pub normalize: bool,
    pub target_db: f32,
}

pub struct DspShared {
    version: AtomicU64,
    params: Mutex<DspParams>,
}

impl DspShared {
    pub fn new(params: DspParams) -> Arc<Self> {
        Arc::new(Self { version: AtomicU64::new(1), params: Mutex::new(params) })
    }

    pub fn set(&self, params: DspParams) {
        if let Ok(mut slot) = self.params.lock() {
            *slot = params;
        }
        self.version.fetch_add(1, Ordering::Release);
    }
}

/// Parçanın ölçülen ya da etiketten okunan düzeltmesi. Ölçüm sonradan gelebilir.
#[derive(Clone)]
pub struct TrackGain(Arc<AtomicU32>);

impl Default for TrackGain {
    fn default() -> Self {
        Self(Arc::new(AtomicU32::new(f32::NAN.to_bits())))
    }
}

impl TrackGain {
    /// Referans seviyeye göre gereken kazanç, dB.
    pub fn set(&self, db: f32) {
        self.0.store(db.to_bits(), Ordering::Release);
    }
    pub(super) fn get(&self) -> Option<f32> {
        let value = f32::from_bits(self.0.load(Ordering::Acquire));
        value.is_finite().then_some(value)
    }
}

#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl Biquad {
    fn peaking(frequency: f32, rate: f32, gain_db: f32) -> Self {
        let a = 10f32.powf(gain_db / 40.0);
        let w = 2.0 * PI * frequency / rate;
        let alpha = w.sin() / (2.0 * 1.41);
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: -2.0 * w.cos() / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: -2.0 * w.cos() / a0,
            a2: (1.0 - alpha / a) / a0,
        }
    }

    fn run(&self, x: f32, state: &mut [f32; 2]) -> f32 {
        let y = self.b0 * x + state[0];
        state[0] = self.b1 * x - self.a1 * y + state[1];
        state[1] = self.b2 * x - self.a2 * y;
        y
    }
}

fn amplitude(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

pub struct Processed<S> {
    inner: S,
    shared: Arc<DspShared>,
    track: TrackGain,
    seen: u64,
    countdown: usize,
    filters: Vec<Biquad>,
    state: Vec<[[f32; 2]; 10]>,
    channel: usize,
    gain: f32,
    target_gain: f32,
    limit: f32,
    active: bool,
    params: Option<DspParams>,
}

impl<S: Source> Processed<S> {
    pub fn new(inner: S, shared: Arc<DspShared>, track: TrackGain) -> Self {
        let channels = usize::from(inner.channels().get());
        let mut source = Self {
            inner,
            shared,
            track,
            seen: 0,
            countdown: 0,
            filters: Vec::new(),
            state: vec![[[0.0; 2]; 10]; channels],
            channel: 0,
            gain: 1.0,
            target_gain: 1.0,
            limit: 1.0,
            active: false,
            params: None,
        };
        source.refresh();
        source.gain = source.target_gain;
        source
    }

    fn refresh(&mut self) {
        let version = self.shared.version.load(Ordering::Acquire);
        if version != self.seen {
            // Ses iş parçacığı kilit beklemez; meşgulse bir sonraki turda alır.
            if let Ok(params) = self.shared.params.try_lock() {
                let params = *params;
                self.seen = version;
                self.params = Some(params);
                let rate = self.inner.sample_rate().get() as f32;
                self.filters = BANDS
                    .iter()
                    .zip(params.gains)
                    .filter(|(f, g)| params.eq_on && **f < rate * 0.45 && g.abs() > 0.05)
                    .map(|(f, g)| Biquad::peaking(*f, rate, g))
                    .collect();
            }
        }
        let Some(params) = self.params else { return };
        let mut db = if params.eq_on { params.preamp_db } else { 0.0 };
        if params.normalize {
            if let Some(correction) = self.track.get() {
                db += (correction + params.target_db - REFERENCE_DB).clamp(-18.0, 12.0);
            }
        }
        self.target_gain = amplitude(db);
        self.active = params.normalize || params.eq_on;
    }
}

impl<S: Source> Iterator for Processed<S> {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        let input = self.inner.next()?;
        if self.countdown == 0 {
            self.refresh();
            self.countdown = REFRESH;
        }
        self.countdown -= 1;
        let channel = self.channel;
        self.channel = (self.channel + 1) % self.state.len();
        if !self.active {
            return Some(input);
        }
        // Kazanç değişimi tık sesi çıkarmasın diye yumuşatılır.
        self.gain += (self.target_gain - self.gain) * 0.0005;
        let mut x = input * self.gain;
        for (filter, state) in self.filters.iter().zip(self.state[channel].iter_mut()) {
            x = filter.run(x, state);
        }
        // Anında devreye giren, yavaş bırakan sınırlayıcı: tavan hiç aşılmaz.
        self.limit += (1.0 - self.limit) * 0.00005;
        if x.abs() * self.limit > CEILING {
            self.limit = CEILING / x.abs();
        }
        Some(x * self.limit)
    }
}

impl<S: Source> Source for Processed<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }
    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
    fn try_seek(&mut self, position: Duration) -> Result<(), SeekError> {
        self.inner.try_seek(position)?;
        self.state.iter_mut().for_each(|s| *s = [[0.0; 2]; 10]);
        self.channel = 0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::buffer::SamplesBuffer;
    use std::num::NonZero;

    #[test]
    fn never_clips() {
        let params = DspParams { eq_on: true, gains: [12.0; 10], preamp_db: 12.0, normalize: false, target_db: -18.0 };
        let samples: Vec<f32> = (0..48_000).map(|i| (i as f32 * 0.13).sin()).collect();
        let input = SamplesBuffer::new(NonZero::new(2).unwrap(), NonZero::new(48_000).unwrap(), samples);
        let output = Processed::new(input, DspShared::new(params), TrackGain::default());
        assert!(output.into_iter().all(|s| s.abs() <= CEILING + 1e-4));
    }
}
