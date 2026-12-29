pub mod dsp;
mod loudness;
mod queue;
mod source;

use std::{
    sync::{atomic::Ordering, Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use crossbeam_channel::{unbounded, Receiver, RecvTimeoutError, Sender};
use rodio::{ChannelCount, DeviceSinkBuilder, MixerDeviceSink, Player, SampleRate, Source};

pub use dsp::DspParams;
use dsp::{DspShared, Processed, TrackGain};
use loudness::Loudness;
pub use queue::Repeat;
use queue::Queue;
use source::{Gate, GateHandle};

use crate::{config::Settings, library::Track};

/// Kullanıcı parça değiştirince eklenen kısa "yükleniyor" duraklaması.
const LOAD_GAP: Duration = Duration::from_secs(1);

pub enum Command {
    Load(Vec<Arc<Track>>, usize),
    Toggle,
    Play,
    Pause,
    Stop,
    Next,
    Previous,
    Seek(Duration),
    SeekBy(f64),
    Volume(f32),
    ToggleMute,
    ToggleShuffle,
    CycleRepeat,
    Enqueue(Arc<Track>),
    Dequeue(usize),
    PlayQueued(usize),
    Options(Options),
    Dsp(DspParams),
}

#[derive(Clone, Copy)]
pub struct Options {
    pub gapless: bool,
    pub fade: Duration,
    pub crossfade: Duration,
}

impl Options {
    pub fn from_settings(s: &Settings) -> Self {
        Self {
            gapless: s.gapless,
            fade: transition(s.fade_secs),
            crossfade: transition(s.crossfade_secs),
        }
    }
}

/// 0 kapalı demek; açıksa 1.0-5.0 saniye aralığında.
fn transition(secs: f32) -> Duration {
    if secs > 0.0 {
        Duration::from_secs_f32(secs.clamp(1.0, 5.0))
    } else {
        Duration::ZERO
    }
}

#[derive(Clone, Default)]
pub struct Snapshot {
    pub current: Option<Arc<Track>>,
    pub playing: bool,
    pub loading: bool,
    pub position: Duration,
    pub duration: Duration,
    pub volume: f32,
    pub muted: bool,
    pub shuffle: bool,
    pub repeat: Repeat,
    pub upcoming: Vec<Arc<Track>>,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct Engine {
    pub commands: Sender<Command>,
    state: Arc<Mutex<Snapshot>>,
}

impl Engine {
    pub fn start(options: Options, volume: f32, params: DspParams) -> Self {
        let (commands, rx) = unbounded();
        let state = Arc::new(Mutex::new(Snapshot { volume, ..Default::default() }));
        let shared = state.clone();
        thread::spawn(move || Worker::new(options, volume, DspShared::new(params)).run(rx, shared));
        Self { commands, state }
    }

    pub fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn snapshot(&self) -> Snapshot {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

struct Ramp {
    from: f32,
    to: f32,
    start: Instant,
    length: Duration,
}

struct Deck {
    player: Player,
    gain: f32,
    ramp: Option<Ramp>,
    spec: (ChannelCount, SampleRate),
    duration: Duration,
    gain_slot: TrackGain,
}

impl Deck {
    fn fade(&mut self, to: f32, length: Duration) {
        if length.is_zero() {
            self.gain = to;
            self.ramp = None;
        } else {
            self.ramp = Some(Ramp { from: self.gain, to, start: Instant::now(), length });
        }
    }

    fn update(&mut self, master: f32) {
        if let Some(r) = &self.ramp {
            let t = (r.start.elapsed().as_secs_f32() / r.length.as_secs_f32()).min(1.0);
            self.gain = r.from + (r.to - r.from) * t;
            if t >= 1.0 {
                self.ramp = None;
            }
        }
        self.player.set_volume(master * self.gain);
    }
}

struct Pending {
    gain_slot: TrackGain,
    handle: GateHandle,
    spec: (ChannelCount, SampleRate),
    duration: Duration,
}

struct Worker {
    gap_until: Option<Instant>,
    dsp: Arc<DspShared>,
    loudness: Loudness,
    normalize: bool,
    output: Option<MixerDeviceSink>,
    deck: Option<Deck>,
    outgoing: Vec<Deck>,
    pending: Option<Pending>,
    /// Uyumsuz biçim yüzünden ön yüklenemeyen parça için tekrar tekrar denenmesin.
    preload_blocked: bool,
    queue: Queue,
    options: Options,
    volume: f32,
    muted: bool,
    playing: bool,
    error: Option<String>,
}

impl Worker {
    fn new(options: Options, volume: f32, dsp: Arc<DspShared>) -> Self {
        Self {
            gap_until: None,
            dsp,
            loudness: Loudness::default(),
            normalize: false,
            output: None,
            deck: None,
            outgoing: Vec::new(),
            pending: None,
            preload_blocked: false,
            queue: Queue::default(),
            options,
            volume,
            muted: false,
            playing: false,
            error: None,
        }
    }

    fn run(mut self, rx: Receiver<Command>, shared: Arc<Mutex<Snapshot>>) {
        loop {
            let busy = self.playing || !self.outgoing.is_empty() || self.ramping();
            let wait = Duration::from_millis(if busy { 10 } else { 100 });
            match rx.recv_timeout(wait) {
                Ok(command) => self.handle(command),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.tick();
            if let Ok(mut state) = shared.lock() {
                *state = self.snapshot();
            }
        }
    }

    fn ramping(&self) -> bool {
        self.deck.as_ref().is_some_and(|d| d.ramp.is_some())
    }

    fn master(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            self.volume
        }
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Load(tracks, start) => {
                self.queue.load(tracks, start);
                self.change_track();
            }
            Command::Toggle if self.playing => self.pause(),
            Command::Toggle | Command::Play => self.resume(),
            Command::Pause => self.pause(),
            Command::Stop => {
                self.drop_all();
                self.playing = false;
            }
            Command::Next => {
                if self.queue.advance(false).is_some() {
                    self.change_track();
                }
            }
            Command::Previous => {
                let restart = self.position() > Duration::from_secs(3);
                if restart {
                    self.seek(Duration::ZERO);
                } else if self.queue.previous().is_some() {
                    self.change_track();
                }
            }
            Command::Seek(to) => self.seek(to),
            Command::SeekBy(delta) => {
                let to = (self.position().as_secs_f64() + delta).max(0.0);
                self.seek(Duration::from_secs_f64(to));
            }
            Command::Volume(v) => {
                self.volume = v.clamp(0.0, 1.0);
                self.muted = false;
            }
            Command::ToggleMute => self.muted = !self.muted,
            Command::ToggleShuffle => {
                self.cancel_pending();
                self.queue.set_shuffle(!self.queue.shuffle);
            }
            Command::CycleRepeat => {
                self.cancel_pending();
                self.queue.repeat = match self.queue.repeat {
                    Repeat::Off => Repeat::All,
                    Repeat::All => Repeat::One,
                    Repeat::One => Repeat::Off,
                };
            }
            Command::Enqueue(track) => {
                self.cancel_pending();
                self.queue.upcoming.push_back(track);
            }
            Command::Dequeue(index) => {
                self.cancel_pending();
                self.queue.upcoming.remove(index);
            }
            Command::PlayQueued(index) => {
                self.cancel_pending();
                if self.queue.jump(index) {
                    self.change_track();
                }
            }
            Command::Dsp(params) => {
                // Normalizasyon yeni açıldıysa çalan parçayı da ölç.
                let enabled = params.normalize && !self.normalize;
                self.normalize = params.normalize;
                self.dsp.set(params);
                if let (true, Some(deck), Some(track)) = (enabled, &self.deck, &self.queue.current) {
                    self.loudness.request(&track.path, deck.gain_slot.clone());
                }
            }
            Command::Options(options) => {
                self.cancel_pending();
                self.options = options;
            }
        }
    }

    fn cancel_pending(&mut self) {
        // Ön yükleme çalmaya başladıysa artık geri alınamaz; önce geçişi işle.
        self.promote_pending();
        if let Some(pending) = self.pending.take() {
            pending.handle.cancelled.store(true, Ordering::Release);
        }
        self.preload_blocked = false;
    }

    fn drop_all(&mut self) {
        self.gap_until = None;
        self.pending = None;
        self.preload_blocked = false;
        self.outgoing.clear();
        self.deck = None;
    }

    fn make_deck(&mut self, track: &Track) -> Result<Deck, String> {
        if self.output.is_none() {
            self.output = Some(DeviceSinkBuilder::open_default_sink().map_err(|e| e.to_string())?);
        }
        let Some(output) = &self.output else {
            return Err("audio output".into());
        };
        let decoder = source::open(&track.path, self.options.gapless)?;
        let spec = (decoder.channels(), decoder.sample_rate());
        let duration = decoder
            .total_duration()
            .unwrap_or_else(|| Duration::from_secs_f64(track.duration_secs));
        let player = Player::connect_new(output.mixer());
        player.set_volume(0.0);
        let gain_slot = TrackGain::default();
        if self.normalize {
            self.loudness.request(&track.path, gain_slot.clone());
        }
        player.append(Processed::new(decoder, self.dsp.clone(), gain_slot.clone()));
        Ok(Deck { player, gain: 0.0, ramp: None, spec, duration, gain_slot })
    }

    /// Eski parçayı bırakır; yenisi `LOAD_GAP` sonra `tick` içinde başlar.
    fn change_track(&mut self) {
        self.pending = None;
        self.preload_blocked = false;
        let fade = self.options.fade;
        if let Some(mut old) = self.deck.take() {
            if !fade.is_zero() && self.playing {
                old.fade(0.0, fade);
                self.outgoing.push(old);
            }
        }
        self.error = None;
        self.gap_until = Some(Instant::now() + LOAD_GAP);
        self.playing = true;
    }

    /// Mevcut parçayı başlatır. `fade` sıfır değilse eskisiyle üst üste biner.
    fn start_current(&mut self, fade: Duration) {
        self.gap_until = None;
        self.pending = None;
        self.preload_blocked = false;
        let old = self.deck.take();
        if let Some(mut old) = old {
            if !fade.is_zero() && self.playing {
                old.fade(0.0, fade);
                self.outgoing.push(old);
            }
        }
        // Art arda bozuk dosyalarda sonsuz döngüye girmemek için deneme sayısı sınırlı.
        for _ in 0..20 {
            let Some(track) = self.queue.current.clone() else { break };
            match self.make_deck(&track) {
                Ok(mut deck) => {
                    if fade.is_zero() {
                        deck.gain = 1.0;
                    } else {
                        deck.fade(1.0, fade);
                    }
                    deck.update(self.master());
                    self.deck = Some(deck);
                    self.playing = true;
                    self.error = None;
                    return;
                }
                Err(error) => {
                    self.error = Some(format!("{}: {error}", track.path.display()));
                    if self.queue.advance(false).is_none() {
                        break;
                    }
                }
            }
        }
        self.playing = false;
    }

    fn pause(&mut self) {
        self.playing = false;
        self.outgoing.clear();
        let fade = self.options.fade;
        if let Some(deck) = &mut self.deck {
            deck.fade(0.0, fade);
        }
    }

    fn resume(&mut self) {
        let fade = self.options.fade;
        match &mut self.deck {
            Some(deck) => {
                deck.player.play();
                deck.fade(1.0, fade);
                self.playing = true;
            }
            None => self.start_current(fade),
        }
    }

    fn position(&self) -> Duration {
        self.deck.as_ref().map_or(Duration::ZERO, |d| d.player.get_pos())
    }

    fn seek(&mut self, to: Duration) {
        self.promote_pending();
        self.outgoing.clear();
        if let Some(deck) = &self.deck {
            let end = deck.duration.saturating_sub(Duration::from_millis(200));
            let target = if deck.duration.is_zero() { to } else { to.min(end) };
            if let Err(error) = deck.player.try_seek(target) {
                self.error = Some(error.to_string());
            }
        }
    }

    fn promote_pending(&mut self) {
        let started = self
            .pending
            .as_ref()
            .is_some_and(|p| p.handle.started.load(Ordering::Acquire));
        if !started {
            return;
        }
        if let (Some(pending), Some(deck)) = (self.pending.take(), self.deck.as_mut()) {
            self.queue.advance(true);
            deck.spec = pending.spec;
            deck.duration = pending.duration;
            deck.gain_slot = pending.gain_slot;
        }
    }

    fn preload(&mut self) {
        let Some(track) = self.queue.peek_next(true) else { return };
        let Some(deck) = &self.deck else { return };
        let Ok(decoder) = source::open(&track.path, true) else {
            self.preload_blocked = true;
            return;
        };
        let spec = (decoder.channels(), decoder.sample_rate());
        // Farklı örnekleme hızı/kanal sayısı aynı kuyrukta bozulabiliyor; normal geçişe bırak.
        if spec != deck.spec {
            self.preload_blocked = true;
            return;
        }
        let duration = decoder
            .total_duration()
            .unwrap_or_else(|| Duration::from_secs_f64(track.duration_secs));
        let handle = GateHandle::default();
        let gain_slot = TrackGain::default();
        if self.normalize {
            self.loudness.request(&track.path, gain_slot.clone());
        }
        let processed = Processed::new(decoder, self.dsp.clone(), gain_slot.clone());
        deck.player.append(Gate::new(processed, handle.clone()));
        self.pending = Some(Pending { handle, spec, duration, gain_slot });
    }

    fn tick(&mut self) {
        let master = self.master();
        self.outgoing.retain_mut(|d| {
            d.update(master);
            d.ramp.is_some() && !d.player.empty()
        });
        self.promote_pending();

        // Bekleme sırasında duraklatıldıysa parça, "çal" denince hemen başlar.
        if self.playing && self.gap_until.is_some_and(|t| Instant::now() >= t) {
            self.start_current(self.options.fade);
        }

        let playing = self.playing;
        let Some(deck) = &mut self.deck else { return };
        deck.update(master);
        if !playing {
            if deck.ramp.is_none() {
                deck.player.pause();
            }
            return;
        }

        let remaining = deck.duration.saturating_sub(deck.player.get_pos());
        let known = !deck.duration.is_zero();
        let crossfade = self.options.crossfade;
        let long_enough = deck.duration > crossfade * 2;
        let finished = deck.player.empty();

        if finished {
            if self.queue.advance(true).is_some() {
                // Gapless ve çapraz geçiş kapalıysa otomatik geçişte de duraklanır.
                if !self.options.gapless && crossfade.is_zero() {
                    self.change_track();
                } else {
                    self.start_current(Duration::ZERO);
                }
            } else {
                self.drop_all();
                self.playing = false;
            }
        } else if known && !crossfade.is_zero() {
            if long_enough && remaining <= crossfade && self.queue.advance(true).is_some() {
                self.start_current(crossfade);
            }
        } else if known
            && self.options.gapless
            && self.pending.is_none()
            && !self.preload_blocked
            && remaining < Duration::from_secs(4)
        {
            self.preload();
        }
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            current: self.queue.current.clone(),
            playing: self.playing,
            loading: self.playing && self.gap_until.is_some(),
            position: self.position(),
            duration: self.deck.as_ref().map_or(Duration::ZERO, |d| d.duration),
            volume: self.volume,
            muted: self.muted,
            shuffle: self.queue.shuffle,
            repeat: self.queue.repeat,
            upcoming: self.queue.upcoming.iter().cloned().collect(),
            error: self.error.clone(),
        }
    }
}
