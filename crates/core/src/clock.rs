use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Environment {
    pub minutes: f32,
    pub automatic: bool,
    pub day_seconds: f32,
    pub paused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exposure_ev100: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_exposure: Option<bool>,
    #[serde(default)]
    pub wind: crate::wind::WindSettings,
    #[serde(default)]
    pub wind_seconds: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wind_transition: Option<crate::wind::WindTransition>,
}
impl Default for Environment {
    fn default() -> Self {
        Self {
            minutes: 720.,
            automatic: false,
            day_seconds: 600.,
            paused: false,
            exposure_ev100: None,
            auto_exposure: None,
            wind: Default::default(),
            wind_seconds: 0.,
            wind_transition: None,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Sun {
    pub direction: Vec3,
    pub color: [f32; 3],
    pub illuminance: f32,
    pub sky: [f32; 3],
    pub ambient: f32,
}
impl Environment {
    pub fn set_wind(&mut self, wind: crate::wind::WindSettings) -> Result<(), String> {
        wind.validate()?;
        self.wind = wind;
        self.wind_transition = None;
        Ok(())
    }
    pub fn transition_wind(
        &mut self,
        target: crate::wind::WindSettings,
        seconds: f32,
    ) -> Result<(), String> {
        target.validate()?;
        if !seconds.is_finite() || seconds < 0. {
            return Err("Duração de transição inválida".into());
        }
        if seconds == 0. {
            return self.set_wind(target);
        }
        let mut from = self.wind.clone();
        let mut destination = target.clone();
        if !from.enabled {
            from.velocity = Vec3::ZERO;
            from.gust_strength = 0.;
            from.turbulence = 0.;
        }
        if !destination.enabled {
            destination.velocity = Vec3::ZERO;
            destination.gust_strength = 0.;
            destination.turbulence = 0.;
        }
        self.wind_transition = Some(crate::wind::WindTransition {
            from,
            target: destination,
            duration: seconds,
            elapsed: 0.,
        });
        self.wind = self.wind_transition.as_ref().unwrap().from.clone();
        self.wind_transition.as_mut().unwrap().target.enabled = target.enabled;
        Ok(())
    }
    pub fn set_time(&mut self, hhmm: &str) -> Result<(), &'static str> {
        let (h, m) = hhmm.split_once(':').ok_or("Use HH:MM")?;
        if h.len() != 2 || m.len() != 2 {
            return Err("Use HH:MM");
        }
        let h: u32 = h.parse().map_err(|_| "Hora inválida")?;
        let m: u32 = m.parse().map_err(|_| "Minuto inválido")?;
        if h > 23 || m > 59 {
            return Err("Horário fora do intervalo");
        }
        self.minutes = (h * 60 + m) as f32;
        Ok(())
    }
    pub fn time(&self) -> String {
        let m = self.minutes.rem_euclid(1440.) as u32;
        format!("{:02}:{:02}", m / 60, m % 60)
    }
    pub fn tick(&mut self, seconds: f32, game_paused: bool) {
        if !game_paused {
            self.wind_seconds += seconds.max(0.);
            if let Some(transition) = &mut self.wind_transition {
                transition.elapsed += seconds.max(0.);
                self.wind = transition
                    .from
                    .interpolate(&transition.target, transition.elapsed / transition.duration);
                if transition.elapsed >= transition.duration {
                    self.wind = transition.target.clone();
                    self.wind_transition = None;
                }
            }
        }
        if self.automatic && !self.paused && !game_paused {
            self.minutes = (self.minutes + seconds.max(0.) * 1440. / self.day_seconds.max(1.))
                .rem_euclid(1440.);
        }
    }
    pub fn sun(&self) -> Sun {
        let angle = (self.minutes / 1440. - 0.25) * std::f32::consts::TAU;
        let height = angle.sin();
        let daylight = ((height + 0.12) / 0.5).clamp(0., 1.);
        let warm = (1. - height.abs() * 3.).clamp(0., 1.);
        Sun {
            direction: Vec3::new(angle.cos(), -height, 0.3).normalize(),
            color: [1., 1. - warm * 0.4, 1. - warm * 0.7],
            illuminance: height.max(0.) * 18000.,
            sky: [
                0.018 + daylight * 0.26 + warm * 0.12,
                0.025 + daylight * 0.37,
                0.06 + daylight * 0.47,
            ],
            ambient: 30. + daylight * 180.,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn midnight_pause_and_lighting() {
        let mut e = Environment::default();
        assert_eq!(e.time(), "12:00");
        let noon = e.sun().illuminance;
        e.set_time("00:00").unwrap();
        assert!(noon > e.sun().illuminance);
        assert!(e.set_time("24:00").is_err());
        e.set_time("23:59").unwrap();
        e.automatic = true;
        e.day_seconds = 1440.;
        e.tick(2., true);
        assert_eq!(e.time(), "23:59");
        e.tick(2., false);
        assert_eq!(e.time(), "00:01");
    }
}
