//! Audio events use simulation time and survive coalesced IPC snapshots.
use crate::scene::{Animator, EntityId};
use glam::Vec3;
use serde::{Deserialize, Serialize};

pub const MAX_PENDING_FOOTSTEPS: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioBus {
    #[default]
    Objects,
    Footsteps,
    Music,
    Interface,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FootstepMode {
    /// Animation markers when an Animator exists; otherwise grounded distance.
    #[default]
    Auto,
    Distance,
    AnimationMarkers,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FootstepEvent {
    pub sequence: u64,
    pub tick: u64,
    pub entity: EntityId,
    pub position: Vec3,
    pub surface: String,
    pub sample: String,
    pub volume: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AnimationPlayback {
    pub asset: String,
    pub clip: usize,
    pub duration_seconds: f32,
    pub elapsed_seconds: f64,
    #[serde(default)]
    pub once: bool,
    #[serde(default)]
    pub restart: u64,
}
impl AnimationPlayback {
    pub fn new(animator: &Animator) -> Self {
        Self {
            asset: animator.asset.clone(),
            clip: animator.clip,
            duration_seconds: animator.duration_seconds,
            elapsed_seconds: 0.,
            once: animator.once,
            restart: animator.restart,
        }
    }
    pub fn phase(&self, offset_seconds: f64) -> f32 {
        let time = self.elapsed_seconds + offset_seconds;
        if self.once {
            time.clamp(0., f64::from(self.duration_seconds)) as f32
        } else {
            time.rem_euclid(self.duration_seconds as f64) as f32
        }
    }
    /// Markers are clip-local seconds. Count every crossing, including loop wraps
    /// and reverse playback; the starting endpoint is excluded.
    pub fn advance(&mut self, animator: &Animator, dt: f32) -> usize {
        if self.asset != animator.asset
            || self.clip != animator.clip
            || self.duration_seconds != animator.duration_seconds
            || self.once != animator.once
            || self.restart != animator.restart
        {
            *self = Self::new(animator);
        }
        let start = self.elapsed_seconds;
        let end = start + f64::from(dt) * f64::from(animator.speed);
        let end = if self.once {
            end.clamp(0., f64::from(self.duration_seconds))
        } else {
            end
        };
        self.elapsed_seconds = end;
        if !end.is_finite() || self.duration_seconds <= 0. {
            return 0;
        }
        let duration = f64::from(self.duration_seconds);
        animator
            .foot_markers
            .iter()
            .filter(|m| m.is_finite() && **m >= 0. && **m < self.duration_seconds)
            .map(|marker| {
                let a = (start - f64::from(*marker)) / duration;
                let b = (end - f64::from(*marker)) / duration;
                if end >= start {
                    (b.floor() - a.floor()).max(0.) as usize
                } else {
                    (a.ceil() - b.ceil()).max(0.) as usize
                }
            })
            .sum()
    }
}

/// AssetServer paths are relative to the project's assets directory.
pub fn valid_sample_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with(['/', '\\'])
        && !path.contains(':')
        && !path.split(['/', '\\']).any(|part| part == "..")
}
