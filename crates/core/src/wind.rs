//! Deterministic wind shared by simulation, raster and ray renderers.
use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindSettings {
    pub enabled: bool,
    pub velocity: Vec3,
    pub gust_strength: f32,
    pub gust_frequency: f32,
    pub turbulence: f32,
    pub seed: u32,
}
impl Default for WindSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            velocity: Vec3::new(2., 0., 0.5),
            gust_strength: 1.,
            gust_frequency: 0.125,
            turbulence: 0.2,
            seed: 17,
        }
    }
}
impl WindSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !self.velocity.is_finite()
            || self.velocity.length() > 100.
            || ![self.gust_strength, self.gust_frequency, self.turbulence]
                .iter()
                .all(|v| v.is_finite() && *v >= 0. && *v <= 100.)
        {
            return Err("Vento inválido: valores finitos, positivos e até 100".into());
        }
        Ok(())
    }
    pub fn displacement(&self, position: Vec3, weight: f32, seconds: f32) -> Vec3 {
        if !self.enabled {
            return Vec3::ZERO;
        }
        let phase = position.x * 0.61 + position.z * 0.43 + self.seed as f32 * 0.013;
        let gust = (seconds * self.gust_frequency * std::f32::consts::TAU + phase * 0.1).sin();
        let wave = (seconds * 1.7 + phase).sin();
        let direction = self.velocity.normalize_or_zero();
        let sway = self.velocity * wave + direction * gust * self.gust_strength;
        let cross = Vec3::new(-direction.z, 0., direction.x)
            * (seconds * 2.3 + phase * 1.9).sin()
            * self.turbulence;
        (sway + cross) * weight.clamp(0., 1.).powi(2) * 0.035
    }
    pub fn interpolate(&self, target: &Self, fraction: f32) -> Self {
        let t = fraction.clamp(0., 1.);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            enabled: self.enabled || target.enabled,
            velocity: self.velocity.lerp(target.velocity, t),
            gust_strength: mix(self.gust_strength, target.gust_strength),
            gust_frequency: mix(self.gust_frequency, target.gust_frequency),
            turbulence: mix(self.turbulence, target.turbulence),
            seed: target.seed,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindTransition {
    pub from: WindSettings,
    pub target: WindSettings,
    pub duration: f32,
    pub elapsed: f32,
}
