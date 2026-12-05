//! Portable scene and simulation contracts. Coordinates: Y up, metres, right handed.
extern crate self as tdark_core;
pub mod assets;
pub mod audio;
pub mod clock;
pub mod components;
pub mod destruction;
pub mod fracture;
pub mod game;
pub mod geometry;
pub mod graphics;
pub mod io;
pub mod math;
pub mod navigation;
pub mod physics;
pub mod plugin;
pub mod prefab;
pub mod scene;
pub mod settings;
pub mod simulation;
pub mod surface;
pub mod terrain;
pub mod vegetation;
pub mod wind;
pub use tdark_derive::SceneType;
pub trait SceneType {
    fn scene_type_name() -> &'static str;
    fn fields() -> &'static [(&'static str, &'static str, &'static str)];
}
