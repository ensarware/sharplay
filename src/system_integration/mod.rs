mod discord;
mod media;
pub mod tray;
pub mod window;

use std::{
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use crate::{audio::Engine, config::Settings};

#[derive(Clone)]
pub struct DiscordConfig {
    pub enabled: bool,
    pub app_id: String,
}

impl DiscordConfig {
    pub fn from_settings(s: &Settings) -> Self {
        Self { enabled: s.discord_enabled, app_id: s.discord_app_id.trim().to_owned() }
    }
}

/// Medya tuşları ve Discord, pencere gizliyken de güncel kalsın diye ayrı iş parçacığında.
pub fn start(engine: Engine, hwnd: Option<isize>, discord: Arc<Mutex<DiscordConfig>>) {
    thread::spawn(move || {
        let mut media = media::Media::new(hwnd, engine.commands.clone());
        let mut presence = discord::Presence::default();
        loop {
            let state = engine.snapshot();
            if let Some(media) = &mut media {
                media.update(&state);
            }
            if let Ok(config) = discord.lock().map(|c| c.clone()) {
                presence.update(&config, &state);
            }
            thread::sleep(Duration::from_millis(250));
        }
    });
}
