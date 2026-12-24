//! Per-user memory (volume, mute, learned loudness) kept in `%APPDATA%\axion\presets.json`,
//! so a friend who rejoins comes back at the level you set and Auto Mix needn't relearn them.

use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::PathBuf,
    time::{Duration, Instant},
};

const SAVE_EVERY: Duration = Duration::from_secs(10);
const DEFAULT_VOLUME: f64 = 100.0;

fn default_volume() -> f64 {
    DEFAULT_VOLUME
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    #[serde(default = "default_volume")]
    pub volume: f64,
    #[serde(default)]
    pub muted: bool,
    /// (K-weighted rms, peak) dBFS of their voice at 100%, from Auto Mix. Renamed on disk when the
    /// measurement became K-weighted so older, differently-scaled values are dropped.
    #[serde(default, rename = "est_k")]
    pub est: Option<(f32, f32)>,
}

impl Default for Preset {
    fn default() -> Self {
        Self { volume: DEFAULT_VOLUME, muted: false, est: None }
    }
}

pub struct Presets {
    map: HashMap<String, Preset>,
    path: Option<PathBuf>,
    dirty: bool,
    last_save: Instant,
}

fn default_path() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("axion").join("presets.json"))
}

impl Presets {
    pub fn load() -> Self {
        Self::at(default_path())
    }

    fn at(path: Option<PathBuf>) -> Self {
        let map = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Self { map, path, dirty: false, last_save: Instant::now() }
    }

    pub fn get(&self, id: &str) -> Option<&Preset> {
        self.map.get(id)
    }

    fn edit(&mut self, id: &str, f: impl FnOnce(&mut Preset)) {
        let p = self.map.entry(id.to_string()).or_default();
        let before = p.clone();
        f(p);
        let changed = *p != before;
        if *p == Preset::default() {
            self.map.remove(id);
        }
        self.dirty |= changed;
    }

    /// Remember a manual change. Back at 100% and unmuted with nothing learned = forgotten.
    pub fn set_manual(&mut self, id: &str, volume: Option<f64>, muted: Option<bool>) {
        self.edit(id, |p| {
            if let Some(v) = volume {
                p.volume = v.clamp(0.0, 200.0);
            }
            if let Some(m) = muted {
                p.muted = m;
            }
        });
    }

    pub fn set_est(&mut self, id: &str, rms: f32, peak: f32) {
        self.edit(id, |p| p.est = Some((rms, peak)));
    }

    /// Write to disk if something changed and (`force` or the last write is old enough).
    pub fn save(&mut self, force: bool) {
        if !self.dirty || !(force || self.last_save.elapsed() >= SAVE_EVERY) {
            return;
        }
        self.last_save = Instant::now();
        let Some(path) = &self.path else { return };
        let ok = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|_| std::fs::write(path, serde_json::to_vec(&self.map).unwrap_or_default()))
            .is_ok();
        // keep dirty on failure so the next tick retries
        self.dirty = !ok;
    }
}

impl Default for Presets {
    fn default() -> Self {
        Self::load()
    }
}

impl Drop for Presets {
    fn drop(&mut self) {
        self.save(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Presets {
        Presets::at(None)
    }

    #[test]
    fn manual_change_is_remembered() {
        let mut p = mem();
        p.set_manual("1", Some(40.0), None);
        p.set_manual("1", None, Some(true));
        assert_eq!(p.get("1"), Some(&Preset { volume: 40.0, muted: true, est: None }));
    }

    #[test]
    fn volume_is_clamped() {
        let mut p = mem();
        p.set_manual("1", Some(900.0), None);
        assert_eq!(p.get("1").unwrap().volume, 200.0);
    }

    #[test]
    fn back_to_defaults_forgets_the_user() {
        let mut p = mem();
        p.set_manual("1", Some(40.0), None);
        p.set_manual("1", Some(100.0), None);
        assert!(p.get("1").is_none());
    }

    #[test]
    fn learned_loudness_keeps_entry_alive() {
        let mut p = mem();
        p.set_est("1", -30.0, -12.0);
        p.set_manual("1", Some(100.0), Some(false));
        assert_eq!(p.get("1").unwrap().est, Some((-30.0, -12.0)));
    }

    #[test]
    fn untouched_user_stays_absent_and_clean() {
        let mut p = mem();
        p.set_manual("1", Some(100.0), Some(false));
        assert!(p.get("1").is_none());
        assert!(!p.dirty);
    }

    #[test]
    fn saves_and_reloads_from_disk() {
        let path = std::env::temp_dir().join(format!("axion-presets-test-{}.json", std::process::id()));
        let mut p = Presets::at(Some(path.clone()));
        p.set_manual("7", Some(55.0), None);
        p.save(true);
        let q = Presets::at(Some(path.clone()));
        assert_eq!(q.get("7").unwrap().volume, 55.0);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn corrupt_file_loads_empty() {
        let path = std::env::temp_dir().join(format!("axion-presets-bad-{}.json", std::process::id()));
        std::fs::write(&path, "not json").unwrap();
        let p = Presets::at(Some(path.clone()));
        assert!(p.get("1").is_none());
        let _ = std::fs::remove_file(path);
    }
}
