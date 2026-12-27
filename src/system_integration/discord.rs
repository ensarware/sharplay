use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};

use super::DiscordConfig;
use crate::audio::Snapshot;

#[derive(Default)]
pub struct Presence {
    client: Option<DiscordIpcClient>,
    app_id: String,
    shown: Option<(String, i64)>,
    retry_after: Option<Instant>,
}

impl Presence {
    pub fn update(&mut self, config: &DiscordConfig, state: &Snapshot) {
        if !config.enabled || config.app_id.is_empty() || config.app_id != self.app_id {
            self.disconnect();
            self.app_id = config.app_id.clone();
            if !config.enabled || config.app_id.is_empty() {
                return;
            }
        }
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        let track = state.current.as_ref().filter(|_| state.playing);
        let wanted = track.map(|t| {
            (t.path.to_string_lossy().into_owned(), now - state.position.as_secs() as i64)
        });
        let same = match (&wanted, &self.shown) {
            (Some(a), Some(b)) => a.0 == b.0 && (a.1 - b.1).abs() <= 2,
            (None, None) => true,
            _ => false,
        };
        if same || self.retry_after.is_some_and(|t| Instant::now() < t) {
            return;
        }
        if self.client.is_none() {
            let mut client = DiscordIpcClient::new(&self.app_id);
            if client.connect().is_err() {
                self.retry_after = Some(Instant::now() + Duration::from_secs(15));
                return;
            }
            self.client = Some(client);
        }
        let Some(client) = &mut self.client else { return };
        let ok = match (track, &wanted) {
            (Some(t), Some((_, start))) => {
                let mut times = activity::Timestamps::new().start(*start * 1000);
                if !state.duration.is_zero() {
                    times = times.end((*start + state.duration.as_secs() as i64) * 1000);
                }
                // Discord iki karakterden kısa alanları reddediyor.
                let details = format!("{:<2}", t.title.chars().take(120).collect::<String>());
                let artist = if t.artist.is_empty() { crate::brand::NAME } else { &t.artist };
                let by = format!("{:<2}", artist.chars().take(120).collect::<String>());
                client
                    .set_activity(
                        activity::Activity::new()
                            .activity_type(activity::ActivityType::Listening)
                            .details(details.as_str())
                            .state(by.as_str())
                            .timestamps(times),
                    )
                    .is_ok()
            }
            _ => client.clear_activity().is_ok(),
        };
        if ok {
            self.shown = wanted;
        } else {
            self.disconnect();
            self.retry_after = Some(Instant::now() + Duration::from_secs(15));
        }
    }

    fn disconnect(&mut self) {
        if let Some(mut client) = self.client.take() {
            let _ = client.clear_activity();
            let _ = client.close();
        }
        self.shown = None;
    }
}
