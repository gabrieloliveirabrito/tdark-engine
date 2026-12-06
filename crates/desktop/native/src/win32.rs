use serde_json::json;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use tdark_engine::automation::Bridge;
use tdark_engine::core::{
    math::{Vec3, camera},
    scene::{Primitive, Project, Scene, SceneEntity},
};
use tdark_engine::renderer::{
    PreparedScene,
    pbr::{Frame, RasterRenderer},
    scene::RenderScene,
};
use windows::{
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};

struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
struct NativeUi {
    hierarchy: HWND,
    inspector: HWND,
    status: HWND,
}
unsafe fn layout_ui(ui: &NativeUi, width: i32, height: i32) {
    let width = width.max(1);
    let height = height.max(1);
    let left = 280.min(width / 3);
    let right = 320.min(width / 3);
    let status_height = 32.min(height / 3);
    let panel_height = (height - status_height).max(1);
    let viewport_width = (width - left - right).max(1);
    unsafe {
        let _ = MoveWindow(ui.hierarchy, 0, 0, left, panel_height, true);
        let _ = MoveWindow(
            ui.inspector,
            left + viewport_width,
            0,
            right,
            panel_height,
            true,
        );
        let _ = MoveWindow(ui.status, 0, panel_height, width, status_height, true);
    }
}
unsafe extern "system" fn procedure(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_SIZE {
        let ui = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const NativeUi;
        if !ui.is_null() {
            let width = (lparam.0 as u32 & 0xffff) as i32;
            let height = ((lparam.0 as u32 >> 16) & 0xffff) as i32;
            unsafe { layout_ui(&*ui, width, height) };
        }
    }
    if message == WM_CLOSE {
        unsafe {
            PostQuitMessage(0);
        }
        return LRESULT(0);
    }
    if message == WM_NCDESTROY {
        let ui = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *mut NativeUi;
        if !ui.is_null() {
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            drop(unsafe { Box::from_raw(ui) });
        }
    }
    unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
}
fn utf16(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().collect::<Vec<_>>();
    let argument = |name: &str| args.windows(2).find(|p| p[0] == name).map(|p| p[1].clone());
    let project = argument("--project")
        .map(PathBuf::from)
        .unwrap_or(std::env::current_dir()?);
    let scene = if let Some(path) = argument("--scene") {
        tdark_engine::core::io::load_scene(&PathBuf::from(path))?
    } else {
        let mut scene = Scene::new(&Project::default());
        scene.name = "Validação nativa de apresentação".into();
        scene.entities.clear();
        let mut cube = SceneEntity::primitive(Primitive::Cube, Vec3::new(-1.5, 1., 0.));
        cube.mesh.as_mut().unwrap().color = [0.9, 0.16, 0.06];
        let mut sphere = SceneEntity::primitive(Primitive::Sphere, Vec3::new(1.5, 1., 0.));
        sphere.mesh.as_mut().unwrap().color = [0.08, 0.2, 0.9];
        scene.entities.extend([cube, sphere]);
        scene
    };
    // Validate unsupported content before opening a window. No silent fallback.
    let extracted = RenderScene::extract(&scene, None, 1.)?;
    let instance = unsafe { GetModuleHandleW(None)? };
    let instance = HINSTANCE(instance.0);
    let class = WNDCLASSW {
        lpfnWndProc: Some(procedure),
        hInstance: instance,
        lpszClassName: w!("TDarkNativeVulkan"),
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW)? },
        ..Default::default()
    };
    if unsafe { RegisterClassW(&class) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let window = Window(unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class.lpszClassName,
            w!("TDark · Vulkan nativo · inicializando"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1280,
            800,
            None,
            None,
            Some(instance),
            None,
        )?
    });
    let create_panel = |title: PCWSTR| -> Result<HWND, Box<dyn std::error::Error>> {
        Ok(unsafe {
            CreateWindowExW(
                WS_EX_CLIENTEDGE,
                w!("STATIC"),
                title,
                WS_CHILD | WS_VISIBLE | WS_BORDER,
                0,
                0,
                1,
                1,
                Some(window.0),
                None,
                Some(instance),
                None,
            )?
        })
    };
    let ui = Box::into_raw(Box::new(NativeUi {
        hierarchy: create_panel(w!("HIERARQUIA\r\ncarregando..."))?,
        inspector: create_panel(w!("INSPECTOR\r\nNenhuma entidade selecionada"))?,
        status: create_panel(w!("CONSOLE / STATUS\r\nInicializando Vulkan..."))?,
    }));
    unsafe {
        SetWindowLongPtrW(window.0, GWLP_USERDATA, ui as isize);
        layout_ui(&*ui, 1280, 800);
    }
    // Window outlives every Vulkan resource, including error paths.
    let (device, mut surface) = unsafe {
        tdark_engine::rhi::Device::vulkan_window(window.0.0 as isize, instance.0 as isize)?
    };
    let prepared = PreparedScene::upload(&device, &extracted)?;
    let renderer = RasterRenderer::new(&device)?;
    let bridge = if args.iter().any(|a| a == "--mcp") {
        Some(Bridge::listen(&project, false)?)
    } else {
        None
    };
    let seconds = argument("--seconds")
        .map(|v| v.parse::<f64>())
        .transpose()?;
    let report = argument("--report").map(PathBuf::from);
    let started = Instant::now();
    let mut previous = started;
    let mut title_update = started;
    let mut orbit = 0.65f32;
    let mut distance = 16f32;
    let mut target = None;
    let mut size = [0, 0];
    let mut target_rebuilds = 0;
    let mut intervals = std::collections::VecDeque::new();
    let mut message = MSG::default();
    unsafe {
        let _ = ShowWindow(window.0, SW_SHOWMAXIMIZED);
    }
    let mut last_ms = 0.;
    'main: loop {
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() } {
            if message.message == WM_QUIT {
                break 'main;
            }
            if message.message == WM_MOUSEWHEEL {
                distance =
                    (distance - ((message.wParam.0 >> 16) as i16) as f32 / 120.).clamp(2., 100.);
            }
            unsafe {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        if seconds.is_some_and(|s| started.elapsed().as_secs_f64() >= s) {
            break;
        }
        let now = Instant::now();
        let dt = now.duration_since(previous).as_secs_f32();
        previous = now;
        last_ms = dt as f64 * 1000.;
        if unsafe { GetForegroundWindow() } == window.0 {
            let down = |key| unsafe { GetAsyncKeyState(key) < 0 };
            if down(0x1B) {
                break;
            }
            orbit += (i32::from(down(0x27)) - i32::from(down(0x25))) as f32 * dt;
            distance = (distance
                + (i32::from(down(0x28)) - i32::from(down(0x26))) as f32 * dt * 5.)
                .clamp(2., 100.);
        }
        if let Some(bridge) = &bridge {
            for _ in 0..4 {
                let Some(request) = bridge.next() else {
                    break;
                };
                let result = match request.tool.as_str() {
                    "engine_status" => Ok(json!({"pid":std::process::id(),"host":"native-presentation","renderer":"Vulkan/Ash","bevy":false,"scene":scene.name,"entities":scene.entities.len(),"frame_interval_ms":last_ms,"presented":surface.presented(),"swapchain_recreations":surface.recreations(),"target_rebuilds":target_rebuilds,"geometry_uploads":1,"pipeline_builds":1,"gpu_bytes":device.memory_stats().allocated_bytes,"writable":false,"limitations":["primitivas e terreno sem materiais","sem Inspector, docking ou animação"]})),
                    "console_tail" => Ok(json!({"messages":[]})),
                    "scene_entities" => {
                        let offset = request.arguments.get("offset").and_then(|n|n.as_u64()).unwrap_or(0) as usize;
                        let limit = request.arguments.get("limit").and_then(|n|n.as_u64()).unwrap_or(40).clamp(1,100) as usize;
                        Ok(json!({"total":scene.entities.len(),"entities":scene.entities.iter().skip(offset).take(limit).map(|e|json!({"id":e.id,"name":e.name,"parent":e.parent})).collect::<Vec<_>>()}))
                    }
                    "scene_entity" => scene.entity(request.arguments["id"].as_u64().unwrap_or(u64::MAX)).map(|e|json!({"entity":{"id":e.id,"name":e.name,"parent":e.parent,"transform":e.transform,"mesh":e.mesh,"body":e.body}})).ok_or_else(||"Entidade não encontrada".into()),
                    _ => Err("Ferramenta indisponível".into()),
                };
                request.respond(result);
            }
        }
        let mut rect = RECT::default();
        unsafe {
            GetClientRect(window.0, &mut rect)?;
        }
        let requested = [
            (rect.right - rect.left).max(0) as u32,
            (rect.bottom - rect.top).max(0) as u32,
        ];
        if requested.contains(&0) {
            std::thread::sleep(Duration::from_millis(20));
            continue;
        }
        let render_size = [requested[0].min(4096), requested[1].min(4096)];
        if size != render_size {
            target = Some(device.create_target(render_size[0], render_size[1])?);
            size = render_size;
            target_rebuilds += 1;
        }
        let eye = Vec3::new(
            orbit.sin() * distance,
            distance * 0.45,
            orbit.cos() * distance,
        );
        let frame = Frame {
            view_projection: camera::rh::proj::directx::perspective(
                60f32.to_radians(),
                size[0] as f32 / size[1] as f32,
                0.05,
                500.,
            ) * camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Y),
            camera: eye,
            light_direction: Vec3::new(-0.5, -1., -0.3),
            light_intensity: 4.,
            ambient: 0.15,
            exposure: 1.,
        };
        renderer.draw(&device, target.as_ref().unwrap(), &prepared, &frame)?;
        surface.present(target.as_ref().unwrap(), requested[0], requested[1])?;
        intervals.push_back(last_ms);
        if intervals.len() > 120 {
            intervals.pop_front();
        }
        if title_update.elapsed() > Duration::from_millis(500) {
            let ms = intervals.iter().sum::<f64>() / intervals.len() as f64;
            let hierarchy = format!(
                "HIERARQUIA\r\n{}\r\n{}",
                scene.name,
                scene
                    .entities
                    .iter()
                    .take(28)
                    .map(|entity| format!("{}  {}", entity.id, entity.name))
                    .collect::<Vec<_>>()
                    .join("\r\n")
            );
            let inspector = format!(
                "INSPECTOR\r\nCena: {}\r\nEntidades: {}\r\n\r\nRenderer\r\nVulkan/Ash\r\nBevy: nao\r\n\r\nEdicao autoral: somente leitura",
                scene.name,
                scene.entities.len()
            );
            let status = format!(
                "CONSOLE / STATUS\r\nGPU: {}\r\nFrame: {:.1} ms ({:.1} FPS)\r\nApresentados: {}  Recriacoes: {}",
                device.adapter().name,
                ms,
                1000. / ms.max(0.01),
                surface.presented(),
                surface.recreations()
            );
            let hierarchy = utf16(&hierarchy);
            let inspector = utf16(&inspector);
            let status = utf16(&status);
            unsafe {
                let _ = SetWindowTextW((*ui).hierarchy, PCWSTR(hierarchy.as_ptr()));
                let _ = SetWindowTextW((*ui).inspector, PCWSTR(inspector.as_ptr()));
                let _ = SetWindowTextW((*ui).status, PCWSTR(status.as_ptr()));
            }
            let title = utf16(&format!(
                "TDark · Vulkan/Ash nativo · {} · {:.1} FPS · {} · setas/roda: câmera · experimental",
                scene.name,
                1000. / ms,
                device.adapter().name
            ));
            unsafe {
                SetWindowTextW(window.0, PCWSTR(title.as_ptr()))?;
            }
            title_update = Instant::now();
        }
    }
    if let Some(report) = report {
        tdark_engine::core::io::atomic_write(
            &report,
            &json!({"renderer":"Vulkan/Ash","editor":true,"bevy":false,"presented":surface.presented(),"swapchain_recreations":surface.recreations(),"target_rebuilds":target_rebuilds,"geometry_uploads":1,"pipeline_builds":1,"last_frame_interval_ms":last_ms,"gpu":device.adapter().name,"draws":prepared.draws.len(),"gpu_bytes":device.memory_stats().allocated_bytes}),
        )?;
    }
    drop(bridge);
    drop(target);
    drop(renderer);
    drop(prepared);
    drop(surface);
    drop(device);
    drop(window);
    Ok(())
}
