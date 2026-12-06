//! Hot-loaded game simulation. The renderer remains in the editor process.
use std::{
    ffi::c_void,
    mem::ManuallyDrop,
    path::{Path, PathBuf},
    sync::Arc,
};
use tdark_core::{
    plugin::{Command, PluginApi, Reply},
    scene::{ClassDefinition, Scene},
    simulation::{InputFrame, SceneEdit, Simulation, Snapshot},
};

pub struct GameModule {
    api: PluginApi,
    library: ManuallyDrop<libloading::Library>,
    copy: PathBuf,
}
impl GameModule {
    pub fn load(source: &Path, project: &Path) -> Result<Arc<Self>, String> {
        let directory = project.join(".tdark/modules");
        std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let copy = directory.join(format!(
            "game-{}-{stamp}.{}",
            std::process::id(),
            std::env::consts::DLL_EXTENSION
        ));
        std::fs::copy(source, &copy).map_err(|e| e.to_string())?;
        // The project explicitly supplies native code. Keep its library loaded
        // until every simulation using its function pointers has been destroyed.
        let library = unsafe { libloading::Library::new(&copy) }.map_err(|e| e.to_string())?;
        let entry =
            unsafe { library.get::<unsafe extern "C" fn() -> PluginApi>(b"tdark_game_api\0") }
                .map_err(|e| e.to_string())?;
        let api = unsafe { entry() };
        if api.version != tdark_core::plugin::ABI_VERSION {
            return Err(format!(
                "Módulo de scripts ABI {}; a engine exige ABI {}. Recompile o módulo do projeto antes de jogar.",
                api.version,
                tdark_core::plugin::ABI_VERSION
            ));
        }
        Ok(Arc::new(Self {
            api,
            library: ManuallyDrop::new(library),
            copy,
        }))
    }
    pub fn create(self: &Arc<Self>, scene: &Scene) -> Result<ModuleSimulation, String> {
        let bytes = serde_json::to_vec(scene).map_err(|e| e.to_string())?;
        let handle = unsafe { (self.api.create)(bytes.as_ptr(), bytes.len()) };
        if handle.is_null() {
            return Err("Não foi possível iniciar a simulação dos scripts".into());
        }
        Ok(ModuleSimulation {
            module: self.clone(),
            handle,
            snapshot: Snapshot::initial(scene.clone()),
        })
    }
    pub fn classes(self: &Arc<Self>) -> Result<Vec<ClassDefinition>, String> {
        let mut simulation = self.create(&Scene::new(&Default::default()))?;
        Ok(simulation
            .command(Command::Describe)?
            .classes
            .unwrap_or_default())
    }
}
impl Drop for GameModule {
    fn drop(&mut self) {
        // Arc ownership guarantees all simulation handles have been destroyed.
        // Unload before deleting the copied DLL so this also works on Windows.
        unsafe { ManuallyDrop::drop(&mut self.library) };
        let _ = std::fs::remove_file(&self.copy);
    }
}
pub struct ModuleSimulation {
    module: Arc<GameModule>,
    handle: *mut c_void,
    snapshot: Snapshot,
}
// The pointer exclusively owns a Send + Sync Simulation in the module. Calls
// require &mut self, so ECS cannot invoke it concurrently or alias its buffer.
unsafe impl Send for ModuleSimulation {}
unsafe impl Sync for ModuleSimulation {}
impl ModuleSimulation {
    fn command(&mut self, command: Command) -> Result<Reply, String> {
        let bytes = serde_json::to_vec(&command).map_err(|e| e.to_string())?;
        let reply = unsafe { (self.module.api.invoke)(self.handle, bytes.as_ptr(), bytes.len()) };
        if reply.data.is_null() || reply.length > 64 * 1024 * 1024 {
            return Err("Resposta inválida dos scripts".into());
        }
        // Borrowed module memory stays valid until the next command. Decode now.
        let bytes = unsafe { std::slice::from_raw_parts(reply.data, reply.length) };
        let mut reply: Reply = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if let Some(error) = &reply.error {
            return Err(error.clone());
        }
        if let Some(snapshot) = reply.snapshot.take() {
            self.snapshot = snapshot;
        }
        if let Some(delta) = reply.delta.take() {
            delta.apply(&mut self.snapshot)?;
        }
        Ok(reply)
    }
}
impl Drop for ModuleSimulation {
    fn drop(&mut self) {
        unsafe { (self.module.api.destroy)(self.handle) };
    }
}
pub enum EmbeddedRuntime {
    Builtin(Box<Simulation>),
    Module(ModuleSimulation),
}
impl EmbeddedRuntime {
    pub fn advance(&mut self, delta_seconds: f32, input: &InputFrame) -> Result<Snapshot, String> {
        match self {
            Self::Builtin(simulation) => {
                simulation.advance(delta_seconds, input);
                Ok(simulation.snapshot())
            }
            Self::Module(simulation) => {
                simulation.command(Command::Advance {
                    delta_seconds,
                    input: input.clone(),
                })?;
                Ok(simulation.snapshot.clone())
            }
        }
    }
    pub fn edit(&mut self, edit: SceneEdit) -> Result<(), String> {
        match self {
            Self::Builtin(simulation) => simulation.apply_edit(edit),
            Self::Module(simulation) => simulation.command(Command::Edit(edit)).map(|_| ()),
        }
    }
}
