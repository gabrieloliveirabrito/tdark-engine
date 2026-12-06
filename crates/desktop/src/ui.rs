use crate::state::EditorState;
use bevy_egui::egui::{self, Color32, RichText};
use tdark_core::{
    SceneType, io,
    scene::{BodyKind, Perspective, Primitive, SceneEntity},
};

const GREEN: Color32 = Color32::from_rgb(132, 213, 166);

pub(crate) fn fps_corner(state: &EditorState, ctx: &egui::Context) {
    let mut elapsed_ms = 0.;
    let mut frames = 0;
    for interval in state.frame_times.iter().rev() {
        elapsed_ms += interval;
        frames += 1;
        if elapsed_ms >= 1000. {
            break;
        }
    }
    let text = if frames > 0 {
        format!("{:.0} FPS · editor", frames as f32 * 1000. / elapsed_ms)
    } else {
        "FPS · aguardando medição".into()
    };
    egui::Area::new(egui::Id::new("editor-fps"))
        .anchor(egui::Align2::RIGHT_BOTTOM, [-8., -30.])
        .order(egui::Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(Color32::from_black_alpha(210))
                .corner_radius(4.)
                .inner_margin(6.)
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(text).monospace().color(GREEN))
                            .wrap_mode(egui::TextWrapMode::Extend),
                    );
                });
        });
}

pub fn theme(ctx: &mut egui::Context) {
    let mut style = (*ctx.global_style()).clone();
    style.visuals = egui::Visuals::dark();
    style.visuals.panel_fill = Color32::from_rgb(26, 29, 33);
    style.visuals.window_fill = Color32::from_rgb(31, 35, 40);
    style.visuals.extreme_bg_color = Color32::from_rgb(19, 22, 26);
    style.visuals.faint_bg_color = Color32::from_rgb(35, 39, 44);
    style.visuals.selection.bg_fill = Color32::from_rgb(48, 77, 64);
    style.visuals.selection.stroke.color = GREEN;
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(56, 96, 74);
    style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(47, 57, 54);
    style.spacing.item_spacing = egui::vec2(8., 7.);
    style.spacing.button_padding = egui::vec2(10., 5.);
    style
        .text_styles
        .insert(egui::TextStyle::Body, egui::FontId::proportional(13.));
    style
        .text_styles
        .insert(egui::TextStyle::Button, egui::FontId::proportional(13.));
    ctx.set_global_style(style);
}
fn section(ui: &mut egui::Ui, name: &str) {
    ui.add_space(12.);
    ui.separator();
    ui.add_space(5.);
    ui.label(
        RichText::new(name)
            .size(11.)
            .color(Color32::from_gray(156))
            .strong(),
    );
    ui.add_space(3.);
}
fn vector(ui: &mut egui::Ui, label: &str, v: &mut tdark_core::scene::Transform, field: usize) {
    let value = match field {
        0 => &mut v.position,
        1 => &mut v.rotation,
        _ => &mut v.scale,
    };
    ui.push_id((label, field), |ui| {
        ui.label(label);
        let width = ((ui.available_width() - 12.) / 3.).max(40.);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            for (name, color, x) in [
                ("X", Color32::from_rgb(223, 127, 124), &mut value.x),
                ("Y", Color32::from_rgb(132, 213, 166), &mut value.y),
                ("Z", Color32::from_rgb(125, 169, 225), &mut value.z),
            ] {
                egui::Frame::new()
                    .fill(ui.visuals().extreme_bg_color)
                    .corner_radius(3.)
                    .show(ui, |ui| {
                        ui.set_width(width - 8.);
                        ui.horizontal(|ui| {
                            ui.colored_label(color, name);
                            ui.add_sized(
                                [width - 25., 22.],
                                egui::DragValue::new(x).speed(0.05).max_decimals(2),
                            );
                        });
                    });
            }
        });
    });
    if field == 2 {
        *value = value.max(bevy::prelude::Vec3::splat(0.01));
    }
}
fn inspect_json(ui: &mut egui::Ui, key: &str, value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Bool(b) => {
            ui.checkbox(b, key);
        }
        serde_json::Value::Number(n) => {
            let mut v = n.as_f64().unwrap_or(0.);
            ui.horizontal(|ui| {
                ui.label(key);
                if ui.add(egui::DragValue::new(&mut v).speed(0.05)).changed() {
                    if n.is_u64() {
                        *n = serde_json::Number::from(v.max(0.) as u64);
                    } else if n.is_i64() {
                        *n = serde_json::Number::from(v as i64);
                    } else if let Some(num) = serde_json::Number::from_f64(v) {
                        *n = num;
                    }
                }
            });
        }
        serde_json::Value::String(s) => {
            ui.horizontal(|ui| {
                ui.label(key);
                ui.text_edit_singleline(s);
            });
        }
        serde_json::Value::Object(map) => {
            egui::CollapsingHeader::new(key)
                .id_salt(key)
                .show(ui, |ui| {
                    for (k, v) in map {
                        inspect_json(ui, k, v);
                    }
                });
        }
        serde_json::Value::Array(a) => {
            egui::CollapsingHeader::new(key).show(ui, |ui| {
                for (i, v) in a.iter_mut().enumerate() {
                    inspect_json(ui, &i.to_string(), v);
                }
            });
        }
        _ => {
            ui.weak(format!("{key}: vazio"));
        }
    }
}

