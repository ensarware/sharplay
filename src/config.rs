use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub folders: Vec<PathBuf>,
    pub language: Lang,
    pub volume: f32,
    pub gapless: bool,
    pub fade_secs: f32,
    pub crossfade_secs: f32,
    pub close_to_tray: bool,
    pub minimize_to_tray: bool,
    pub discord_enabled: bool,
    pub discord_app_id: String,
    pub onboarded: bool,
    pub eq_enabled: bool,
    pub eq_gains: [f32; 10],
    pub preamp_db: f32,
    pub normalize: bool,
    pub target_db: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            folders: Vec::new(),
            language: Lang::Tr,
            volume: 0.7,
            gapless: true,
            fade_secs: 0.0,
            crossfade_secs: 0.0,
            close_to_tray: false,
            minimize_to_tray: false,
            discord_enabled: false,
            discord_app_id: String::new(),
            onboarded: false,
            eq_enabled: false,
            eq_gains: [0.0; 10],
            preamp_db: 0.0,
            normalize: false,
            target_db: -18.0,
        }
    }
}

/// Önce exe'nin yanındaki `data` klasörü; orası yazılamıyorsa (ör. Program Files) AppData.
pub fn data_dir() -> PathBuf {
    let portable = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("data")));
    if let Some(dir) = portable {
        let probe = dir.join(".write-test");
        if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&probe, b"").is_ok() {
            let _ = std::fs::remove_file(probe);
            return dir;
        }
    }
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let dir = base.join(crate::brand::NAME);
    let _ = std::fs::create_dir_all(&dir);
    dir
}

impl Settings {
    pub fn dsp(&self) -> crate::audio::DspParams {
        crate::audio::DspParams {
            eq_on: self.eq_enabled,
            gains: self.eq_gains,
            preamp_db: self.preamp_db,
            normalize: self.normalize,
            target_db: self.target_db,
        }
    }
}
