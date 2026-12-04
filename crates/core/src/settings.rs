use serde::{Deserialize, Serialize};
use std::time::Duration;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum WindowMode {
    Windowed,
    Borderless,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Volumes {
    pub master: f32,
    pub footsteps: f32,
    pub objects: f32,
    pub music: f32,
    pub interface: f32,
}
impl Volumes {
    pub fn gain(&self, bus: crate::audio::AudioBus, source_volume: f32) -> f32 {
        use crate::audio::AudioBus;
        let bus_volume = match bus {
            AudioBus::Footsteps => self.footsteps,
            AudioBus::Objects => self.objects,
            AudioBus::Music => self.music,
            AudioBus::Interface => self.interface,
        };
        (source_volume * self.master * bus_volume).clamp(0., 1.)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GameSettings {
    pub width: u32,
    pub height: u32,
    pub window: WindowMode,
    pub vsync: bool,
    pub shadows: bool,
    #[serde(default)]
    pub graphics: crate::graphics::GraphicsSettings,
    pub volumes: Volumes,
}
impl Default for GameSettings {
    fn default() -> Self {
        Self {
            width: 1440,
            height: 900,
            window: WindowMode::Windowed,
            vsync: true,
            shadows: true,
            graphics: Default::default(),
            volumes: Volumes {
                master: 1.,
                footsteps: 0.7,
                objects: 1.,
                music: 0.6,
                interface: 0.8,
            },
        }
    }
}
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("Resolução ou volume fora do intervalo")]
    Invalid,
    #[error("Não há prévia pendente")]
    NoPreview,
}
pub struct Settings {
    pub current: GameSettings,
    previous: Option<GameSettings>,
    pub remaining: Duration,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            current: GameSettings::default(),
            previous: None,
            remaining: Duration::ZERO,
        }
    }
}
impl Settings {
    pub fn apply_with_timeout(
        &mut self,
        draft: GameSettings,
        timeout: Duration,
    ) -> Result<(), SettingsError> {
        let v = &draft.volumes;
        if draft.width < 640
            || draft.height < 360
            || !draft.graphics.validate()
            || [v.master, v.footsteps, v.objects, v.music, v.interface]
                .iter()
                .any(|x| !x.is_finite() || !(0. ..=1.).contains(x))
        {
            return Err(SettingsError::Invalid);
        }
        if self.previous.is_none() {
            self.previous = Some(self.current.clone());
        }
        self.current = draft;
        self.remaining = timeout.min(Duration::from_secs(15));
        Ok(())
    }
    pub fn pending(&self) -> bool {
        self.previous.is_some()
    }
    pub fn confirm(&mut self) -> Result<(), SettingsError> {
        self.previous.take().ok_or(SettingsError::NoPreview)?;
        self.remaining = Duration::ZERO;
        Ok(())
    }
    pub fn rollback(&mut self) {
        if let Some(old) = self.previous.take() {
            self.current = old;
        }
        self.remaining = Duration::ZERO;
    }
    pub fn tick(&mut self, dt: Duration) {
        if self.pending() {
            self.remaining = self.remaining.saturating_sub(dt);
            if self.remaining.is_zero() {
                self.rollback();
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_expiry_confirm_and_invalid() {
        let mut s = Settings::default();
        let original = s.current.clone();
        let mut d = original.clone();
        d.width = 1920;
        s.apply_with_timeout(d.clone(), Duration::from_secs(15))
            .unwrap();
        s.tick(Duration::from_secs(16));
        assert_eq!(s.current, original);
        s.apply_with_timeout(d.clone(), Duration::from_secs(15))
            .unwrap();
        s.confirm().unwrap();
        s.tick(Duration::from_secs(20));
        assert_eq!(s.current, d);
        d.width = 0;
        assert!(s.apply_with_timeout(d, Duration::from_secs(15)).is_err());
    }
}