pub fn editor_ui(state: &mut EditorState, ctx: &mut egui::Context) {
    theme(ctx);
    let mut root = root_ui(ctx);
    egui::Panel::top("app_bar").show(&mut root, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("T").size(23.).color(GREEN).strong());
            ui.label(RichText::new("TDARK").size(16.).strong());
            ui.weak("ENGINE");
            ui.separator();
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("Arquivo", |ui| {
                    if ui.button("Nova cena     Ctrl+N").clicked() {
                        state.new_scene();
                        ui.close();
                    }
                    if ui.button("Abrir cena…").clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Cena", &["json"])
                            .pick_file()
                        {
                            state.open_scene(p);
                        }
                        ui.close();
                    }
                    if ui.button("Salvar cena     Ctrl+S").clicked() {
                        state.save();
                        ui.close();
                    }
                    if ui.button("Salvar cena como…").clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("Cena", &["json"])
                            .save_file()
                        {
                            state.path = p;
                            state.save();
                        }
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Selecionar projeto…").clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            crate::projects::open(state, p);
                        }
                        ui.close();
                    }
                    if ui.button("Exportar jogo para dist/").clicked() {
                        state.export();
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            state.project.code_manifest.is_some() && state.project_build.is_none(),
                            egui::Button::new("Compilar código Rust do projeto"),
                        )
                        .clicked()
                    {
                        crate::projects::build(state);
                        ui.close();
                    }
                });
                ui.menu_button("Editar", |ui| {
                    if ui.button("Desfazer  Ctrl+Z").clicked() {
                        state.history.undo(&mut state.scene);
                        state.dirty = true;
                        ui.close();
                    }
                    if ui.button("Refazer  Ctrl+Y").clicked() {
                        state.history.redo(&mut state.scene);
                        state.dirty = true;
                        ui.close();
                    }
                    if ui.button("Capturar viewport e editor  F9").clicked() {
                        state.capture("editor");
                        ui.close();
                    }
                });
                ui.menu_button("Configurações", |ui| {
                    if ui.button("Projeto e jogador padrão").clicked() {
                        state.project_open = true;
                        ui.close();
                    }
                    if ui.button("Vídeo e áudio").clicked() {
                        state.settings_open = true;
                        ui.close();
                    }
                    if ui.button("Ambiente · Dia/Noite").clicked() {
                        state.environment_open = true;
                        ui.close();
                    }
                });
                ui.menu_button("Importar", |ui| {
                    if ui.button("glTF / GLB…").clicked() {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("glTF", &["gltf", "glb"])
                            .pick_file()
                        {
                            import_gltf(state, p);
                        }
                        ui.close();
                    }
                });
                if ui.button("Ajuda").clicked() {
                    state.help_open = true;
                }
                if ui.button("Sobre").clicked() {
                    state.about_open = true;
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.weak("0.1.0   /   RUST");
            });
        });
    });
    egui::Panel::top("toolbar").show(&mut root, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(&state.project.name).color(GREEN));
            ui.label("/");
            ui.label(format!(
                "{}{}",
                state.scene.name,
                if state.dirty { " *" } else { "" }
            ));
            ui.separator();
            if state.project_build.is_some() {
                ui.spinner();
                ui.weak(if state.play_requested {
                    "Compilando scripts · o jogo iniciará ao concluir"
                } else {
                    "Atualizando scripts em segundo plano"
                });
                if state.play_requested && ui.small_button("Cancelar início").clicked() {
                    state.play_requested = false;
                }
            }
            if state.session.is_none() {
                if ui.button(RichText::new("▶  Jogar").color(GREEN)).clicked() {
                    state.start();
                }
            } else {
                if ui
                    .button(if state.session.as_ref().unwrap().paused {
                        "▶  Retomar"
                    } else {
                        "Ⅱ  Pausar"
                    })
                    .clicked()
                {
                    let s = state.session.as_mut().unwrap();
                    s.paused = !s.paused;
                }
                if ui.button("■  Parar").clicked() {
                    state.stop();
                }
                if ui.button("Aplicar cena").clicked() {
                    state.apply_play(false);
                }
                if ui.button("Aplicar seleção").clicked() {
                    state.apply_play(true);
                }
            }
            ui.menu_button("API do Game", |ui| {
                ui.weak("Jogar na aba Game com API independente.");
                let ready = state.project.code_manifest.is_none() || state.game_module.is_some();
                for (label, backend) in [
                    (
                        "Jogar em Vulkan",
                        tdark_core::graphics::GraphicsBackend::Vulkan,
                    ),
                    (
                        "Jogar em DirectX 12",
                        tdark_core::graphics::GraphicsBackend::DirectX12,
                    ),
                    (
                        "Jogar em Metal",
                        tdark_core::graphics::GraphicsBackend::Metal,
                    ),
                ] {
                    if (backend == tdark_core::graphics::GraphicsBackend::DirectX12
                        && !cfg!(windows))
                        || (backend == tdark_core::graphics::GraphicsBackend::Metal
                            && !cfg!(target_os = "macos"))
                    {
                        continue;
                    }
                    if ui.add_enabled(ready, egui::Button::new(label)).clicked() {
                        crate::preview::launch(state, backend);
                        ui.close();
                    }
                }
                if !ready {
                    ui.weak("Aguarde a atualização dos scripts em segundo plano.");
                }
                if state.preview.is_some() && ui.button("Voltar à API do editor").clicked() {
                    let backend = match state.editor_backend.as_str() {
                        "Dx12" => tdark_core::graphics::GraphicsBackend::DirectX12,
                        "Metal" => tdark_core::graphics::GraphicsBackend::Metal,
                        _ => tdark_core::graphics::GraphicsBackend::Vulkan,
                    };
                    crate::preview::launch(state, backend);
                    ui.close();
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .selectable_label(state.metrics_open, "Desempenho")
                    .clicked()
                {
                    state.metrics_open = !state.metrics_open;
                }
                if ui
                    .button(format!("☀  {}", state.active_scene().environment.time()))
                    .clicked()
                {
                    state.environment_open = !state.environment_open;
                }
                ui.weak("1 m / unidade");
            });
        });
    });
    egui::Panel::bottom("status").show(&mut root, |ui| {
        ui.horizontal(|ui| {
            ui.colored_label(GREEN, "●");
            ui.label(&state.status);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.weak(format!(
                    "{} objetos   |   {}",
                    state.active_scene().entities.len(),
                    if state.session.is_some() {
                        "PLAY · NO EDITOR"
                    } else {
                        "EDIÇÃO"
                    }
                ));
            });
        });
    });
    crate::dock::show(state, &mut root);
    windows(state, ctx);
    game_overlay(state, ctx);
}
fn game_overlay(state: &EditorState, ctx: &egui::Context) {
    if !(state.standalone || (state.game_view && state.session.is_some()))
        || state.utility_window_open()
    {
        return;
    }
    use tdark_core::scene::ScreenAnchor;
    let rect = state.viewport;
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("game-hud"),
        ))
        .with_clip_rect(rect);
    for entity in state
        .active_scene()
        .entities
        .iter()
        .filter(|entity| entity.enabled)
    {
        let Some(text) = &entity.ui_text else {
            continue;
        };
        let (position, anchor) = match text.anchor {
            ScreenAnchor::TopLeft => (rect.left_top(), egui::Align2::LEFT_TOP),
            ScreenAnchor::TopRight => (rect.right_top(), egui::Align2::RIGHT_TOP),
            ScreenAnchor::Center => (rect.center(), egui::Align2::CENTER_CENTER),
            ScreenAnchor::BottomLeft => (rect.left_bottom(), egui::Align2::LEFT_BOTTOM),
            ScreenAnchor::BottomRight => (rect.right_bottom(), egui::Align2::RIGHT_BOTTOM),
        };
        let color = text.color.map(|v| (v.clamp(0., 1.) * 255.).round() as u8);
        let position = position + egui::vec2(text.margin[0], text.margin[1]);
        let font = egui::FontId::monospace(text.font_size.clamp(8., 100.));
        if text.text.contains('\n') {
            let galley = painter.layout_no_wrap(text.text.clone(), font.clone(), Color32::WHITE);
            let bounds = anchor.anchor_size(position, galley.size());
            painter.rect_filled(bounds.expand(7.), 4., Color32::from_black_alpha(175));
        }
        painter.text(
            position + egui::vec2(1., 1.),
            anchor,
            &text.text,
            font.clone(),
            Color32::from_black_alpha(230),
        );
        painter.text(
            position,
            anchor,
            &text.text,
            font,
            Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]),
        );
    }
}
pub(crate) fn root_ui(ctx: &egui::Context) -> egui::Ui {
    egui::Ui::new(
        ctx.clone(),
        egui::Id::new("tdark-root"),
        egui::UiBuilder::new()
            .max_rect(ctx.content_rect())
            .layer_id(egui::LayerId::background()),
    )
}
pub(crate) fn add_primitive(state: &mut EditorState, kind: Primitive) {
    state.checkpoint();
    let mut e = SceneEntity::primitive(kind, bevy::prelude::Vec3::new(0., 1., 0.));
    e.settle(&state.active_scene().terrain);
    state.selected = Some(e.id);
    state.inspector_tab = 0;
    state.active_scene_mut().entities.push(e);
    state.sequence += 1;
    state.send_edit();
}
pub(crate) fn entity_inspector(state: &mut EditorState, ui: &mut egui::Ui) {
    let Some(id) = state.selected else {
        ui.add_space(15.);
        ui.strong("Explore sua cena");
        ui.label("Selecione um objeto na hierarquia ou no viewport para editar seus componentes.");
        ui.add_space(16.);
        ui.label("Cenas novas já estão prontas para jogar.");
        return;
    };
    let Some(entity) = state.active_scene().entity(id) else {
        return;
    };
    let mut e = entity.clone();
    let original = e.clone();
    ui.horizontal(|ui| {
        ui.checkbox(&mut e.enabled, "");
        ui.text_edit_singleline(&mut e.name);
    });
    ui.weak(format!("ID persistente  #{id}"));
    section(ui, "TRANSFORM · METROS");
    vector(ui, "Posição local", &mut e.transform, 0);
    ui.weak(format!(
        "Mundial   {:.2?}",
        state.active_scene().world_position(id).to_array()
    ));
    vector(ui, "Rotação · graus", &mut e.transform, 1);
    let mut physical = tdark_core::scene::Transform {
        scale: e.dimensions(),
        ..Default::default()
    };
    vector(ui, "Tamanho · metros", &mut physical, 2);
    ui.checkbox(&mut state.keep_proportions, "Manter proporção");
    if physical.scale != e.dimensions() {
        e.resize_metres(physical.scale, state.keep_proportions);
    }
    let dims = e.mesh_dimensions();
    let collider = e.collider_dimensions();
    let height = e.transform.position.y
        - state
            .active_scene()
            .terrain
            .height(e.transform.position.x, e.transform.position.z);
    ui.weak(format!(
        "Malha   {:.2} × {:.2} × {:.2} m",
        dims.x, dims.y, dims.z
    ));
    if e.collider.is_some() {
        ui.weak(format!(
            "Colisor   {:.2} × {:.2} × {:.2} m",
            collider.x, collider.y, collider.z
        ));
    }
    ui.weak(format!("Pivô acima do terreno   {height:.2} m"));
    ui.horizontal(|ui| {
        if ui.button("Grade 1 m").clicked() {
            e.transform.snap();
        }
        if ui.button("Assentar").clicked() {
            e.settle(&state.active_scene().terrain);
        }
    });
    section(ui, "CLASSE DO OBJETO");
    let class_name = e
        .class
        .as_ref()
        .map(|c| c.rust_type.as_str())
        .unwrap_or("tdark_core::scene::SceneEntity");
    ui.add(egui::Label::new(RichText::new(class_name).monospace()).wrap());
    if let Some(definition) = state
        .project
        .classes
        .iter()
        .find(|d| d.rust_type == class_name)
    {
        if let Some(base) = &definition.base {
            ui.label(format!("Composição: {base}"));
        }
        ui.label(&definition.description);
        ui.weak(format!(
            "Projeto: {} · {}",
            state.project.name, definition.source
        ));
        if ui.button("Ver definição Rust").clicked() {
            let source = state.project_dir.join(&definition.source);
            let result = (|| -> Result<String, String> {
                use std::io::Read;
                let source = source.canonicalize().map_err(|e| e.to_string())?;
                let root = state
                    .project_dir
                    .canonicalize()
                    .map_err(|e| e.to_string())?;
                if !source.starts_with(root) {
                    return Err("Definição fora do projeto".into());
                }
                let mut text = String::new();
                std::fs::File::open(source)
                    .map_err(|e| e.to_string())?
                    .take(128 * 1024)
                    .read_to_string(&mut text)
                    .map_err(|e| e.to_string())?;
                Ok(text)
            })();
            match result {
                Ok(text) => state.code_view = Some((definition.source.clone(), text)),
                Err(error) => state.log(error),
            }
        }
    } else if e.living.is_some() {
        ui.weak("Componente de base: tdark_core::scene::Living");
    }
    if let Some(class) = &mut e.class {
        section(ui, "PROPRIEDADES DA CLASSE DO PROJETO");
        for (key, value) in &mut class.properties {
            inspect_json(ui, key, value);
        }
    }
    ui.separator();
    if e.collider.is_some() || e.mesh.is_some() || e.gltf_asset.is_some() {
        section(ui, "FÍSICA · CORPO RÍGIDO");
        if e.collider.is_none() {
            ui.weak("Adicione um colisor para simular física neste objeto.");
            if ui.button("Adicionar colisor").clicked() {
                e.collider = Some(Default::default());
            }
        }
        egui::ComboBox::from_id_salt("physical_body_kind")
            .selected_text(match e.body {
                BodyKind::Fixed => "Fixo · estrutura",
                BodyKind::Dynamic => "Dinâmico · objeto móvel",
                BodyKind::Character => "Personagem",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut e.body, BodyKind::Fixed, "Fixo · estrutura");
                ui.selectable_value(&mut e.body, BodyKind::Dynamic, "Dinâmico · objeto móvel");
                ui.selectable_value(&mut e.body, BodyKind::Character, "Personagem");
            });
        if let Some(body) = &mut e.rigid_body {
            ui.horizontal(|ui| {
                ui.label("Massa · kg");
                ui.add(
                    egui::DragValue::new(&mut body.mass_kg)
                        .speed(0.1)
                        .range(0.000001..=1_000_000.),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Amortecimento linear");
                ui.add(
                    egui::DragValue::new(&mut body.linear_damping)
                        .speed(0.01)
                        .range(0. ..=1000.),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Amortecimento angular");
                ui.add(
                    egui::DragValue::new(&mut body.angular_damping)
                        .speed(0.01)
                        .range(0. ..=1000.),
                );
            });
            ui.checkbox(&mut body.ccd, "Detecção contínua de colisões");
        } else if ui.button("Adicionar propriedades de massa").clicked() {
            e.rigid_body = Some(Default::default());
        }
        if let Some(collider) = &mut e.collider {
            ui.horizontal(|ui| {
                ui.label("Atrito");
                ui.add(
                    egui::DragValue::new(&mut collider.friction)
                        .speed(0.01)
                        .range(0. ..=10.),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Restituição");
                ui.add(
                    egui::DragValue::new(&mut collider.restitution)
                        .speed(0.01)
                        .range(0. ..=1.),
                );
            });
        }
    }
    if let Some(controller) = &mut e.character_controller {
        ui.horizontal(|ui| {
            ui.label("Força de empurrão · N");
            ui.add(egui::DragValue::new(&mut controller.push_force_newtons).range(0. ..=10000.));
        });
    }
    if let Some(living) = &mut e.living {
        section(ui, "LIVING · TDARK_CORE::SCENE::LIVING");
        ui.horizontal(|ui| {
            ui.label("Vida");
            ui.add(
                egui::DragValue::new(&mut living.health)
                    .speed(1.)
                    .range(0. ..=1_000_000.),
            );
        });
        ui.horizontal(|ui| {
            ui.label("Velocidade · m/s");
            ui.add(
                egui::DragValue::new(&mut living.speed)
                    .speed(0.1)
                    .range(0. ..=1000.),
            );
        });
    }
    if let Some(mesh) = &mut e.mesh {
        section(ui, "MESH RENDERER");
        ui.label(mesh.primitive.label());
        ui.add(egui::Slider::new(&mut mesh.tessellation, 8..=96).text("Tesselação"));
        let mut color = mesh.color;
        if ui.color_edit_button_rgb(&mut color).changed() {
            mesh.color = color;
        }
        ui.add(egui::Slider::new(&mut mesh.metallic, 0. ..=1.).text("Metálico"));
        ui.add(egui::Slider::new(&mut mesh.roughness, 0.05..=1.).text("Rugosidade"));
    }
    if let Some(asset) = &e.gltf_asset {
        section(ui, "RENDERIZADOR DE MODELO");
        ui.label(asset);
        ui.weak(if e.animator.is_some() {
            "Malha com animação / skinning"
        } else {
            "Modelo importado"
        });
        if let Some(error) = state.model_issues.get(asset) {
            ui.colored_label(egui::Color32::LIGHT_RED, "Modelo com defeito nos dados");
            ui.label(error);
            ui.weak("Corrija ou substitua o arquivo de origem. O aviso é exclusivo do editor.");
        }
        if ui.button("Revalidar modelo").clicked() {
            state.model_recheck = Some(asset.clone());
        }
    }
    crate::fracture_tools::inspector(state, &mut e, ui);
    if let Some(anchor) = &mut e.camera_anchor {
        section(ui, "CAMERA ANCHOR");
        ui.label(format!("Câmera: #{}", anchor.camera));
        ui.weak("Transform é o deslocamento local na câmera em primeira pessoa.");
    }
    if let Some(socket) = &mut e.bone_socket {
        section(ui, "BONE SOCKET · TDARK_CORE::SCENE::BONESOCKET");
        let label = state
            .active_scene()
            .entity(socket.rig)
            .map(|rig| rig.name.as_str())
            .unwrap_or("Rig ausente");
        let response = ui.button(format!("Rig: {label} · #{}", socket.rig));
        if let Some(id) = response.dnd_release_payload::<u64>()
            && state
                .active_scene()
                .entity(*id)
                .is_some_and(|rig| rig.gltf_asset.is_some())
        {
            socket.rig = *id;
        }
        ui.horizontal(|ui| {
            ui.label("Osso / socket");
            ui.text_edit_singleline(&mut socket.bone);
        });
        ui.weak("Transform acima é o deslocamento local no osso. Arraste o rig para trocar a referência.");
    }
    if let Some(light) = &mut e.lighting {
        section(ui, "LIGHTING SOURCE · TDARK_CORE::SCENE::LIGHTINGSOURCE");
        ui.checkbox(&mut light.directional, "Luz direcional");
        ui.color_edit_button_rgb(&mut light.color);
        ui.horizontal(|ui| {
            ui.label(if light.directional {
                "Iluminância · lux"
            } else {
                "Fluxo luminoso · lúmens"
            });
            ui.add(
                egui::DragValue::new(&mut light.intensity)
                    .speed(100.)
                    .range(0. ..=10_000_000.),
            );
        });
        if !light.directional {
            ui.horizontal(|ui| {
                ui.label("Alcance · metros");
                ui.add(
                    egui::DragValue::new(&mut light.range)
                        .speed(0.1)
                        .range(0.1..=1000.),
                );
            });
        }
        ui.checkbox(&mut light.shadows, "Projetar sombras");
    }
    if let Some(c) = &mut e.collider {
        section(ui, "COLLIDER / RIGIDBODY · TDARK_CORE");
        egui::ComboBox::from_id_salt("body")
            .selected_text(format!("{:?}", e.body))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut e.body, BodyKind::Fixed, "Estático");
                ui.selectable_value(&mut e.body, BodyKind::Dynamic, "Dinâmico");
                ui.selectable_value(&mut e.body, BodyKind::Character, "Personagem");
            });
        ui.checkbox(&mut c.sensor, "Sensor");
        ui.horizontal(|ui| {
            ui.label("Superfície");
            ui.text_edit_singleline(&mut c.surface);
        });
        ui.checkbox(&mut e.navigation_obstacle, "Obstáculo de navegação");
        ui.add(egui::Slider::new(&mut c.friction, 0. ..=2.).text("Atrito"));
    }
    if let Some(nav) = &mut e.navigation {
        section(ui, "NAVIGATIONAGENT · TDARK_CORE");
        ui.add(
            egui::DragValue::new(&mut nav.speed)
                .range(0. ..=50.)
                .speed(0.05)
                .prefix("Velocidade · ")
                .suffix(" m/s"),
        );
        ui.weak(format!(
            "{} pontos de patrulha · destino {}",
            nav.patrol.len(),
            nav.patrol_index
        ));
        let name = nav
            .target
            .and_then(|id| state.active_scene().entity(id))
            .map(|e| e.name.clone())
            .unwrap_or_else(|| "Arraste Living aqui".into());
        let response = ui.button(name);
        if let Some(payload) = response.dnd_release_payload::<u64>()
            && state
                .active_scene()
                .entity(*payload)
                .is_some_and(|e| e.living.is_some())
        {
            nav.target = Some(*payload);
        }
        if ui.small_button("Limpar alvo").clicked() {
            nav.target = None;
        }
    }
    if let Some(footsteps) = &mut e.footsteps {
        if state.auto_capture && state.screenshot_stage == 8 {
            ui.scroll_to_cursor(Some(egui::Align::Min));
        }
        section(ui, "REFERÊNCIA TIPADA · ANIMATOR");
        let label = footsteps
            .animation_source
            .as_ref()
            .and_then(|r| state.active_scene().entity(r.id))
            .map(|e| e.name.as_str())
            .unwrap_or("Animator deste objeto · arraste outro rig aqui");
        let response = ui.button(label);
        if let Some(payload) = response.dnd_release_payload::<u64>()
            && state
                .active_scene()
                .entity(*payload)
                .is_some_and(|e| e.animator.is_some())
        {
            footsteps.animation_source = Some(tdark_core::scene::EntityRef::new(*payload));
        }
        if ui.small_button("Usar Animator do próprio objeto").clicked() {
            footsteps.animation_source = None;
        }
        footstep_controls(ui, footsteps);
    }
    if let Some(animator) = &mut e.animator {
        section(ui, "ANIMAÇÃO · CONTATO DOS PÉS");
        ui.label(format!(
            "Clip {} · {:.3} s",
            animator.clip, animator.duration_seconds
        ));
        ui.add(egui::Slider::new(&mut animator.speed, -4. ..=4.).text("Velocidade"));
        ui.checkbox(&mut animator.once, "Reproduzir uma vez");
        ui.weak("Marcadores em segundos do clip; ajuste ao contato com o chão.");
        let mut remove = None;
        for (index, time) in animator.foot_markers.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(
                    egui::DragValue::new(time)
                        .speed(0.005)
                        .range(0. ..=(animator.duration_seconds - 0.0001).max(0.))
                        .suffix(" s"),
                );
                if ui.small_button("×").clicked() {
                    remove = Some(index);
                }
            });
        }
        if let Some(index) = remove {
            animator.foot_markers.remove(index);
        }
        if ui.small_button("+ Marcador").clicked() && animator.foot_markers.len() < 128 {
            animator.foot_markers.push(0.);
        }
    }
    egui::CollapsingHeader::new("Todos os componentes · tipos Rust").show(ui, |ui| {
        let mut value = serde_json::to_value(&e).unwrap_or_default();
        if let Some(map) = value.as_object_mut() {
            for &(name, rust_type, _) in SceneEntity::fields() {
                if [
                    "id",
                    "class",
                    "transform",
                    "mesh",
                    "velocity",
                    "name",
                    "enabled",
                    "parent",
                ]
                .contains(&name)
                {
                    continue;
                }
                if let Some(v) = map.get_mut(name) {
                    ui.weak(format!("{name}: {rust_type} · tdark_core"));
                    inspect_json(ui, name, v);
                }
            }
        }
        if let Ok(next) = serde_json::from_value(value) {
            e = next;
        }
    });
    ui.separator();
    ui.menu_button("+ Adicionar componente", |ui| {
        use tdark_core::scene::*;
        if ui
            .add_enabled(
                state.session.is_none()
                    && e.body == BodyKind::Fixed
                    && (e.mesh.is_some() || e.gltf_asset.is_some()),
                egui::Button::new("Superfície de pintura e colisão da malha"),
            )
            .clicked()
        {
            state.capture_surface = Some(id);
            ui.close();
        }
        if ui.button("Reflexão planar").clicked() {
            e.planar_reflection = Some(Default::default());
            ui.close();
        }
        if ui.button("Probe de reflexão local").clicked() {
            e.reflection_probe = Some(Default::default());
            ui.close();
        }
        if ui.button("LightingSource").clicked() {
            e.lighting = Some(LightingSource {
                directional: false,
                color: [1., 0.85, 0.65],
                intensity: 150000.,
                range: 12.,
                shadows: true,
            });
            ui.close();
        }
        if ui.button("AudioSource").clicked() {
            e.audio = Some(AudioSource {
                bus: tdark_core::audio::AudioBus::Objects,
                path: "step.wav".into(),
                volume: 0.5,
                spatial: true,
                looping: true,
            });
            ui.close();
        }
        if ui.button("Camera").clicked() {
            e.camera = Some(Camera::default());
            ui.close();
        }
        if ui.button("Collider").clicked() {
            e.collider = Some(Collider::default());
            ui.close();
        }
        if ui.button("CharacterController + Living").clicked() {
            e.character_controller = Some(CharacterController::default());
            e.living = Some(Living::default());
            e.collider = Some(Collider::default());
            e.body = BodyKind::Character;
            e.footsteps.get_or_insert_default();
            ui.close();
        }
        if ui.button("FootstepEmitter").clicked() {
            e.footsteps = Some(FootstepEmitter::default());
            ui.close();
        }
        if ui.button("NavigationAgent").clicked() {
            e.navigation = Some(NavigationAgent {
                target: None,
                speed: 2.,
                patrol: vec![e.transform.position],
                patrol_index: 0,
            });
            ui.close();
        }
    });
    if let Some(planar) = &mut e.planar_reflection {
        ui.collapsing("Reflexão planar", |ui| {
            ui.horizontal(|ui| {
                ui.label("Normal local");
                ui.add(egui::DragValue::new(&mut planar.normal.x).speed(0.1));
                ui.add(egui::DragValue::new(&mut planar.normal.y).speed(0.1));
                ui.add(egui::DragValue::new(&mut planar.normal.z).speed(0.1));
            });
            ui.add(egui::Slider::new(&mut planar.resolution_scale, 0.1..=1.).text("Resolução"));
        });
    }
    if let Some(probe) = &mut e.reflection_probe {
        ui.collapsing("Probe local", |ui| {
            ui.label("Meia extensão do volume · m");
            for v in [
                &mut probe.half_extents.x,
                &mut probe.half_extents.y,
                &mut probe.half_extents.z,
            ] {
                ui.add(egui::DragValue::new(v).range(0.1..=512.).speed(0.5));
            }
            ui.add(egui::Slider::new(&mut probe.resolution, 64..=1024).text("Pixels por face"));
        });
    }
    if let Some(surface) = &mut e.surface_mesh {
        ui.collapsing("Superfície triangular", |ui| {
            ui.label(format!(
                "{} vértices · {} triângulos",
                surface.vertices.len(),
                surface.triangles.len()
            ));
            ui.checkbox(&mut surface.plantable, "Permitir plantio no piso");
            ui.checkbox(&mut surface.interior, "Interior / caverna");
            if !surface.render {
                ui.weak(
                    "A geometria serve ao plantio e à colisão; o modelo mantém seus materiais.",
                );
                if ui.button("Atualizar triângulos do modelo").clicked() {
                    state.capture_surface = Some(id);
                }
            }
            ui.text_edit_singleline(&mut surface.material.base_color);
            ui.text_edit_singleline(&mut surface.material.normal);
        });
    }
    if ui.button("Salvar objeto e filhos como prefab").clicked() {
        let result = (|| -> Result<std::path::PathBuf, String> {
            let prefab = tdark_core::prefab::Prefab::capture(state.active_scene(), id)?;
            let folder = crate::asset_browser::root(&state.project_dir).join("Prefabs");
            std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
            let name = e
                .name
                .chars()
                .map(|character| {
                    if character.is_alphanumeric() || character == '-' {
                        character
                    } else {
                        '_'
                    }
                })
                .collect::<String>();
            let mut path = folder.join(format!("{name}.prefab.json"));
            let mut index = 2;
            while path.exists() {
                path = folder.join(format!("{name}-{index}.prefab.json"));
                index += 1;
            }
            io::atomic_write(&path, &prefab).map_err(|error| error.to_string())?;
            Ok(path)
        })();
        match result {
            Ok(path) => state.log(format!("Prefab salvo: {}", path.display())),
            Err(error) => state.log(error),
        }
    }
    if ui.button("Salvar como prefab de jogador").clicked() {
        state.project.prefabs.insert("player".into(), e.clone());
        state.project.default_player_prefab = Some("player".into());
        match io::atomic_write(&state.project_dir.join("project.json"), &state.project) {
            Ok(()) => state.log("Prefab padrão salvo; será usado nas próximas cenas"),
            Err(error) => state.log(error.to_string()),
        }
    }
    if e != original {
        state.checkpoint();
        if let Some(target) = state
            .active_scene_mut()
            .entities
            .iter_mut()
            .find(|e| e.id == id)
        {
            *target = e;
        }
        state.sequence += 1;
        state.send_edit();
    }
}
fn footstep_controls(ui: &mut egui::Ui, footsteps: &mut tdark_core::scene::FootstepEmitter) {
    use tdark_core::audio::FootstepMode;
    section(ui, "PASSOS · SUPERFÍCIES");
    egui::ComboBox::from_id_salt("footstep-mode")
        .selected_text(match footsteps.mode {
            FootstepMode::Auto => "Automático",
            FootstepMode::Distance => "Distância no chão",
            FootstepMode::AnimationMarkers => "Marcadores de animação",
        })
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut footsteps.mode, FootstepMode::Auto, "Automático");
            ui.selectable_value(
                &mut footsteps.mode,
                FootstepMode::Distance,
                "Distância no chão",
            );
            ui.selectable_value(
                &mut footsteps.mode,
                FootstepMode::AnimationMarkers,
                "Marcadores de animação",
            );
        });
    ui.add(
        egui::DragValue::new(&mut footsteps.stride_metres)
            .speed(0.01)
            .range(0.05..=10.)
            .prefix("Passada · ")
            .suffix(" m"),
    );
    ui.add(egui::Slider::new(&mut footsteps.volume, 0. ..=1.).text("Volume"));
    ui.label("Amostras padrão");
    sample_list(ui, &mut footsteps.fallback_sounds);
    let keys = footsteps.surface_sounds.keys().cloned().collect::<Vec<_>>();
    for key in keys {
        ui.push_id(&key, |ui| {
            let mut label = key.clone();
            let mut remove = false;
            ui.horizontal(|ui| {
                ui.label("Superfície");
                ui.text_edit_singleline(&mut label);
                remove = ui.small_button("×").clicked();
            });
            if remove {
                footsteps.surface_sounds.remove(&key);
            } else {
                sample_list(ui, footsteps.surface_sounds.get_mut(&key).unwrap());
                if !label.trim().is_empty()
                    && label != key
                    && !footsteps.surface_sounds.contains_key(&label)
                {
                    let samples = footsteps.surface_sounds.remove(&key).unwrap();
                    footsteps.surface_sounds.insert(label, samples);
                }
            }
        });
    }
    if ui.small_button("+ Superfície").clicked() {
        let mut index = footsteps.surface_sounds.len() + 1;
        while footsteps
            .surface_sounds
            .contains_key(&format!("surface-{index}"))
        {
            index += 1;
        }
        footsteps
            .surface_sounds
            .insert(format!("surface-{index}"), vec!["step.wav".into()]);
    }
    ui.weak(format!("Última superfície: {}", footsteps.last_surface));
}
fn sample_list(ui: &mut egui::Ui, samples: &mut Vec<String>) {
    let mut remove = None;
    for (index, path) in samples.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.text_edit_singleline(path);
            if ui.small_button("×").clicked() {
                remove = Some(index);
            }
        });
    }
    if let Some(index) = remove {
        samples.remove(index);
    }
    if ui.small_button("+ Variante de som").clicked() {
        samples.push("step.wav".into());
    }
}
pub(crate) fn terrain_inspector(state: &mut EditorState, ui: &mut egui::Ui) {
    ui.strong("Terrain");
    ui.label("Grade de 1 m · alturas, solo e vegetação");
    ui.label(format!(
        "{} × {} m",
        state.active_scene().terrain.size,
        state.active_scene().terrain.size
    ));
    ui.separator();
    crate::terrain_tools::inspector(state, ui);
    ui.checkbox(&mut state.navigation_debug, "Visualizar navmesh e rotas");
    let (polygons, tiles, rebuilt) = state.navigation_summary;
    ui.weak(format!("Navmesh: {polygons} polígonos em {tiles} blocos"));
    ui.weak(format!("Última reconstrução: {rebuilt} blocos"));
    ui.separator();
    ui.strong("Limites do mundo");
    let before = state.active_scene().world_bounds.clone();
    let mut next = before.clone();
    let mut enabled = next.is_some();
    if ui
        .checkbox(&mut enabled, "Proteger personagens contra quedas")
        .changed()
    {
        next = enabled.then(|| {
            let half = state.active_scene().terrain.size as f32 * 0.5 - 0.5;
            tdark_core::scene::WorldBounds {
                min: tdark_core::math::Vec3::new(-half, -12., -half),
                max: tdark_core::math::Vec3::new(half, 128., half),
            }
        });
    }
    if let Some(bounds) = &mut next {
        for (label, value) in [("Mínimo", &mut bounds.min), ("Máximo", &mut bounds.max)] {
            ui.horizontal(|ui| {
                ui.label(label);
                ui.add(egui::DragValue::new(&mut value.x).speed(0.1).prefix("X "));
                ui.add(egui::DragValue::new(&mut value.y).speed(0.1).prefix("Y "));
                ui.add(egui::DragValue::new(&mut value.z).speed(0.1).prefix("Z "));
            });
        }
        ui.weak("Abaixo do Y mínimo: voltar ao SpawnPoint e zerar a queda.");
        ui.weak("X/Z limitam o corpo inteiro. Use bordas visíveis no cenário.");
    }
    if before != next
        && next
            .as_ref()
            .is_none_or(|bounds| bounds.min.cmplt(bounds.max).all())
    {
        state.checkpoint();
        state.active_scene_mut().world_bounds = next;
        state.dirty = true;
        state.sequence += 1;
        state.send_edit();
    }
}
pub(crate) fn environment_controls(state: &mut EditorState, ui: &mut egui::Ui) {
    ui.strong("Environment");
    section(ui, "DIA / NOITE");
    let before = state.active_scene().environment.clone();
    let mut next = before.clone();
    let env = &mut next;
    let mut text = env.time();
    ui.horizontal(|ui| {
        ui.label("Hora inicial");
        if ui.text_edit_singleline(&mut text).lost_focus() {
            let _ = env.set_time(&text);
        }
    });
    ui.add(
        egui::Slider::new(&mut env.minutes, 0. ..=1439.)
            .text("Minutos")
            .show_value(false),
    );
    ui.label(RichText::new(env.time()).size(32.).color(GREEN));
    ui.checkbox(&mut env.automatic, "Ciclo automático");
    ui.add(egui::Slider::new(&mut env.day_seconds, 10. ..=3600.).text("Dia completo · s"));
    ui.checkbox(&mut env.paused, "Pausar relógio");
    ui.horizontal(|ui| {
        for (label, time) in [
            ("Amanhecer", "06:00"),
            ("Meio-dia", "12:00"),
            ("Noite", "00:00"),
        ] {
            if ui.button(label).clicked() {
                let _ = env.set_time(time);
            }
        }
    });
    ui.separator();
    let mut override_exposure = env.exposure_ev100.is_some();
    if ui
        .checkbox(&mut override_exposure, "Exposição própria da cena")
        .changed()
    {
        env.exposure_ev100 =
            override_exposure.then_some(state.settings.current.graphics.exposure_ev100);
        env.auto_exposure = override_exposure.then_some(false);
    }
    if let Some(ev) = &mut env.exposure_ev100 {
        ui.add(egui::Slider::new(ev, -6. ..=20.).text("Exposição · EV100"));
        ui.checkbox(
            env.auto_exposure.get_or_insert(false),
            "Adaptar exposição automaticamente",
        );
    }
    ui.separator();
    ui.strong("Vento · alterável durante Play");
    ui.checkbox(&mut env.wind.enabled, "Ativar vento");
    ui.horizontal(|ui| {
        ui.label("Velocidade · m/s");
        for (label, value) in [
            ("X ", &mut env.wind.velocity.x),
            ("Y ", &mut env.wind.velocity.y),
            ("Z ", &mut env.wind.velocity.z),
        ] {
            ui.add(
                egui::DragValue::new(value)
                    .range(-50. ..=50.)
                    .speed(0.1)
                    .prefix(label),
            );
        }
    });
    ui.add(egui::Slider::new(&mut env.wind.gust_strength, 0. ..=15.).text("Rajadas · m/s"));
    ui.add(egui::Slider::new(&mut env.wind.gust_frequency, 0. ..=2.).text("Frequência · Hz"));
    ui.add(egui::Slider::new(&mut env.wind.turbulence, 0. ..=5.).text("Turbulência"));
    ui.add(egui::DragValue::new(&mut env.wind.seed).prefix("Semente "));
    ui.weak("No jogo: scene.environment.set_wind(...) ou transition_wind(..., segundos).");
    if before.wind != next.wind {
        next.wind_transition = None;
    }
    if before != next {
        state.checkpoint();
        state.active_scene_mut().environment = next;
        if state.session.is_none() {
            state.dirty = true;
        }
        state.sequence += 1;
        state.send_edit();
    }
}
fn windows(state: &mut EditorState, ctx: &mut egui::Context) {
    if let Some((path, text)) = &mut state.code_view {
        let mut open = true;
        egui::Window::new(format!("Definição Rust · {path}"))
            .open(&mut open)
            .default_size([820., 600.])
            .show(ctx, |ui| {
                egui::ScrollArea::both().show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(text)
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                });
            });
        if !open {
            state.code_view = None;
        }
    }
    if state.environment_open {
        let mut open = true;
        egui::Window::new("Ambiente · Dia/Noite")
            .open(&mut open)
            .default_pos(egui::pos2(300., 160.))
            .show(ctx, |ui| environment_controls(state, ui));
        state.environment_open = open;
    }
    if state.metrics_open {
        egui::Window::new("Desempenho")
            .default_pos(egui::pos2(260., 130.))
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(if state.session.is_some() {
                    "Simulação no editor + apresentação"
                } else {
                    "Editor · amostras reais de quadro"
                });
                let mut times = state.frame_times.iter().copied().collect::<Vec<_>>();
                times.sort_by(|a, b| a.total_cmp(b));
                let mean = times.iter().sum::<f32>() / times.len().max(1) as f32;
                let p99 = times
                    .get((times.len() as f32 * 0.99) as usize)
                    .copied()
                    .unwrap_or(0.);
                egui::Grid::new("metrics").num_columns(2).show(ui, |ui| {
                    for (k, v) in [
                        (
                            "FPS · render loop",
                            format!("{:.1}", 1000. / mean.max(0.01)),
                        ),
                        (
                            "1% low / P99",
                            format!("{:.1} FPS / {p99:.2} ms", 1000. / p99.max(0.01)),
                        ),
                        (
                            "CPU · intervalo de quadro",
                            format!("{:.2} ms", state.cpu_ms),
                        ),
                        (
                            "RAM · editor",
                            format!("{:.1} MiB", state.memory as f64 / 1048576.),
                        ),
                        ("GPU", state.graphics_status.gpu.clone()),
                        ("API efetiva", state.graphics_status.backend.clone()),
                        (
                            "Reconstrução configurada",
                            state.graphics_status.upscaling_requested.clone(),
                        ),
                        (
                            "Ray Tracing efetivo",
                            state.graphics_status.ray_tracing_active.clone(),
                        ),
                        (
                            "DLSS Ray Reconstruction · suporte",
                            state
                                .graphics_status
                                .ray_reconstruction_available
                                .to_string(),
                        ),
                        (
                            "Denoiser · passe medido na GPU",
                            if state.graphics_status.denoising_active {
                                "DLSS Ray Reconstruction".into()
                            } else {
                                "Não observado".into()
                            },
                        ),
                        (
                            "Geração de quadros configurada",
                            state.graphics_status.frame_generation_requested.clone(),
                        ),
                        (
                            "FPS · contador do renderer",
                            state
                                .graphics_status
                                .fps_rendered
                                .map_or_else(|| "Indisponível".into(), |fps| format!("{fps:.1}")),
                        ),
                        (
                            "FPS · incluindo gerados",
                            state
                                .graphics_status
                                .fps_presented
                                .map_or_else(|| "Indisponível".into(), |fps| format!("{fps:.1}")),
                        ),
                        (
                            "Quadros renderizados / gerados",
                            format!(
                                "{} / {}",
                                state.graphics_status.frames_rendered,
                                state.graphics_status.frames_generated
                            ),
                        ),
                        ("VRAM total do processo", "Indisponível nesta API".into()),
                    ] {
                        ui.label(k);
                        ui.monospace(v);
                        ui.end_row();
                    }
                    if let Some(live) = &state.live {
                        ui.label("Runtime · física");
                        ui.monospace(format!(
                            "{:.3} ms · tick {}",
                            live.metrics.simulation_ms, live.metrics.tick
                        ));
                        ui.end_row();
                        ui.label("RAM · runtime");
                        ui.monospace(format!(
                            "{:.1} MiB",
                            live.metrics.memory_bytes as f64 / 1048576.
                        ));
                        ui.end_row();
                        ui.label("Contatos / passos");
                        ui.monospace(format!(
                            "{} / {}",
                            live.metrics.contacts, live.metrics.footstep_count
                        ));
                        ui.end_row();
                    }
                });
                if !state.graphics_status.note.is_empty() {
                    ui.label(&state.graphics_status.note);
                }
                egui::CollapsingHeader::new("GPU · tempos medidos por passe")
                    .default_open(true)
                    .show(ui, |ui| {
                        if state.graphics_status.gpu_pass_ms.is_empty() {
                            ui.weak(
                                "Aguardando timestamps da GPU; não estimado pelo tempo da CPU.",
                            );
                        }
                        egui::ScrollArea::vertical()
                            .max_height(180.)
                            .show(ui, |ui| {
                                for (pass, milliseconds) in &state.graphics_status.gpu_pass_ms {
                                    ui.label(format!("{milliseconds:.3} ms · {pass}"));
                                }
                            });
                    });
            });
    }
    if state.about_open {
        egui::Window::new("Sobre TDark Engine")
            .open(&mut state.about_open)
            .show(ctx, |ui| {
                ui.heading("TDark Engine 0.1.0");
                ui.label("Editor e runtime nativos em Rust");
                ui.label("MIT OU Apache-2.0");
                ui.label(format!(
                    "{} · {}",
                    std::env::consts::OS,
                    std::env::consts::ARCH
                ));
                ui.label("Bevy · wgpu · Rapier · egui");
                ui.label(format!("GPU: {} · {}", state.graphics_status.gpu, state.graphics_status.backend));
                ui.weak("DLSS / FSR e ray tracing são habilitados conforme GPU, driver e bibliotecas disponíveis.");
            });
    }
    if state.help_open {
        egui::Window::new("Ajuda")
            .open(&mut state.help_open)
            .show(ctx, |ui| {
                ui.label("F5 Jogar / Parar · F6 Pausar · F9 Capturar");
                ui.label("Ctrl+N Nova cena · Ctrl+S Salvar · Ctrl+Z Desfazer");
                ui.label("Edição: botão direito orbita, roda aproxima, F foca.");
                ui.label("Jogo: WASD, Espaço, E; V alterna quando habilitado no projeto.");
                ui.label("O Play é temporário. Use Aplicar cena/seleção para persistir.");
            });
    }
    if state.project_open {
        let mut open = true;
        egui::Window::new("Configurações do projeto")
            .open(&mut open)
            .show(ctx, |ui| {
                ui.text_edit_singleline(&mut state.project.name);
                ui.label("Prefab padrão (vazio usa Living)");
                let mut key = state
                    .project
                    .default_player_prefab
                    .clone()
                    .unwrap_or_default();
                if ui.text_edit_singleline(&mut key).changed() {
                    state.project.default_player_prefab =
                        if key.is_empty() { None } else { Some(key) };
                }
                let camera = &mut state.project.camera;
                egui::ComboBox::from_id_salt("camera_mode")
                    .selected_text(format!("{:?}", camera.mode))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut camera.mode,
                            Perspective::Third,
                            "Terceira pessoa",
                        );
                        ui.selectable_value(
                            &mut camera.mode,
                            Perspective::First,
                            "Primeira pessoa",
                        );
                        ui.selectable_value(&mut camera.mode, Perspective::Toggle, "Alternável");
                    });
                ui.checkbox(
                    &mut camera.initial_third_person,
                    "Iniciar em terceira pessoa",
                );
                for (action, key) in &mut state.project.actions {
                    ui.horizontal(|ui| {
                        ui.label(action);
                        ui.text_edit_singleline(key);
                    });
                }
                ui.weak("Move: 4 letras, na ordem frente / esquerda / trás / direita.");
                let mut auto_exposure = state
                    .project
                    .modules
                    .iter()
                    .any(|module| module == "auto_exposure");
                if ui
                    .checkbox(&mut auto_exposure, "Módulo de exposição adaptativa")
                    .changed()
                {
                    state
                        .project
                        .modules
                        .retain(|module| module != "auto_exposure");
                    if auto_exposure {
                        state.project.modules.push("auto_exposure".into());
                    }
                }
                ui.weak(
                    "Adapta a câmera entre dia e noite. Use Salvar projeto para manter a escolha.",
                );
                if ui.button("Salvar projeto").clicked() {
                    match io::atomic_write(&state.project_dir.join("project.json"), &state.project)
                    {
                        Ok(()) => state.log("Projeto salvo; novas cenas usarão as configurações"),
                        Err(e) => state.log(e.to_string()),
                    }
                }
            });
        state.project_open = open;
    }
    if state.settings_open {
        let mut open = true;
        let mut draft = state
            .settings_draft
            .take()
            .unwrap_or_else(|| state.settings.current.clone());
        egui::Window::new("Vídeo e áudio")
            .open(&mut open)
            .default_width(530.)
            .show(ctx, |ui| {
                ui.heading("Gráficos");
                ui.weak(format!(
                    "{} · {}",
                    state.graphics_status.gpu, state.graphics_status.backend
                ));
                ui.horizontal(|ui| {
                    ui.label("Resolução");
                    ui.add(egui::DragValue::new(&mut draft.width).range(640..=7680));
                    ui.add(egui::DragValue::new(&mut draft.height).range(360..=4320));
                });
                ui.checkbox(&mut draft.vsync, "VSync");
                ui.checkbox(&mut draft.shadows, "Sombras");
                graphics_controls(
                    ui,
                    &mut draft.graphics,
                    &state.graphics_status,
                    state.standalone,
                );
                ui.separator();
                ui.heading("Áudio");
                for (label, v) in [
                    ("Geral", &mut draft.volumes.master),
                    ("Passos", &mut draft.volumes.footsteps),
                    ("Objetos", &mut draft.volumes.objects),
                    ("Música", &mut draft.volumes.music),
                    ("Interface", &mut draft.volumes.interface),
                ] {
                    ui.add(egui::Slider::new(v, 0. ..=1.).text(label));
                }
                if ui.button("Aplicar e testar · 15 s").clicked()
                    && let Err(e) = state
                        .settings
                        .apply_with_timeout(draft.clone(), std::time::Duration::from_secs(15))
                {
                    state.log(e.to_string());
                }
            });
        state.settings_open = open;
        state.settings_draft = open.then_some(draft);
    }
    if state.settings.pending() {
        egui::Window::new("Manter configurações?")
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(format!(
                    "Restaurar automaticamente em {} s",
                    state.settings.remaining.as_secs() + 1
                ));
                ui.horizontal(|ui| {
                    if ui.button("Confirmar").clicked() {
                        let _ = state.settings.confirm();
                        if let Err(error) =
                            io::atomic_write(&state.settings_path, &state.settings.current)
                        {
                            state.log(error.to_string());
                        }
                    }
                    if ui.button("Restaurar").clicked() {
                        state.settings.rollback();
                    }
                });
            });
    }
}
fn graphics_controls(
    ui: &mut egui::Ui,
    graphics: &mut tdark_core::graphics::GraphicsSettings,
    status: &crate::graphics::GraphicsStatus,
    standalone: bool,
) {
    use tdark_core::graphics::GraphicsBackend as Backend;
    egui::ComboBox::from_id_salt("graphics-backend")
        .selected_text(format!("API do jogo · {:?}", graphics.backend))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut graphics.backend, Backend::Auto, "Automática");
            ui.selectable_value(&mut graphics.backend, Backend::Vulkan, "Vulkan");
            if cfg!(target_os = "windows") {
                ui.selectable_value(&mut graphics.backend, Backend::DirectX12, "DirectX 12");
            }
            if cfg!(target_os = "macos") {
                ui.selectable_value(&mut graphics.backend, Backend::Metal, "Metal");
            }
        });
    ui.weak(if standalone {
        "Trocar a API exige reiniciar esta janela do jogo."
    } else {
        "Use API do Game para executar na aba Game sem reiniciar o editor."
    });
    if !status.ray_tracing_available && !status.ray_tracing_missing_features.is_empty() {
        ui.colored_label(
            egui::Color32::LIGHT_YELLOW,
            "Este backend ainda não fornece todos os recursos exigidos pelo renderer de raios.",
        );
        ui.collapsing("Detalhes do backend", |ui| {
            ui.monospace(&status.ray_tracing_missing_features);
        });
    }
    use tdark_core::graphics::{
        RayTracing as RT, Reconstruction as R, ReconstructionQuality as Q, ShadowQuality as S,
    };
    egui::ComboBox::from_id_salt("reconstruction")
        .selected_text(format!("Reconstrução · {:?}", graphics.reconstruction))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut graphics.reconstruction, R::Off, "Resolução nativa");
            ui.selectable_value(
                &mut graphics.reconstruction,
                R::Auto,
                "Automática · DLSS / FSR",
            );
            ui.add_enabled_ui(status.dlss_available, |ui| {
                ui.selectable_value(&mut graphics.reconstruction, R::Dlss, "NVIDIA DLSS");
            });
            ui.add_enabled_ui(status.fsr_available, |ui| {
                ui.selectable_value(&mut graphics.reconstruction, R::Fsr, "AMD FSR 3.1");
            });
        });
    ui.collapsing("Reflexos sem Ray Tracing",|ui|{
        ui.checkbox(&mut graphics.raster_reflections.ssr,"SSR · conteúdo visível na tela");
        ui.checkbox(&mut graphics.raster_reflections.planar,"Reflexos planares · espelhos configurados");
        ui.checkbox(&mut graphics.raster_reflections.probes,"Probes locais · capturas da cena");
        ui.add(egui::Slider::new(&mut graphics.raster_reflections.planar_scale,0.1..=1.).text("Resolução planar"));
        ui.add(egui::Slider::new(&mut graphics.raster_reflections.probe_resolution,64..=1024).text("Probe · px por face"));
        ui.weak("Planos capturam fora da câmera. SSR e probes são aproximações; probes atualizam uma face por quadro.");
    });
    egui::ComboBox::from_id_salt("reconstruction-quality")
        .selected_text(format!("Qualidade · {:?}", graphics.reconstruction_quality))
        .show_ui(ui, |ui| {
            for (value, label) in [
                (Q::NativeAa, "Native AA / DLAA"),
                (Q::Quality, "Qualidade"),
                (Q::Balanced, "Equilibrado"),
                (Q::Performance, "Desempenho"),
                (Q::UltraPerformance, "Ultra desempenho"),
            ] {
                ui.selectable_value(&mut graphics.reconstruction_quality, value, label);
            }
        });
    egui::ComboBox::from_id_salt("frame-generation")
        .selected_text(format!(
            "Geração de quadros · {:?}",
            graphics.frame_generation
        ))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut graphics.frame_generation, R::Off, "Desligada");
            ui.selectable_value(&mut graphics.frame_generation, R::Auto, "Automática · 2×");
            ui.add_enabled_ui(status.dlss_frame_generation_available, |ui| {
                ui.selectable_value(
                    &mut graphics.frame_generation,
                    R::Dlss,
                    "DLSS Frame Generation 2×",
                );
            });
            ui.add_enabled_ui(status.fsr_available, |ui| {
                ui.selectable_value(
                    &mut graphics.frame_generation,
                    R::Fsr,
                    "FSR Frame Generation 2×",
                );
            });
        });
    ui.weak("Quadros gerados suavizam o movimento; não aumentam a frequência da simulação.");
    egui::ComboBox::from_id_salt("ray-tracing")
        .selected_text(format!("Ray tracing · {:?}", graphics.ray_tracing))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut graphics.ray_tracing, RT::Off, "Desligado · raster");
            ui.add_enabled_ui(status.ray_tracing_available, |ui| {
                ui.selectable_value(
                    &mut graphics.ray_tracing,
                    RT::Realtime,
                    "Iluminação, sombras e reflexos · tempo real",
                );
                ui.selectable_value(
                    &mut graphics.ray_tracing,
                    RT::Reference,
                    "Path tracing de referência · acumulação",
                );
            });
        });
    if graphics.ray_tracing == RT::Realtime {
        use tdark_core::graphics::RayTracingQuality as RQ;
        egui::ComboBox::from_id_salt("ray-tracing-quality")
            .selected_text(format!("Qualidade RT · {:?}", graphics.ray_tracing_quality))
            .show_ui(ui, |ui| {
                for (quality, label) in [
                    (RQ::Performance, "Desempenho · 1 amostra, 4 reflexões"),
                    (RQ::High, "Alta · ReSTIR, 4 amostras, 6 reflexões"),
                    (RQ::Ultra, "Ultra · ReSTIR, 8 amostras, 8 reflexões"),
                ] {
                    ui.selectable_value(&mut graphics.ray_tracing_quality, quality, label);
                }
            });
        ui.weak("Alta e Ultra reutilizam amostras entre quadros para reduzir ruído.");
    }
    if graphics.ray_tracing == RT::Reference {
        ui.checkbox(
            &mut graphics.path_tracing_denoise,
            "Reduzir ruído · filtro de geometria e luminância",
        );
        ui.weak("4 amostras por quadro. A acumulação mantém os dados originais; o filtro atua na exibição.");
        ui.weak("Para convergir, mantenha a câmera imóvel e pause a simulação.");
    }
    egui::ComboBox::from_id_salt("shadow-quality")
        .selected_text(format!("Sombras raster · {:?}", graphics.shadow_quality))
        .show_ui(ui, |ui| {
            for (value, label) in [
                (S::Medium, "Média · 2048"),
                (S::High, "Alta · 4096"),
                (S::Ultra, "Ultra · 8192"),
            ] {
                ui.selectable_value(&mut graphics.shadow_quality, value, label);
            }
        });
    ui.add(egui::Slider::new(&mut graphics.sharpness, 0. ..=1.).text("Nitidez"));
    ui.add_enabled(
        !status.auto_exposure_active,
        egui::Slider::new(&mut graphics.exposure_ev100, -6. ..=20.).text("Exposição fixa · EV100"),
    );
    if status.auto_exposure_active {
        ui.weak("Exposição adaptativa ativa no projeto.");
    }
    ui.checkbox(&mut graphics.bloom, "Bloom HDR");
    ui.weak(format!(
        "DLSS: {} · FSR: {} · RT: {}",
        if status.dlss_available {
            "disponível"
        } else {
            "indisponível"
        },
        if status.fsr_available {
            "disponível"
        } else {
            "indisponível"
        },
        if status.ray_tracing_available {
            "disponível"
        } else {
            "indisponível"
        }
    ));
    if !status.note.is_empty() {
        ui.label(&status.note);
    }
}
pub fn runtime_ui(state: &mut EditorState, ctx: &mut egui::Context) {
    theme(ctx);
    if state.metrics_open {
        egui::Window::new("Desempenho · Alt+Shift+F3").show(ctx,|ui|{
            let dt=state.frame_times.iter().sum::<f32>()/state.frame_times.len().max(1) as f32;
            ui.monospace(format!("FPS loop {:.1}\nRAM {:.1} MiB\nGPU: {}\nReconstrução: {}\nFrame Generation: {}\nRay tracing: {}\nQuadros renderizados / gerados: {} / {}",1000./dt.max(0.01),state.memory as f64/1048576.,state.graphics_status.gpu,
                state.graphics_status.upscaling_requested,state.graphics_status.frame_generation_requested,state.graphics_status.ray_tracing_active,
                state.graphics_status.frames_rendered,state.graphics_status.frames_generated));
            if let Some(fps) = state.graphics_status.fps_presented {ui.monospace(format!("Apresentações à janela: {fps:.1} FPS"));}
        });
    }
    egui::Area::new("controls".into())
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0., -20.))
        .show(ctx, |ui| {
            ui.label("WASD  mover     Espaço  pular     E  interagir     Esc  configurações");
        });
    if state.settings_open || state.settings.pending() {
        windows(state, ctx);
    }
    state.viewport = ctx.content_rect();
    state.viewport_layer = egui::LayerId::background();
    game_overlay(state, ctx);
}

