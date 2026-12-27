use std::{
    fs::File,
    io::BufReader,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::Duration,
};

use rodio::{source::SeekError, ChannelCount, Decoder, Sample, SampleRate, Source};

pub type FileDecoder = Decoder<BufReader<File>>;

pub fn open(path: &Path, gapless: bool) -> Result<FileDecoder, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let length = file.metadata().map_err(|e| e.to_string())?.len();
    let mut builder = Decoder::builder()
        .with_data(BufReader::new(file))
        .with_byte_len(length)
        .with_seekable(true)
        .with_gapless(gapless);
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        builder = builder.with_hint(&ext.to_ascii_lowercase());
    }
    builder.build().map_err(|e| e.to_string())
}

#[derive(Clone, Default)]
pub struct GateHandle {
    pub cancelled: Arc<AtomicBool>,
    pub started: Arc<AtomicBool>,
}

/// rodio kuyruğa eklenen kaynağı geri almaya izin vermiyor. Bu sarmalayıcı,
/// iptal edilen ön yüklemenin hiç ses vermeden atlanmasını sağlar.
pub struct Gate<S> {
    inner: S,
    handle: GateHandle,
    open: Option<bool>,
}

impl<S> Gate<S> {
    pub fn new(inner: S, handle: GateHandle) -> Self {
        Self { inner, handle, open: None }
    }
}

impl<S: Source> Iterator for Gate<S> {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        let handle = &self.handle;
        let open = *self.open.get_or_insert_with(|| {
            let allowed = !handle.cancelled.load(Ordering::Acquire);
            if allowed {
                handle.started.store(true, Ordering::Release);
            }
            allowed
        });
        if open {
            self.inner.next()
        } else {
            None
        }
    }
}

impl<S: Source> Source for Gate<S> {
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
        self.inner.try_seek(position)
    }
}
