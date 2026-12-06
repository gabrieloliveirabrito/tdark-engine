mod animation;
mod asset_browser;
mod camera_anchor;
mod diagnostics;
mod dock;
mod environment;
mod foliage;
mod foliage_uniform;
mod fracture_tools;
mod game_module;
mod graphics;
mod headless;
pub mod importer;
mod mcp;
mod model_health;
mod native_panels;
mod preview;
mod projects;
mod reflections;
mod render_probe;
mod rig;
mod selection;
mod skinning;
mod sockets;
mod soil;
mod state;
mod surface_import;
mod terrain_tools;
mod thumbnails;
mod ui;
mod vegetation_review;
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
    let preview = args.iter().any(|arg| arg == "--game-preview");
    let render_worker = args.iter().any(|arg| arg == "--render-worker");
    let runtime = runtime || preview || render_worker;
    if let Some(a) = args.windows(2).find(|a| a[0] == "--headless-session") {
        if let Err(e) = headless::run(std::path::Path::new(&a[1]), game) {
            eprintln!("Runtime: {e}");
            std::process::exit(1);
        }
        return;
    }
    let mut state = EditorState::new(runtime);
    if render_worker {
        state.simulation = None;
        state.launcher = false;
        state.game_view = true;
    }
    if preview {
        if state.project.code_manifest.is_some() {
            let module = args
                .windows(2)
                .find(|pair| pair[0] == "--game-module")
                .ok_or_else(|| "Prévia sem módulo de scripts pronto".to_owned())
                .and_then(|pair| {
                    game_module::GameModule::load(
                        std::path::Path::new(&pair[1]),
                        &state.project_dir,
                    )
                });
            match module {
                Ok(module) => state.game_module = Some(module),
                Err(error) => {
                    eprintln!("Prévia: {error}");
                    std::process::exit(1);
                }
            }
        }
        state.start();
        state.simulation = None;
        if state.session.is_none() {
            eprintln!("Não foi possível iniciar a simulação da prévia");
            std::process::exit(1);
        }
    }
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
    let mut primary_window = Window {
        title,
        resolution: (1440, 900).into(),
        ..default()
    };
    if render_worker {
        primary_window.visible = false;
    }
    if !runtime {
        primary_window.set_maximized(true);
    }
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
        .unwrap_or_else(|| {
            if runtime {
                state.settings.current.graphics.backend
            } else if cfg!(target_os = "macos") {
                GraphicsBackend::Metal
            } else {
                GraphicsBackend::Vulkan
            }
        });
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
    // Resolve relative to the executable, not to whichever directory launched it.
    let mut wgpu_settings = WgpuSettings {
        backends: Some(backends),
        ..default()
    };
    // DXC's DEBUG flag also requests -Od, which made the offscreen DX12 renderer
    // over an order of magnitude slower. Keep API validation; opt into shader
    // symbols/unoptimized shaders explicitly when debugging GPU code.
    let shader_debug = args.iter().any(|arg| arg == "--graphics-debug")
        || std::env::var("WGPU_DEBUG").is_ok_and(|value| value != "0" && value != "false");
    if !shader_debug {
        wgpu_settings
            .instance_flags
            .remove(bevy::render::settings::InstanceFlags::DEBUG);
    }
    #[cfg(windows)]
    if let Some(dxc) = std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(|parent| parent.join("dxcompiler.dll")))
        .filter(|path| path.is_file())
    {
        wgpu_settings.dx12_shader_compiler = bevy::render::settings::Dx12Compiler::DynamicDxc {
            dxc_path: dxc.to_string_lossy().into_owned(),
        };
    }
    wgpu_settings.features |= bevy::render::render_resource::WgpuFeatures::POLYGON_MODE_LINE
        | bevy::render::render_resource::WgpuFeatures::IMMEDIATES;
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
        .init_resource::<graphics::TemporalHistory>()
        .init_resource::<render_probe::ReflectionProbe>()
        .init_resource::<render_probe::EditorReview>()
        .init_resource::<render_probe::FpsReview>()
        .insert_resource(ClearColor(Color::srgb(0.28, 0.39, 0.53)))
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(primary_window),
                    exit_condition: bevy::window::ExitCondition::OnPrimaryClosed,
                    ..default()
                })
                .set(AssetPlugin {
                    file_path: assets.to_string_lossy().to_string(),
                    watch_for_changes_override: Some(!runtime),
                    ..default()
                })
                .set(RenderPlugin {
                    render_creation: RenderCreation::Automatic(Box::new(wgpu_settings)),
                    ..default()
                }),
        )
        .add_plugins(bevy::solari::SolariPlugins)
        .add_plugins(bevy::solari::pathtracer::PathtracingPlugin)
        .add_plugins(bevy::render::diagnostic::RenderDiagnosticsPlugin)
        .add_plugins(bevy::post_process::auto_exposure::AutoExposurePlugin)
        .insert_resource(bevy::pbr::DefaultOpaqueRendererMethod::deferred())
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
                render_probe::capture_editor_review,
                render_probe::capture_fps,
                view::gizmos,
                view::animation_pause,
                view::audio_mixer,
                rig::apply_pose,
            )
                .chain(),
        );
    app.add_systems(
        Update,
        graphics::track_temporal_history.after(graphics::apply),
    );
    app.add_systems(Update, projects::report_asset_errors);
    app.add_systems(
        PostUpdate,
        sockets::update
            .after(bevy::app::AnimationSystems)
            .before(bevy::transform::TransformSystems::Propagate),
    );
    app.add_systems(
        PostUpdate,
        skinning::update.after(bevy::transform::TransformSystems::Propagate),
    );
    graphics::configure_diagnostics(&mut app);
    mcp::install(&mut app);
    diagnostics::install(&mut app);
    selection::install(&mut app);
    if !runtime {
        model_health::install(&mut app);
        fracture_tools::install(&mut app);
    }
    foliage::install(&mut app);
    surface_import::install(&mut app);
    vegetation_review::install(&mut app);
    soil::install(&mut app);
    reflections::install(&mut app);
    preview::install(&mut app, render_worker);
    app.add_systems(
        Update,
        (
            terrain_tools::input.before(view::update),
            terrain_tools::gizmos,
        ),
    );
    native_panels::install(&mut app);
    app.run();
}