fn import_gltf(state: &mut EditorState, path: std::path::PathBuf) {
    match gltf::Gltf::open(&path) {
        Ok(g) => {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let dest = crate::asset_browser::root(&state.project_dir).join(&name);
            let result = (|| -> Result<(), String> {
                std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
                std::fs::copy(&path, &dest).map_err(|e| e.to_string())?;
                // Preserve local buffer and image dependencies; reject traversal outside the source directory.
                for uri in g
                    .buffers()
                    .filter_map(|b| match b.source() {
                        gltf::buffer::Source::Uri(u) => Some(u),
                        _ => None,
                    })
                    .chain(g.images().filter_map(|i| match i.source() {
                        gltf::image::Source::Uri { uri, .. } => Some(uri),
                        _ => None,
                    }))
                {
                    if uri.starts_with("data:") {
                        continue;
                    }
                    let relative = std::path::Path::new(uri);
                    if relative.is_absolute()
                        || relative
                            .components()
                            .any(|c| matches!(c, std::path::Component::ParentDir))
                    {
                        return Err("Dependência glTF fora do diretório de origem".into());
                    }
                    let target = dest.parent().unwrap().join(relative);
                    if let Some(p) = target.parent() {
                        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
                    }
                    std::fs::copy(path.parent().unwrap().join(relative), target)
                        .map_err(|e| e.to_string())?;
                }
                Ok(())
            })();
            if let Err(e) = result {
                state.log(e);
                return;
            }
            let bones = g
                .skins()
                .flat_map(|s| {
                    s.joints()
                        .map(|j| j.name().unwrap_or("bone").to_string())
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            let mut e = SceneEntity::primitive(Primitive::Cube, bevy::prelude::Vec3::ZERO);
            e.name = name.clone();
            e.mesh = None;
            e.collider = None;
            e.gltf_asset = Some(name);
            if !bones.is_empty() {
                e.ragdoll = Some(crate::rig::suggest(&g));
            }
            let durations = match crate::animation::clip_durations(&g, path.parent().unwrap()) {
                Ok(durations) => durations,
                Err(error) => {
                    state.log(error);
                    return;
                }
            };
            let preferred = g
                .animations()
                .find(|a| {
                    a.name()
                        .is_some_and(|n| n.to_ascii_lowercase().contains("walk"))
                        && durations[a.index()] > 0.
                })
                .map(|a| a.index())
                .or_else(|| durations.iter().position(|d| *d > 0.))
                .or_else(|| (!durations.is_empty()).then_some(0));
            if let Some(clip) = preferred {
                let duration = durations[clip];
                e.animator = Some(tdark_core::scene::Animator {
                    asset: e.gltf_asset.clone().unwrap(),
                    clip,
                    speed: if duration > 0. { 1. } else { 0. },
                    duration_seconds: duration.max(tdark_core::physics::FIXED_DT),
                    once: false,
                    restart: 0,
                    foot_markers: if duration > 0. {
                        vec![duration * 0.25, duration * 0.75]
                    } else {
                        vec![]
                    },
                });
            }
            state.checkpoint();
            state.selected = Some(e.id);
            state.active_scene_mut().entities.push(e);
            state.dirty = true;
            state.log(format!(
                "glTF importado · {} skins · {} clipes",
                g.skins().count(),
                g.animations().count()
            ));
            if !durations.is_empty() {
                state.log("Marcadores de contato sugeridos; ajuste no inspetor ao clip importado");
            }
        }
        Err(e) => state.log(format!("Falha ao importar glTF: {e}")),
    }
}
