mod animation;
mod asset_browser;
mod dock;
mod environment;
mod game_module;
mod graphics;
mod headless;
pub mod importer;
mod projects;
mod render_probe;
mod rig;
mod state;
mod ui;
mod view;
use bevy::{
    asset::AssetPlugin,
    prelude::*,
    render::{
        RenderPlugin,
        settings::{Backends, RenderCreation, WgpuSettings},
    },
};
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};
use state::EditorState;

pub fn run(runtime: bool) {
    run_with_game(runtime, tdark_core::game::empty_game);
}
pub fn run_game(game: tdark_core::game::GameFactory) {
    run_with_game(true, game);
}
fn run_with_game(runtime: bool, game: tdark_core::game::GameFactory) {
    let args = std::env::args().collect::<Vec<_>>();
    if let Some(a) = args.windows(2).find(|a| a[0] == "--headless-session") {
        if let Err(e) = headless::run(std::path::Path::new(&a[1]), game) {
            eprintln!("Runtime: {e}");
            std::process::exit(1);
        }
        return;
    }
    let mut state = EditorState::new(runtime);
    if let Some(player) = state
        .scene
        .entities
        .iter()
        .find(|e| e.player_input.is_some())
    {
        state.game_yaw = player.transform.rotation.y.to_radians();
        state.game_pitch = -player.transform.rotation.x.to_radians();
    }
    if let Some(sim) = &mut state.simulation {
        sim.set_game(game());
    }
    let assets = asset_browser::root(&state.project_dir);
    let assets = std::fs::canonicalize(&assets).unwrap_or(assets);
    let title = format!(
        "TDark {} v0.1.0 | {} | Inicializando GPU e capacidades",
        if runtime { "Runtime" } else { "Editor" },
        std::env::consts::OS
    );
    let mut app = App::new();
    #[cfg(all(feature = "dlss-rr", any(target_os = "windows", target_os = "linux")))]
    app.insert_resource(bevy::anti_alias::dlss::DlssProjectId(
        bevy::asset::uuid::Uuid::from_u128(0x721a60e3d8f74b4dafb0738ab69dc6d1),
    ));
    use tdark_core::graphics::GraphicsBackend;
    let backend = args
        .windows(2)
        .find(|a| a[0] == "--backend")
        .map(|a| match a[1].as_str() {
            "dx12" => GraphicsBackend::DirectX12,
            "metal" => GraphicsBackend::Metal,
            "vulkan" => GraphicsBackend::Vulkan,
            _ => GraphicsBackend::Auto,
        })
        .unwrap_or(state.settings.current.graphics.backend);
    let backends = match backend {
        GraphicsBackend::DirectX12 => Backends::DX12,
        GraphicsBackend::Metal => Backends::METAL,
        GraphicsBackend::Vulkan => Backends::VULKAN,
        GraphicsBackend::Auto => {
            if cfg!(target_os = "macos") {
                Backends::METAL
            } else {
                Backends::VULKAN
            }
        }
    };
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    {
        let mut settings =
            bevy_framegen::FrameGenSettings::with_dlss("721a60e3-d8f7-4b4d-afb0-738ab69dc6d1");
        // NGX has process-wide lifetime. Use one owner per backend: Bevy's
        // SR/RR integration on Vulkan, FrameGen's DLSS integration on DX12.
        #[cfg(feature = "dlss-rr")]
        if backend != GraphicsBackend::DirectX12 {
            settings.dlss = None;
        }
        if let Some(dlss) = &mut settings.dlss {
            let libraries = if cfg!(windows) {
                "lib/Windows_x86_64/rel"
            } else {
                "lib/Linux_x86_64/rel"
            };
            if let Some(sdk) = std::env::var_os("DLSS_SDK") {
                dlss.library_paths
                    .push(std::path::PathBuf::from(sdk).join(libraries));
            }
            if let Ok(executable) = std::env::current_exe() {
                for parent in executable.ancestors().skip(1) {
                    let path = parent.join("dlss-sdk/v310.9.16").join(libraries);
                    if path.is_dir() {
                        dlss.library_paths.push(path);
                    }
                }
            }
        }
        app.add_plugins(bevy_framegen::FrameGenPlugin::new(settings));
    }
    app.insert_resource(state)
        .init_resource::<view::RenderCache>()
        .init_resource::<graphics::GraphicsStatus>()
        .init_resource::<graphics::AppliedGraphics>()
        .init_resource::<render_probe::ReflectionProbe>()
        .insert_resource(ClearColor(Color::srgb(0.28, 0.39, 0.53)))
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title,
                        resolution: (1440, 900).into(),
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: assets.to_string_lossy().to_string(),
                    ..default()
                })
                .set(RenderPlugin {
                    render_creation: RenderCreation::Automatic(Box::new(WgpuSettings {
                        backends: Some(backends),
                        ..default()
                    })),
                    ..default()
                }),
        )
        .add_plugins(bevy::solari::SolariPlugins)
        .add_plugins(bevy::solari::pathtracer::PathtracingPlugin)
        .add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin)
        .add_plugins(bevy::post_process::auto_exposure::AutoExposurePlugin)
        .insert_resource(bevy::pbr::DefaultOpaqueRendererMethod::forward())
        .add_plugins(EguiPlugin::default())
        .add_systems(Startup, view::setup)
        .add_systems(EguiPrimaryContextPass, view::interface)
        .add_systems(
            Update,
            (
                view::update,
                view::sync_scene,
                view::camera,
                view::apply_asset_drop,
                environment::update_sky_light,
                graphics::prepare_raytracing_meshes,
                graphics::apply,
                environment::update_auto_exposure,
                render_probe::capture_reflections,
                view::gizmos,
                view::animation_pause,
                view::audio_mixer,
                rig::apply_pose,
            )
                .chain(),
        );
    graphics::configure_diagnostics(&mut app);
    app.run();
}
