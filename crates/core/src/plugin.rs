//! Versioned C interface: no Rust-owned allocation or trait object crosses a DLL boundary.
use crate::{
    game::GameFactory,
    scene::{ClassDefinition, Scene},
    simulation::{InputFrame, SceneEdit, Simulation, Snapshot, SnapshotDelta},
};
use serde::{Deserialize, Serialize};
use std::{
    ffi::c_void,
    panic::{AssertUnwindSafe, catch_unwind},
};

// Older modules would silently discard the new destruction component in JSON.
pub const ABI_VERSION: u32 = 4;
#[repr(C)]
pub struct BufferView {
    pub data: *const u8,
    pub length: usize,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PluginApi {
    pub version: u32,
    pub create: unsafe extern "C" fn(*const u8, usize) -> *mut c_void,
    pub invoke: unsafe extern "C" fn(*mut c_void, *const u8, usize) -> BufferView,
    pub destroy: unsafe extern "C" fn(*mut c_void),
}
#[derive(Serialize, Deserialize)]
pub enum Command {
    Advance {
        delta_seconds: f32,
        input: InputFrame,
    },
    Edit(SceneEdit),
    Describe,
}
#[derive(Serialize, Deserialize)]
pub struct Reply {
    pub snapshot: Option<Snapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delta: Option<SnapshotDelta>,
    pub classes: Option<Vec<ClassDefinition>>,
    pub error: Option<String>,
}
pub struct PluginSession {
    simulation: Simulation,
    classes: Vec<ClassDefinition>,
    output: Vec<u8>,
    previous: Scene,
}
impl PluginSession {
    fn dispatch(&mut self, bytes: &[u8]) -> Result<Reply, String> {
        let command = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        match command {
            Command::Advance {
                delta_seconds,
                input,
            } => self.simulation.advance(delta_seconds, &input),
            Command::Edit(edit) => self.simulation.apply_edit(edit)?,
            Command::Describe => {
                return Ok(Reply {
                    snapshot: None,
                    delta: None,
                    classes: Some(self.classes.clone()),
                    error: None,
                });
            }
        }
        let snapshot = self.simulation.snapshot();
        let delta = SnapshotDelta::between(&self.previous, &snapshot);
        self.previous = snapshot.scene;
        Ok(Reply {
            snapshot: None,
            delta: Some(delta),
            classes: None,
            error: None,
        })
    }
}
/// # Safety
/// Input must reference `length` readable bytes for this call.
pub unsafe fn create_session(
    data: *const u8,
    length: usize,
    factory: GameFactory,
    classes: Vec<ClassDefinition>,
) -> *mut c_void {
    if data.is_null() {
        return std::ptr::null_mut();
    }
    catch_unwind(AssertUnwindSafe(|| {
        let bytes = unsafe { std::slice::from_raw_parts(data, length) };
        let scene: Scene = serde_json::from_slice(bytes).ok()?;
        let mut simulation = Simulation::new(scene.clone());
        simulation.set_game(factory());
        Some(
            Box::into_raw(Box::new(PluginSession {
                simulation,
                classes,
                output: Vec::new(),
                previous: scene,
            }))
            .cast(),
        )
    }))
    .ok()
    .flatten()
    .unwrap_or(std::ptr::null_mut())
}
/// # Safety
/// Session must be created by this library and used exclusively; input is readable.
pub unsafe fn invoke_session(session: *mut c_void, data: *const u8, length: usize) -> BufferView {
    if session.is_null() || data.is_null() {
        return BufferView {
            data: std::ptr::null(),
            length: 0,
        };
    }
    let session = unsafe { &mut *session.cast::<PluginSession>() };
    let bytes = unsafe { std::slice::from_raw_parts(data, length) };
    let result = catch_unwind(AssertUnwindSafe(|| session.dispatch(bytes)));
    let reply = match result {
        Ok(Ok(reply)) => reply,
        other => Reply {
            snapshot: None,
            delta: None,
            classes: None,
            error: Some(match other {
                Ok(Err(error)) => error,
                _ => "O script Rust interrompeu a execução".into(),
            }),
        },
    };
    session.output = serde_json::to_vec(&reply).unwrap_or_default();
    BufferView {
        data: session.output.as_ptr(),
        length: session.output.len(),
    }
}
/// # Safety
/// Session must belong to this library, be exclusively owned and be destroyed once.
pub unsafe fn destroy_session(session: *mut c_void) {
    if !session.is_null() {
        drop(unsafe { Box::from_raw(session.cast::<PluginSession>()) });
    }
}
#[macro_export]
macro_rules! export_game_plugin {
    ($factory:expr, $classes:path) => {
        unsafe extern "C" fn tdark_create(data: *const u8, length: usize) -> *mut std::ffi::c_void {
            unsafe { $crate::plugin::create_session(data, length, $factory, $classes()) }
        }
        unsafe extern "C" fn tdark_invoke(
            session: *mut std::ffi::c_void,
            data: *const u8,
            length: usize,
        ) -> $crate::plugin::BufferView {
            unsafe { $crate::plugin::invoke_session(session, data, length) }
        }
        unsafe extern "C" fn tdark_destroy(session: *mut std::ffi::c_void) {
            unsafe { $crate::plugin::destroy_session(session) }
        }
        #[unsafe(no_mangle)]
        pub extern "C" fn tdark_game_api() -> $crate::plugin::PluginApi {
            $crate::plugin::PluginApi {
                version: $crate::plugin::ABI_VERSION,
                create: tdark_create,
                invoke: tdark_invoke,
                destroy: tdark_destroy,
            }
        }
    };
}
