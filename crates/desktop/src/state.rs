use bevy::prelude::Resource;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tdark_core::{
    io,
    scene::{EntityId, History, Project, Scene},
    settings::Settings,
    simulation::{InputFrame, SceneEdit, Snapshot},
};

pub struct PlaySession {
    pub runtime: crate::game_module::EmbeddedRuntime,
    pub paused: bool,
    pub last_tick: u64,
    pub last_sample: u64,
    pub received: Instant,
}
pub struct GizmoDrag {
    pub entity: u64,
    pub axis: bevy::prelude::Vec3,
    pub origin: bevy::prelude::Vec3,
    pub mouse: bevy::prelude::Vec2,
}
#[derive(Resource)]
pub struct EditorState {
    pub(crate) preview: Option<crate::preview::PreviewProcess>,
    pub game_texture: Option<bevy_egui::egui::TextureId>,
    pub editor_backend: String,
    pub render_worker: bool,
    pub game_backend_requested: Option<tdark_core::graphics::GraphicsBackend>,
    pub preview_aim_ray: Option<tdark_core::simulation::InputRay>,
    pub capture_surface: Option<u64>,
    pub launcher: bool,
    pub exit_requested: bool,
    pub create_project_open: bool,
    pub new_project_name: String,
    pub new_project_directory: String,
    pub graphics_status: crate::graphics::GraphicsStatus,
    pub settings_draft: Option<tdark_core::settings::GameSettings>,
    pub code_view: Option<(String, String)>,
    pub project_build: Option<crate::projects::ProjectBuild>,
    pub code_watch: crate::projects::CodeWatch,
    pub play_requested: bool,
    pub game_view: bool,
    pub game_yaw: f32,
    pub game_pitch: f32,
    pub pointer_captured: bool,
    pub action_serials: std::collections::BTreeMap<String, u64>,
    pub game_module: Option<std::sync::Arc<crate::game_module::GameModule>>,
    pub scene: Scene,
    pub project: Project,
    pub asset_index: tdark_core::assets::AssetIndex,
    pub asset_browser: crate::asset_browser::AssetBrowser,
    pub model_issues: std::collections::BTreeMap<String, String>,
    pub model_recheck: Option<String>,
    pub fracture_request: Option<EntityId>,
    pub fracture_busy: bool,
    pub fracture_preview: Option<EntityId>,
    pub pending_asset_drop: Option<(PathBuf, bevy::prelude::Vec2)>,
    pub project_dir: PathBuf,
    pub path: PathBuf,
    pub selected: Option<EntityId>,
    pub history: History,
    pub session: Option<PlaySession>,
    pub live: Option<Snapshot>,
    received_scene: Option<Scene>,
    pub pending_edit: Option<SceneEdit>,
    sample_received: Instant,
    pub standalone: bool,
    pub simulation: Option<tdark_core::simulation::Simulation>,
    pub metrics_open: bool,
    pub environment_open: bool,
    pub project_open: bool,
    pub settings_open: bool,
    pub about_open: bool,
    pub help_open: bool,
    pub settings: Settings,
    pub settings_path: PathBuf,
    pub status: String,
    pub logs: Vec<String>,
    pub dirty: bool,
    pub frame_times: VecDeque<f32>,
    pub cpu_ms: f32,
    pub memory: u64,
    pub viewport: bevy_egui::egui::Rect,
    pub viewport_layer: bevy_egui::egui::LayerId,
    pub viewport_texture: Option<bevy_egui::egui::TextureId>,
    pub viewport_overlay_texture: Option<bevy_egui::egui::TextureId>,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub focus: bevy::prelude::Vec3,
    pub third_person: bool,
    pub sequence: u64,
    pub jump_serial: u64,
    pub interact_serial: u64,
    pub last_footstep_sequence: u64,
    pub capture: Option<String>,
    pub capture_directory: PathBuf,
    pub capture_after: Option<(f32, String)>,
    pub capture_index: u32,
    pub elapsed: f32,
    pub auto_capture: bool,
    pub dock: Option<egui_dock::DockState<String>>,
    pub detached_panels: Vec<String>,
    pub terrain_tool: bool,
    pub brush: crate::terrain_tools::BrushState,
    pub vegetation_summary: String,
    pub navigation_debug: bool,
    pub navigation_summary: (usize, usize, usize),
    pub brush_radius: f32,
    pub brush_strength: f32,
    pub inspector_tab: usize,
    pub keep_proportions: bool,
    pub gizmo_drag: Option<GizmoDrag>,
    pub screenshot_stage: u32,
}
impl EditorState {
    pub fn new(standalone: bool) -> Self {
        let args = std::env::args().collect::<Vec<_>>();
        let launcher = !standalone
            && !args
                .iter()
                .any(|a| matches!(a.as_str(), "--project" | "--scene" | "--capture-tour"));
        let project_dir = args
            .windows(2)
            .find(|a| a[0] == "--project")
            .map(|a| PathBuf::from(&a[1]))
            .unwrap_or_else(|| {
                if standalone && Path::new("project.json").exists() {
                    PathBuf::from(".")
                } else {
                    std::env::current_dir().unwrap_or_default()
                }
            });
        let project_dir = project_dir.canonicalize().unwrap_or(project_dir);
        let project: Project = io::read(&project_dir.join("project.json")).unwrap_or_default();
        let path = args
            .windows(2)
            .find(|a| a[0] == "--scene")
            .map(|a| PathBuf::from(&a[1]))
            .unwrap_or_else(|| {
                if standalone && project_dir.join("content/scenes/main.json").exists() {
                    project_dir.join("content/scenes/main.json")
                } else {
                    project_dir.join(&project.entry_scene)
                }
            });
        let path = if path.is_relative() && !path.exists() {
            project_dir.join(path)
        } else {
            path
        };
        let scene = if path.exists() {
            match io::load_scene(&path) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("{e}");
                    Scene::new(&project)
                }
            }
        } else {
            Scene::new(&project)
        };
        let mut logs = vec![
            "Engine inicializada · Vulkan / Metal · 1 unidade = 1 metro".into(),
            "Cena pronta: terreno, colisão, Living e iluminação às 12:00".into(),
        ];
        logs.extend(scene.warnings.iter().cloned());
        let simulation = standalone.then(|| tdark_core::simulation::Simulation::new(scene.clone()));
        let asset_index = io::read(&project_dir.join("assets-index.json")).unwrap_or_default();
        let mut settings = Settings::default();
        let settings_path = args
            .windows(2)
            .find(|pair| {
                pair[0] == "--diagnostic-settings"
                    || (pair[0] == "--preview-settings" && standalone)
            })
            .map(|pair| PathBuf::from(&pair[1]))
            .unwrap_or_else(|| project_dir.join(".tdark/settings.json"));
        let saved = io::read(&settings_path).unwrap_or_else(|_| project.initial_settings.clone());
        if settings
            .apply_with_timeout(saved, Duration::from_secs(15))
            .is_ok()
        {
            let _ = settings.confirm();
        }
        if !launcher && project_dir.join("project.json").is_file() {
            crate::projects::remember(&project_dir, &project.name);
        }
        Self {
            preview: None,
            game_texture: None,
            preview_aim_ray: None,
            capture_surface: None,
            editor_backend: String::new(),
            render_worker: args.iter().any(|a| a == "--render-worker"),
            game_backend_requested: None,
            launcher,
            exit_requested: false,
            create_project_open: false,
            new_project_name: "Meu jogo".into(),
            new_project_directory: std::env::current_dir()
                .unwrap_or_default()
                .parent()
                .unwrap_or(Path::new("."))
                .join("meu-jogo")
                .display()
                .to_string(),
            graphics_status: Default::default(),
            settings_draft: None,
            code_view: None,
            project_build: None,
            code_watch: Default::default(),
            play_requested: false,
            game_view: false,
            game_yaw: 0.,
            game_pitch: 0.,
            pointer_captured: false,
            action_serials: Default::default(),
            game_module: None,
            scene,
            project,
            asset_index,
            asset_browser: Default::default(),
            model_issues: Default::default(),
            model_recheck: None,
            fracture_request: None,
            fracture_busy: false,
            fracture_preview: None,
            pending_asset_drop: None,
            project_dir,
            path,
            selected: None,
            history: History::default(),
            session: None,
            live: None,
            received_scene: None,
            pending_edit: None,
            sample_received: Instant::now(),
            standalone,
            simulation,
            metrics_open: false,
            environment_open: false,
            project_open: false,
            settings_open: false,
            about_open: false,
            help_open: false,
            settings,
            settings_path,
            status: "Pronto".into(),
            logs,
            dirty: false,
            frame_times: VecDeque::new(),
            cpu_ms: 0.,
            memory: 0,
            viewport: bevy_egui::egui::Rect::NOTHING,
            viewport_layer: bevy_egui::egui::LayerId::background(),
            viewport_texture: None,
            viewport_overlay_texture: None,
            yaw: 0.6,
            pitch: 0.48,
            distance: 22.,
            focus: bevy::prelude::Vec3::new(0., 0., -2.),
            third_person: true,
            sequence: 0,
            jump_serial: 0,
            interact_serial: 0,
            last_footstep_sequence: 0,
            capture: None,
            capture_directory: args
                .windows(2)
                .find(|a| a[0] == "--capture-dir")
                .map(|a| PathBuf::from(&a[1]))
                .unwrap_or_else(|| PathBuf::from("docs/captures")),
            capture_after: None,
            capture_index: 0,
            elapsed: 0.,
            auto_capture: args
                .iter()
                .any(|a| a == "--capture-tour" || a == "--capture-launcher"),
            dock: None,
            detached_panels: Vec::new(),
            terrain_tool: false,
            brush: crate::terrain_tools::BrushState {
                density: 3.,
                ..Default::default()
            },
            vegetation_summary: String::new(),
            navigation_debug: false,
            navigation_summary: (0, 0, 0),
            brush_radius: 3.,
            brush_strength: 0.25,
            inspector_tab: 0,
            keep_proportions: false,
            gizmo_drag: None,
            screenshot_stage: 0,
        }
    }
    pub fn active_scene(&self) -> &Scene {
        self.live.as_ref().map(|s| &s.scene).unwrap_or(&self.scene)
    }
    pub fn render_visible(&self, id: EntityId) -> bool {
        let scene = self.active_scene();
        if !self.standalone
            && !self.game_view
            && let Some(root) = self.fracture_preview
            && let Some(config) = scene
                .entity(root)
                .and_then(|entity| entity.destructible.as_ref())
            && !config.broken
            && !config.fragments.is_empty()
        {
            if id == root {
                return false;
            }
            if config.fragments.contains(&id) {
                return scene.enabled_in_hierarchy(id);
            }
        }
        scene.render_visible(id)
    }
    pub fn render_alpha(&self) -> f32 {
        self.live
            .as_ref()
            .map(|s| {
                // The embedded simulation already supplies this frame's alpha.
                // Advancing it separately for each mesh jitters shared hierarchies.
                s.interpolation_alpha.clamp(0., 1.)
            })
            .unwrap_or(1.)
    }
    pub fn render_matrix(&self, id: EntityId) -> bevy::prelude::Mat4 {
        self.live
            .as_ref()
            .map(|s| {
                crate::camera_anchor::matrix(
                    &s.scene,
                    s,
                    id,
                    self.render_alpha(),
                    self.game_yaw,
                    self.game_pitch,
                    self.third_person,
                )
            })
            .unwrap_or_else(|| self.scene.world_matrix(id))
    }
    pub fn render_ragdoll_pose(
        &self,
        id: EntityId,
        index: usize,
    ) -> Option<tdark_core::scene::Transform> {
        self.live
            .as_ref()
            .and_then(|s| s.ragdoll_pose(id, index, self.render_alpha()))
            .or_else(|| {
                self.active_scene()
                    .entity(id)?
                    .ragdoll
                    .as_ref()?
                    .poses
                    .get(index)
                    .cloned()
            })
    }
    pub fn utility_window_open(&self) -> bool {
        self.environment_open
            || self.project_open
            || self.settings_open
            || self.settings.pending()
            || self.about_open
            || self.help_open
            || self.metrics_open
            || self.code_view.is_some()
    }
    pub fn active_scene_mut(&mut self) -> &mut Scene {
        if let Some(s) = &mut self.live {
            &mut s.scene
        } else {
            &mut self.scene
        }
    }
    pub fn log(&mut self, message: impl Into<String>) {
        self.status = message.into();
        self.logs.push(self.status.clone());
        if self.logs.len() > 200 {
            self.logs.remove(0);
        }
    }
    pub fn checkpoint(&mut self) {
        if self.session.is_none() {
            self.history.checkpoint(&self.scene);
        }
    }
    pub fn new_scene(&mut self) {
        self.stop();
        self.checkpoint();
        self.scene = Scene::new(&self.project);
        self.selected = None;
        self.dirty = true;
        self.log("Nova cena · terreno 1 m · 12:00");
    }
    pub fn save(&mut self) {
        if self.session.is_some() {
            self.log("Use Aplicar cena ou Aplicar seleção para persistir o Play");
            return;
        }
        match io::atomic_write(&self.path, &self.scene) {
            Ok(()) => {
                self.dirty = false;
                self.log(format!("Salvo: {}", self.path.display()));
            }
            Err(e) => self.log(e.to_string()),
        }
    }
    pub fn open_scene(&mut self, path: PathBuf) {
        match io::load_scene(&path) {
            Ok(s) => {
                self.jump_serial = 0;
                self.interact_serial = 0;
                self.last_footstep_sequence = 0;
                self.jump_serial = 0;
                self.interact_serial = 0;
                self.stop();
                self.checkpoint();
                self.scene = s;
                self.path = path;
                self.selected = None;
                self.dirty = false;
                self.log("Cena carregada");
            }
            Err(e) => self.log(e.to_string()),
        }
    }
    pub fn start(&mut self) {
        use crate::game_module::EmbeddedRuntime;
        if self.session.is_some() {
            return;
        }
        let runtime = if let Some(module) = &self.game_module {
            match module.create(&self.scene) {
                Ok(simulation) => EmbeddedRuntime::Module(simulation),
                Err(error) => {
                    self.log(error);
                    return;
                }
            }
        } else if self.project.code_manifest.is_some() {
            self.log("Scripts ainda indispon?veis. Aguarde a atualiza??o em segundo plano. Jogar n?o inicia compila??o.");
            return;
        } else {
            EmbeddedRuntime::Builtin(Box::new(tdark_core::simulation::Simulation::new(
                self.scene.clone(),
            )))
        };
        self.live = Some(Snapshot::initial(self.scene.clone()));
        self.received_scene = Some(self.scene.clone());
        self.pending_edit = None;
        self.sample_received = Instant::now();
        self.session = Some(PlaySession {
            runtime,
            paused: false,
            last_tick: 0,
            last_sample: 0,
            received: Instant::now(),
        });
        self.game_view = true;
        if let Some(player) = self
            .scene
            .entities
            .iter()
            .find(|e| e.player_input.is_some())
        {
            self.game_yaw = player.transform.rotation.y.to_radians();
            self.game_pitch = -player.transform.rotation.x.to_radians();
        }
        self.action_serials.clear();
        if !self.standalone {
            crate::dock::select_view(self, "Game");
        }
        self.third_person = self.project.camera.initial_third_person;
        self.log(if self.standalone {
            "Prévia iniciada com os scripts carregados; sem compilação."
        } else {
            "Play dentro do editor; scripts já carregados; sem compilação."
        });
    }
    pub fn stop(&mut self) {
        self.preview = None;
        self.game_texture = None;
        self.preview_aim_ray = None;
        self.game_backend_requested = None;
        self.pointer_captured = false;
        self.play_requested = false;
        if self.session.take().is_some() {
            self.live = None;
            self.received_scene = None;
            self.pending_edit = None;
            self.log("Play encerrado; alterações temporárias descartadas");
        }
    }
    pub fn apply_play(&mut self, selected: bool) {
        let Some(live) = &self.live else {
            return;
        };
        if selected && self.selected.is_none() {
            self.log("Selecione um objeto");
            return;
        }
        let mut candidate = self.scene.clone();
        candidate.apply_editable(&live.scene, if selected { self.selected } else { None });
        match candidate
            .validate()
            .map_err(io::DataError::Validation)
            .and_then(|()| io::atomic_write(&self.path, &candidate))
        {
            Ok(()) => {
                self.history.checkpoint(&self.scene);
                self.scene = candidate;
                self.dirty = false;
                self.log("Propriedades aplicadas por ID · gravação atômica · Ctrl+Z para desfazer");
            }
            Err(e) => self.log(e.to_string()),
        }
    }
    pub fn poll(&mut self, input: &InputFrame, delta_seconds: f32) {
        let Some(session) = &mut self.session else {
            return;
        };
        if let Some(edit) = self.pending_edit.take()
            && let Err(error) = session.runtime.edit(edit)
        {
            self.log(error);
            return;
        }
        match session.runtime.advance(delta_seconds, input) {
            Ok(snapshot) => {
                session.last_tick = snapshot.metrics.tick;
                session.last_sample = snapshot.sample_sequence;
                session.received = Instant::now();
                self.sample_received = Instant::now();
                self.received_scene = Some(snapshot.scene.clone());
                self.live = Some(snapshot);
            }
            Err(error) => {
                self.stop();
                self.log(error);
            }
        }
    }
    pub fn send_edit(&mut self) {
        self.active_scene_mut().break_edited_prefabs();
        self.dirty = true;
        if let (Some(_), Some(live), Some(before)) =
            (&self.session, &self.live, &self.received_scene)
        {
            let edit = SceneEdit::between(self.sequence, before, &live.scene);
            if let Some(pending) = &mut self.pending_edit {
                if let Err(e) = pending.merge(edit) {
                    self.log(e);
                    return;
                }
            } else {
                self.pending_edit = Some(edit);
            }
        }
    }
    pub fn capture(&mut self, label: &str) {
        // Preserve evidence from previous editor sessions in this directory.
        let path = loop {
            self.capture_index += 1;
            let path = self
                .capture_directory
                .join(format!("{:02}-{label}.png", self.capture_index));
            if !path.exists() {
                break path;
            }
        };
        self.capture = Some(path.to_string_lossy().into());
    }
    pub fn export(&mut self) {
        let result = (|| -> Result<PathBuf, String> {
            let dir = Path::new("dist").join(self.project.name.replace(['/', '\\'], "_"));
            std::fs::create_dir_all(dir.join("content/scenes")).map_err(|e| e.to_string())?;
            io::atomic_write(&dir.join("content/scenes/main.json"), &self.scene)
                .map_err(|e| e.to_string())?;
            io::atomic_write(&dir.join("project.json"), &self.project)
                .map_err(|e| e.to_string())?;
            let exe = std::env::current_exe()
                .map_err(|e| e.to_string())?
                .with_file_name(if cfg!(windows) {
                    "tdark-runtime.exe"
                } else {
                    "tdark-runtime"
                });
            std::fs::copy(&exe, dir.join(exe.file_name().unwrap())).map_err(|e| e.to_string())?;
            fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
                std::fs::create_dir_all(to)?;
                for entry in std::fs::read_dir(from)? {
                    let e = entry?;
                    if e.file_type()?.is_dir() {
                        copy_tree(&e.path(), &to.join(e.file_name()))?;
                    } else {
                        std::fs::copy(e.path(), to.join(e.file_name()))?;
                    }
                }
                Ok(())
            }
            if crate::asset_browser::root(&self.project_dir).exists() {
                copy_tree(
                    &crate::asset_browser::root(&self.project_dir),
                    &dir.join("Assets"),
                )
                .map_err(|e| e.to_string())?;
            }
            io::atomic_write(&dir.join("content/base.json"),&serde_json::json!({"version":1,"modules":self.project.modules,"scene":"content/scenes/main.json","ram_budget_mb":self.project.ram_budget_mb,"vram_budget_mb":self.project.vram_budget_mb})).map_err(|e|e.to_string())?;
            std::fs::write(
                dir.join("PLAY.txt"),
                "tdark-runtime --project . --scene content/scenes/main.json\n",
            )
            .map_err(|e| e.to_string())?;
            Ok(dir)
        })();
        match result {
            Ok(dir) => self.log(format!(
                "Exportado: {} · runtime do perfil de compilação atual",
                dir.display()
            )),
            Err(e) => self.log(e),
        }
    }
}
