//! Offscreen alternate-API rendering. The editor owns simulation, scripts and audio.
use crate::{graphics::GraphicsStatus, state::EditorState, view::SceneCamera};
use bevy::{
    camera::RenderTarget,
    prelude::*,
    render::{
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::TextureUsages,
    },
};
use bevy_egui::{EguiTextureHandle, EguiUserTextures};
use memmap2::{Mmap, MmapMut, MmapOptions};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeMap,
    fs::OpenOptions,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    process::{Child, Command},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    time::Instant,
};
use tdark_core::{
    graphics::GraphicsBackend,
    io,
    scene::Scene,
    simulation::{EntityPose, InputRay, SceneEdit, Snapshot},
};
const SLOT_BYTES: usize = 3840 * 2160 * 4;
const SLOTS: usize = 3;
const MAX_PACKET: usize = 64 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
enum Request {
    Hello(String),
    Update {
        edit: SceneEdit,
        poses: BTreeMap<u64, EntityPose>,
        animation: BTreeMap<u64, tdark_core::audio::AnimationPlayback>,
        alpha: f32,
        metrics: tdark_core::simulation::RuntimeMetrics,
        paused: bool,
        visible: bool,
        yaw: f32,
        pitch: f32,
        third: bool,
        width: u32,
        height: u32,
        settings: tdark_core::settings::GameSettings,
    },
    Release(usize),
    Shutdown,
}
#[derive(Serialize, Deserialize)]
enum Reply {
    Applied,
    Frame {
        frame: u64,
        slot: usize,
        width: u32,
        height: u32,
        origin: Vec3,
        direction: Vec3,
        status: GraphicsStatus,
    },
    Error(String),
}
fn send<T: Serialize>(stream: &mut TcpStream, value: &T) -> Result<(), String> {
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_PACKET {
        return Err("Pacote de renderização excede 64 MiB".into());
    }
    stream
        .write_all(&(bytes.len() as u32).to_le_bytes())
        .and_then(|()| stream.write_all(&bytes))
        .map_err(|e| e.to_string())
}
fn receive<T: DeserializeOwned>(stream: &mut TcpStream) -> Result<T, String> {
    let mut length = [0; 4];
    stream.read_exact(&mut length).map_err(|e| e.to_string())?;
    let n = u32::from_le_bytes(length) as usize;
    if n > MAX_PACKET {
        return Err("Pacote de renderização inválido".into());
    }
    let mut bytes = vec![0; n];
    stream.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| e.to_string())
}
pub(crate) struct PreviewProcess {
    child: Child,
    sender: mpsc::Sender<Request>,
    receiver: Mutex<mpsc::Receiver<Reply>>,
    map: Mmap,
    image: Option<Handle<Image>>,
    before: Scene,
    pending: bool,
    started: Instant,
    ready: bool,
    restore_pause: bool,
    stop: Arc<AtomicBool>,
    last_frame: u64,
    requested_size: (u32, u32),
    pub status: GraphicsStatus,
    pub backend: GraphicsBackend,
    pub error: Option<String>,
    pub delivered: u64,
    log: PathBuf,
}
impl Drop for PreviewProcess {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.sender.send(Request::Shutdown);
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
pub(crate) fn launch(state: &mut EditorState, backend: GraphicsBackend) {
    if state.session.is_none() {
        state.start();
    }
    if state.session.is_none() {
        return;
    }
    let restore_pause = state.preview.as_ref().map_or_else(
        || state.session.as_ref().is_some_and(|s| s.paused),
        |p| p.restore_pause,
    );
    state.preview = None;
    state.game_texture = None;
    state.preview_aim_ray = None;
    crate::dock::select_view(state, "Game");
    let same = match backend {
        GraphicsBackend::Vulkan => state.editor_backend == "Vulkan",
        GraphicsBackend::DirectX12 => state.editor_backend == "Dx12",
        GraphicsBackend::Metal => state.editor_backend == "Metal",
        GraphicsBackend::Auto => true,
    };
    state.settings.current.graphics.backend = backend;
    state.game_backend_requested = Some(backend);
    if same {
        if let Some(session) = &mut state.session {
            session.paused = restore_pause;
        }
        state.log("Game usa a API do editor dentro do viewport.");
        return;
    }
    if let Some(session) = &mut state.session {
        session.paused = true;
    }
    let result = (|| -> Result<PreviewProcess, String> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let token = format!("{}-{stamp}", std::process::id());
        let directory = state.project_dir.join(".tdark/previews").join(&token);
        std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        let scene = directory.join("scene.json");
        let settings = directory.join("settings.json");
        io::atomic_write(&scene, state.active_scene()).map_err(|e| e.to_string())?;
        io::atomic_write(&settings, &state.settings.current).map_err(|e| e.to_string())?;
        let frame_path = directory.join("frames.bin");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&frame_path)
            .map_err(|e| e.to_string())?;
        file.set_len((SLOT_BYTES * SLOTS) as u64)
            .map_err(|e| e.to_string())?;
        // Slot ownership transfers through Release; a writer never overwrites a reader's slot.
        let map = unsafe { MmapOptions::new().map(&file) }.map_err(|e| e.to_string())?;
        let listener =
            TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
        let address = listener.local_addr().map_err(|e| e.to_string())?;
        let log = directory.join("renderer.log");
        let output = std::fs::File::create(&log).map_err(|e| e.to_string())?;
        let mut command = Command::new(std::env::current_exe().map_err(|e| e.to_string())?);
        if std::env::args().any(|arg| arg == "--graphics-debug") {
            command.arg("--graphics-debug");
        }
        command
            .arg("--render-worker")
            .arg(address.to_string())
            .arg("--render-token")
            .arg(&token)
            .arg("--frame-map")
            .arg(&frame_path)
            .arg("--project")
            .arg(&state.project_dir)
            .arg("--scene")
            .arg(scene)
            .arg("--preview-settings")
            .arg(settings)
            .arg("--backend")
            .arg(match backend {
                GraphicsBackend::DirectX12 => "dx12",
                GraphicsBackend::Metal => "metal",
                _ => "vulkan",
            })
            .stdout(output.try_clone().map_err(|e| e.to_string())?)
            .stderr(output);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let child = command.spawn().map_err(|e| e.to_string())?;
        let (sender, commands) = mpsc::channel();
        let (replies, receiver) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        std::thread::spawn(move || {
            let result = (|| -> Result<(), String> {
                let mut stream = loop {
                    if thread_stop.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                    match listener.accept() {
                        Ok((stream, _)) => break stream,
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(std::time::Duration::from_millis(10));
                        }
                        Err(error) => return Err(error.to_string()),
                    }
                };
                stream.set_nonblocking(false).map_err(|e| e.to_string())?;
                stream
                    .set_read_timeout(Some(std::time::Duration::from_secs(10)))
                    .map_err(|e| e.to_string())?;
                stream.set_nodelay(true).map_err(|e| e.to_string())?;
                match receive::<Request>(&mut stream)? {
                    Request::Hello(value) if value == token => {}
                    _ => return Err("Renderizador não autenticado".into()),
                }
                stream.set_read_timeout(None).map_err(|e| e.to_string())?;
                let mut writer = stream.try_clone().map_err(|e| e.to_string())?;
                std::thread::spawn(move || {
                    while let Ok(request) = commands.recv() {
                        if send(&mut writer, &request).is_err() {
                            break;
                        }
                    }
                });
                loop {
                    let reply = receive::<Reply>(&mut stream)?;
                    if replies.send(reply).is_err() {
                        return Ok(());
                    }
                }
            })();
            if let Err(error) = result {
                let _ = replies.send(Reply::Error(error));
            }
        });
        Ok(PreviewProcess {
            child,
            sender,
            receiver: Mutex::new(receiver),
            map,
            image: None,
            before: state.active_scene().clone(),
            pending: false,
            started: Instant::now(),
            ready: false,
            restore_pause,
            stop,
            last_frame: 0,
            requested_size: (0, 0),
            status: Default::default(),
            backend,
            error: None,
            delivered: 0,
            log,
        })
    })();
    match result {
        Ok(preview) => {
            state.preview = Some(preview);
            state.log(format!("Preparando Game em {backend:?} na aba do editor…"));
        }
        Err(error) => state.log(format!("Não foi possível preparar Game: {error}")),
    }
}
pub(crate) fn poll(state: &mut EditorState) {
    if let Some(preview) = &mut state.preview {
        if preview.error.is_none() {
            match preview.child.try_wait() {
                Ok(Some(exit)) => {
                    preview.error = Some(format!(
                        "Renderizador encerrado ({exit}). {}",
                        preview.log.display()
                    ))
                }
                Err(error) => preview.error = Some(error.to_string()),
                _ => {}
            }
        }
        if !preview.ready && preview.started.elapsed().as_secs() > 120 {
            preview.error = Some(
                "Renderizador não respondeu em 120 s; consulte o console e tente outra API.".into(),
            );
        }
        if preview.error.is_some()
            && let Some(session) = &mut state.session
        {
            session.paused = true;
        }
    }
}
fn editor_frames(
    timings: Res<crate::diagnostics::CpuTimings>,
    mut state: ResMut<EditorState>,
    mut images: ResMut<Assets<Image>>,
    mut textures: ResMut<EguiUserTextures>,
    mut cameras: Query<&mut Camera, With<SceneCamera>>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    mut registered: Local<Option<Handle<Image>>>,
) {
    // Standalone previews already render directly to their own window. Only
    // the editor may replace its Scene camera with an alternate-API worker.
    if state.standalone {
        return;
    }
    let _timer = timings.measure("embedded_game_transfer");
    let current = state.preview.as_ref().and_then(|p| p.image.clone());
    if *registered != current {
        if let Some(old) = registered.take() {
            textures.remove_image(&old);
        }
        *registered = current;
    }
    for mut camera in &mut cameras {
        camera.is_active = !state.launcher && !(state.game_view && state.preview.is_some());
    }
    if state.session.is_some()
        && state.game_backend_requested != Some(state.settings.current.graphics.backend)
    {
        let backend = state.settings.current.graphics.backend;
        launch(&mut state, backend);
    }
    let Some(mut preview) = state.preview.take() else {
        return;
    };
    let replies = preview
        .receiver
        .lock()
        .unwrap()
        .try_iter()
        .collect::<Vec<_>>();
    for reply in replies {
        match reply {
            Reply::Applied => preview.pending = false,
            Reply::Error(error) => {
                preview.error = Some(error);
                if let Some(session) = &mut state.session {
                    session.paused = true;
                }
            }
            Reply::Frame {
                frame,
                slot,
                width,
                height,
                origin,
                direction,
                status,
            } => {
                let length = width as usize * height as usize * 4;
                if frame > preview.last_frame
                    && (width, height) == preview.requested_size
                    && slot < SLOTS
                    && length <= SLOT_BYTES
                    && width > 0
                    && height > 0
                {
                    preview.last_frame = frame;
                    let data = preview.map[slot * SLOT_BYTES..slot * SLOT_BYTES + length].to_vec();
                    let mut image = Image::new_target_texture(
                        width,
                        height,
                        bevy::render::render_resource::TextureFormat::Bgra8UnormSrgb,
                        None,
                    );
                    image.data = Some(data);
                    if let Some(handle) = &preview.image {
                        if let Some(mut target) = images.get_mut(handle) {
                            *target = image;
                        }
                    } else {
                        let handle = images.add(image);
                        state.game_texture =
                            Some(textures.add_image(EguiTextureHandle::Strong(handle.clone())));
                        *registered = Some(handle.clone());
                        preview.image = Some(handle);
                    }
                    state.preview_aim_ray = Some(InputRay { origin, direction });
                    preview.status = status;
                    preview.delivered += 1;
                    if !preview.ready {
                        preview.ready = true;
                        if let Some(session) = &mut state.session {
                            session.paused = preview.restore_pause;
                        }
                        state.log("Renderizador de Game pronto dentro do editor.");
                    }
                }
                let _ = preview.sender.send(Request::Release(slot));
            }
        }
    }
    if !preview.pending && preview.error.is_none() {
        let scene = state.active_scene();
        let edit = SceneEdit::between(state.sequence, &preview.before, scene);
        let snapshot = state.live.as_ref();
        let width = ((state.viewport.width() * window.scale_factor()).max(64.) as u32).min(3840);
        let height = ((state.viewport.height() * window.scale_factor()).max(64.) as u32).min(2160);
        let message = Request::Update {
            edit,
            poses: snapshot
                .map(|s| s.previous_poses.clone())
                .unwrap_or_default(),
            animation: snapshot
                .map(|s| s.animation_playback.clone())
                .unwrap_or_default(),
            alpha: state.render_alpha(),
            metrics: snapshot.map(|s| s.metrics.clone()).unwrap_or_default(),
            paused: state.session.as_ref().is_some_and(|s| s.paused),
            visible: state.game_view,
            yaw: state.game_yaw,
            pitch: state.game_pitch,
            third: state.third_person,
            width,
            height,
            settings: state.settings.current.clone(),
        };
        if preview.sender.send(message).is_ok() {
            preview.requested_size = (width, height);
            preview.before = scene.clone();
            preview.pending = true;
        }
    }
    state.preview = Some(preview);
}
#[derive(Resource)]
struct Worker {
    requests: Mutex<mpsc::Receiver<Request>>,
    replies: mpsc::Sender<Reply>,
    map: Mutex<MmapMut>,
    free: Mutex<Vec<usize>>,
    target: Option<Handle<Image>>,
    visible: bool,
    width: u32,
    height: u32,
    in_flight: Arc<AtomicUsize>,
    next_frame: AtomicUsize,
}
fn worker_connect() -> Result<Worker, String> {
    let args = std::env::args().collect::<Vec<_>>();
    let value = |name: &str| {
        args.windows(2)
            .find(|p| p[0] == name)
            .map(|p| p[1].clone())
            .ok_or_else(|| format!("Argumento ausente: {name}"))
    };
    let mut stream = TcpStream::connect(value("--render-worker")?).map_err(|e| e.to_string())?;
    stream.set_nodelay(true).map_err(|e| e.to_string())?;
    send(&mut stream, &Request::Hello(value("--render-token")?))?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .open(value("--frame-map")?)
        .map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() != (SLOT_BYTES * SLOTS) as u64 {
        return Err("Buffer de quadros inválido".into());
    }
    let map = unsafe { MmapOptions::new().map_mut(&file) }.map_err(|e| e.to_string())?;
    let (requests, inbox) = mpsc::channel();
    let (replies, outbox) = mpsc::channel();
    let mut writer = stream.try_clone().map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        while let Ok(reply) = outbox.recv() {
            if send(&mut writer, &reply).is_err() {
                break;
            }
        }
    });
    std::thread::spawn(move || {
        while let Ok(request) = receive::<Request>(&mut stream) {
            if requests.send(request).is_err() {
                return;
            }
        }
        let _ = requests.send(Request::Shutdown);
    });
    Ok(Worker {
        requests: Mutex::new(inbox),
        replies,
        map: Mutex::new(map),
        free: Mutex::new((0..SLOTS).collect()),
        target: None,
        visible: true,
        width: 1280,
        height: 720,
        in_flight: Arc::new(AtomicUsize::new(0)),
        next_frame: AtomicUsize::new(1),
    })
}
fn worker_update(
    mut commands: Commands,
    mut worker: ResMut<Worker>,
    mut state: ResMut<EditorState>,
    mut images: ResMut<Assets<Image>>,
    mut cameras: Query<(Entity, &mut Camera), With<SceneCamera>>,
    mut exit: MessageWriter<AppExit>,
    mut previous_frame: Local<Option<Instant>>,
) {
    let now = Instant::now();
    if let Some(previous) = previous_frame.replace(now) {
        state.cpu_ms = now.duration_since(previous).as_secs_f32() * 1000.;
        let interval = state.cpu_ms;
        state.frame_times.push_back(interval);
        if state.frame_times.len() > 120 {
            state.frame_times.pop_front();
        }
    }
    let requests = worker
        .requests
        .lock()
        .unwrap()
        .try_iter()
        .collect::<Vec<_>>();
    for request in requests {
        match request {
            Request::Shutdown => {
                exit.write(AppExit::Success);
            }
            Request::Release(slot) if slot < SLOTS => {
                let mut free = worker.free.lock().unwrap();
                if !free.contains(&slot) {
                    free.push(slot);
                }
            }
            Request::Update {
                edit,
                poses,
                animation,
                alpha,
                metrics,
                paused,
                visible,
                yaw,
                pitch,
                third,
                width,
                height,
                settings,
            } => {
                if state.live.is_none() {
                    state.live = Some(Snapshot::initial(state.scene.clone()));
                }
                let live = state.live.as_mut().unwrap();
                if let Err(error) = edit.apply(&mut live.scene) {
                    let _ = worker.replies.send(Reply::Error(error));
                    continue;
                }
                live.previous_poses = poses;
                live.animation_playback = animation;
                live.interpolation_alpha = alpha;
                live.metrics = metrics;
                live.paused = paused;
                worker.visible = visible;
                state.game_view = visible;
                state.game_yaw = yaw;
                state.game_pitch = pitch;
                state.third_person = third;
                state.settings.current = settings;
                state.settings.current.graphics.frame_generation =
                    tdark_core::graphics::Reconstruction::Off;
                if width > 0
                    && height > 0
                    && width as usize * height as usize * 4 <= SLOT_BYTES
                    && (width != worker.width || height != worker.height || worker.target.is_none())
                {
                    worker.width = width;
                    worker.height = height;
                    let mut image = Image::new_target_texture(
                        width,
                        height,
                        bevy::render::render_resource::TextureFormat::Bgra8UnormSrgb,
                        None,
                    );
                    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
                    let handle = images.add(image);
                    worker.target = Some(handle.clone());
                    for (camera, _) in &mut cameras {
                        commands
                            .entity(camera)
                            .insert(RenderTarget::Image(handle.clone().into()));
                    }
                }
                let _ = worker.replies.send(Reply::Applied);
            }
            _ => {}
        }
    }
    let can_render = worker.visible
        && worker.target.is_some()
        && worker.in_flight.load(Ordering::Relaxed) < SLOTS
        && !worker.free.lock().unwrap().is_empty();
    for (_, mut camera) in &mut cameras {
        camera.is_active = can_render;
    }
}
fn worker_capture(
    mut commands: Commands,
    worker: Res<Worker>,
    status: Res<GraphicsStatus>,
    cameras: Query<(&Camera, &GlobalTransform), With<SceneCamera>>,
) {
    if worker.in_flight.load(Ordering::Relaxed) >= SLOTS || worker.free.lock().unwrap().is_empty() {
        return;
    }
    let Some(target) = &worker.target else {
        return;
    };
    let Ok((camera, transform)) = cameras.single() else {
        return;
    };
    if !camera.is_active {
        return;
    }
    let frame = worker.next_frame.fetch_add(1, Ordering::Relaxed) as u64;
    let width = worker.width;
    let height = worker.height;
    let origin = transform.translation();
    let direction = *transform.forward();
    let status = status.clone();
    let in_flight = worker.in_flight.clone();
    let done = AtomicBool::new(false);
    in_flight.fetch_add(1, Ordering::Relaxed);
    commands.spawn(Readback::texture(target.clone())).observe(
        move |event: On<ReadbackComplete>, worker: Res<Worker>, mut commands: Commands| {
            if done.swap(true, Ordering::Relaxed) {
                return;
            }
            in_flight.fetch_sub(1, Ordering::Relaxed);
            commands.entity(event.entity).despawn();
            let Some(slot) = worker.free.lock().unwrap().pop() else {
                return;
            };
            let row = width as usize * 4;
            let padded = row.div_ceil(256) * 256;
            let stride = if event.data.len() >= padded * height as usize {
                padded
            } else {
                row
            };
            if event.data.len() < stride * height as usize {
                worker.free.lock().unwrap().push(slot);
                return;
            }
            {
                let mut map = worker.map.lock().unwrap();
                for y in 0..height as usize {
                    map[slot * SLOT_BYTES + y * row..slot * SLOT_BYTES + (y + 1) * row]
                        .copy_from_slice(&event.data[y * stride..y * stride + row]);
                }
            }
            let _ = worker.replies.send(Reply::Frame {
                frame,
                slot,
                width,
                height,
                origin,
                direction,
                status: status.clone(),
            });
        },
    );
}
pub fn install(app: &mut App, is_worker: bool) {
    if is_worker {
        match worker_connect() {
            Ok(worker) => {
                app.insert_resource(worker)
                    .insert_resource(bevy::winit::WinitSettings {
                        focused_mode: bevy::winit::UpdateMode::reactive_low_power(
                            std::time::Duration::from_secs_f64(1. / 120.),
                        ),
                        unfocused_mode: bevy::winit::UpdateMode::reactive_low_power(
                            std::time::Duration::from_secs_f64(1. / 120.),
                        ),
                    })
                    .add_systems(
                        Update,
                        worker_update
                            .after(crate::view::update)
                            .before(crate::view::sync_scene),
                    )
                    .add_systems(
                        PostUpdate,
                        worker_capture.after(bevy::transform::TransformSystems::Propagate),
                    );
            }
            Err(error) => {
                eprintln!("Renderizador: {error}");
                std::process::exit(1);
            }
        }
    } else {
        app.add_systems(Update, editor_frames.after(crate::view::update));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_preview_keeps_its_camera_and_does_not_launch_an_editor_worker() {
        let mut state = EditorState::new(true);
        state.launcher = false;
        state.game_view = true;
        state.editor_backend = "Vulkan".into();
        state.settings.current.graphics.backend = GraphicsBackend::Vulkan;
        state.session = Some(crate::state::PlaySession {
            runtime: crate::game_module::EmbeddedRuntime::Builtin(Box::new(
                tdark_core::simulation::Simulation::new(state.scene.clone()),
            )),
            paused: false,
            last_tick: 0,
            last_sample: 0,
            received: Instant::now(),
        });
        let mut app = App::new();
        app.insert_resource(state)
            .init_resource::<crate::diagnostics::CpuTimings>()
            .init_resource::<Assets<Image>>()
            .init_resource::<EguiUserTextures>()
            .add_systems(Update, editor_frames);
        app.world_mut()
            .spawn((Window::default(), bevy::window::PrimaryWindow));
        let camera = app.world_mut().spawn((SceneCamera, Camera::default())).id();
        app.update();
        let state = app.world().resource::<EditorState>();
        assert!(state.game_backend_requested.is_none());
        assert!(state.preview.is_none());
        assert!(app.world().get::<Camera>(camera).unwrap().is_active);
    }
}
