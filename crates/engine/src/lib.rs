//! Engine boundary shared by native hosts. It intentionally has no Bevy/UI dependency.
pub use tdark_core as core;
pub use tdark_renderer as renderer;
pub use tdark_rhi as rhi;
pub use tdark_services::automation;

pub const ARCHITECTURE: &str = "core -> engine -> native editor/runtime; UI hosts are separate";
