//! Project-owned gameplay. The engine supplies mechanisms, not enemy policies.
use crate::{physics::Physics, scene::Scene};

pub trait GameCode: Send + Sync + 'static {
    fn receive_input(&mut self, _: &crate::simulation::InputFrame) {}
    fn before_physics(&mut self, scene: &mut Scene, physics: &Physics, delta_seconds: f32);
}
pub struct NoGameCode;
impl GameCode for NoGameCode {
    fn before_physics(&mut self, _: &mut Scene, _: &Physics, _: f32) {}
}
pub type GameFactory = fn() -> Box<dyn GameCode>;
pub fn empty_game() -> Box<dyn GameCode> {
    Box::new(NoGameCode)
}
