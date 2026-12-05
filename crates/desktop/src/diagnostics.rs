//! Bounded, non-blocking timing samples for frame-stall diagnosis.
use bevy::prelude::*;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Resource, Default, Clone)]
pub(crate) struct CpuTimings(Arc<Mutex<BTreeMap<&'static str, f64>>>);

pub(crate) struct StageTimer {
    timings: CpuTimings,
    name: &'static str,
    started: Instant,
}

impl CpuTimings {
    pub(crate) fn measure(&self, name: &'static str) -> StageTimer {
        StageTimer {
            timings: self.clone(),
            name,
            started: Instant::now(),
        }
    }

    pub(crate) fn snapshot(&self) -> Vec<(String, f64)> {
        self.0
            .try_lock()
            .map(|samples| {
                samples
                    .iter()
                    .map(|(name, ms)| ((*name).into(), *ms))
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl Drop for StageTimer {
    fn drop(&mut self) {
        if let Ok(mut samples) = self.timings.0.try_lock() {
            samples.insert(self.name, self.started.elapsed().as_secs_f64() * 1000.);
        }
    }
}

pub(crate) fn install(app: &mut App) {
    app.init_resource::<CpuTimings>();
    let seconds = std::env::args()
        .collect::<Vec<_>>()
        .windows(2)
        .find(|pair| pair[0] == "--frame-probe-seconds")
        .and_then(|pair| pair[1].parse::<f64>().ok())
        .filter(|seconds| seconds.is_finite() && *seconds > 0.);
    if let Some(seconds) = seconds {
        let started = Instant::now();
        app.add_systems(Last, move |mut exit: MessageWriter<bevy::app::AppExit>| {
            if started.elapsed() >= Duration::from_secs_f64(seconds) {
                exit.write(bevy::app::AppExit::Success);
            }
        });
    }
}
