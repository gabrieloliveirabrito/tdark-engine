use crate::state::EditorState;
use bevy::{prelude::*, window::PrimaryWindow};
use bevy_egui::egui;
use tdark_core::{
    surface::{SurfaceIndex, SurfaceRef},
    terrain::SculptMode,
    vegetation::{self, VegetationLayer},
};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Tool {
    #[default]
    Raise,
    Lower,
    Smooth,
    Flatten,
    Hole,
    Restore,
    Soil,
    Vegetation,
    Erase,
}
impl Tool {
    fn label(self) -> &'static str {
        match self {
            Self::Raise => "Elevar",
            Self::Lower => "Rebaixar",
            Self::Smooth => "Suavizar",
            Self::Flatten => "Nivelar",
            Self::Hole => "Abrir buraco",
            Self::Restore => "Fechar buraco",
            Self::Soil => "Pintar solo",
            Self::Vegetation => "Pintar vegetação",
            Self::Erase => "Apagar vegetação",
        }
    }
}
#[derive(Default)]
pub struct BrushState {
    pub tool: Tool,
    pub layer: usize,
    pub soil: usize,
    pub density: f32,
    pub active_stroke: bool,
    pub last: Option<Vec3>,
    pub target: Option<SurfaceRef>,
    pub anchor: f32,
    pub preview: Option<(Vec3, Vec3, bool)>,
    pub message: String,
}
pub fn inspector(state: &mut EditorState, ui: &mut egui::Ui) {
    ui.checkbox(&mut state.terrain_tool, "Habilitar pincel no viewport");
    ui.horizontal_wrapped(|ui| {
        for tool in [
            Tool::Raise,
            Tool::Lower,
            Tool::Smooth,
            Tool::Flatten,
            Tool::Hole,
            Tool::Restore,
            Tool::Soil,
            Tool::Vegetation,
            Tool::Erase,
        ] {
            ui.selectable_value(&mut state.brush.tool, tool, tool.label());
        }
    });
    ui.add(egui::Slider::new(&mut state.brush_radius, 0.25..=24.).text("Raio · m"));
    ui.add(egui::Slider::new(&mut state.brush_strength, 0.01..=1.).text("Força"));
    ui.weak("Arraste para pintar. Shift inverte elevar/rebaixar. Um arraste = um desfazer.");
    if state.brush.tool == Tool::Soil {
        let stats = &state.graphics_status.terrain_materials;
        ui.label(format!(
            "Materiais: {} / {} setores prontos ? {} em preparo",
            stats.ready, stats.total, stats.pending
        ));
        if stats.loading {
            ui.weak("Carregando texturas?");
        }
        for error in &stats.errors {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        let before = state.active_scene().terrain.paint.clone();
        let mut next = before.clone();
        for (index, layer) in next.layers.iter_mut().enumerate() {
            ui.selectable_value(&mut state.brush.soil, index, &layer.name);
            ui.text_edit_singleline(&mut layer.name);
            ui.label("Cor / normal / roughness · caminhos relativos a Assets");
            ui.text_edit_singleline(&mut layer.base_color);
            ui.text_edit_singleline(&mut layer.normal);
            ui.text_edit_singleline(&mut layer.roughness);
            ui.add(
                egui::DragValue::new(&mut layer.tile_meters)
                    .range(0.1..=100.)
                    .prefix("Repetir · m "),
            );
        }
        if next.layers.len() < 4 && ui.button("+ Camada de solo").clicked() {
            next.layers.push(Default::default());
        }
        ui.add(
            egui::Slider::new(&mut next.bake_resolution, 64..=1024).text("Bake PBR · px por setor"),
        );
        if before != next {
            state.checkpoint();
            state.active_scene_mut().terrain.paint = next;
            state.dirty = true;
        }
    }
    if matches!(state.brush.tool, Tool::Vegetation | Tool::Erase) {
        let layers = state
            .active_scene()
            .vegetation
            .iter()
            .map(|l| (l.id, l.name.clone()))
            .collect::<Vec<_>>();
        egui::ComboBox::from_id_salt("vegetation-layer")
            .selected_text(
                layers
                    .get(state.brush.layer)
                    .map(|(_, name)| name.as_str())
                    .unwrap_or("Escolha uma camada"),
            )
            .show_ui(ui, |ui| {
                for (i, (_, name)) in layers.iter().enumerate() {
                    ui.selectable_value(&mut state.brush.layer, i, name);
                }
            });
        if ui.button("+ Camada a partir de catálogo…").clicked()
            && let Some(path) = rfd::FileDialog::new()
                .add_filter("Catálogo de espécies", &["json"])
                .pick_file()
        {
            match tdark_core::io::read::<Vec<vegetation::VegetationSpecies>>(&path) {
                Ok(species) => {
                    state.checkpoint();
                    let id = state
                        .active_scene()
                        .vegetation
                        .iter()
                        .map(|l| l.id)
                        .max()
                        .unwrap_or(0)
                        + 1;
                    state.active_scene_mut().vegetation.push(VegetationLayer {
                        id,
                        species,
                        ..Default::default()
                    });
                    state.brush.layer = state.active_scene().vegetation.len() - 1;
                    state.dirty = true;
                }
                Err(error) => state.log(error.to_string()),
            }
        }
        ui.add(egui::Slider::new(&mut state.brush.density, 0.1..=12.).text("Tufos / m²"));
        let layer_index = state.brush.layer;
        if let Some(layer) = state.active_scene().vegetation.get(layer_index) {
            let before = layer.clone();
            let mut next = before.clone();
            ui.checkbox(&mut next.enabled, "Camada visível");
            ui.text_edit_singleline(&mut next.name);
            ui.add(egui::DragValue::new(&mut next.seed).prefix("Semente "));
            for species in &mut next.species {
                ui.collapsing(species.name.clone(), |ui| {
                    ui.add(
                        egui::DragValue::new(&mut species.weight)
                            .range(0. ..=10.)
                            .prefix("Peso "),
                    );
                    for (label, value) in [
                        ("Escala mínima ", &mut species.scale[0]),
                        ("Altura · m ", &mut species.height),
                        ("Raio da base · m ", &mut species.root_radius),
                        ("Raio livre · m ", &mut species.clearance_radius),
                        ("Distância da borda · m ", &mut species.edge_distance),
                        ("Inclinação máxima · ° ", &mut species.max_slope),
                        ("Flexibilidade ", &mut species.flexibility),
                    ] {
                        ui.add(
                            egui::DragValue::new(value)
                                .range(0. ..=89.)
                                .speed(0.01)
                                .prefix(label),
                        );
                    }
                    species.scale[0] = species.scale[0].clamp(0.01, 20.);
                    species.height = species.height.max(0.01);
                    let minimum_scale = species.scale[0];
                    ui.add(
                        egui::DragValue::new(&mut species.scale[1])
                            .range(minimum_scale..=20.)
                            .prefix("Escala máxima "),
                    );
                    ui.checkbox(&mut species.allow_interior, "Permitir no piso de cavernas");
                    ui.horizontal(|ui| {
                        ui.label("Altitude · m");
                        ui.add(egui::DragValue::new(&mut species.altitude[0]));
                        ui.add(egui::DragValue::new(&mut species.altitude[1]));
                    });
                });
            }
            if before != next {
                state.checkpoint();
                state.active_scene_mut().vegetation[layer_index] = next;
                state.dirty = true;
            }
            if ui.button("Preencher superfície externa").clicked() {
                if before.surface != SurfaceRef::Terrain {
                    state.log("Use o pincel para preencher pisos internos, respeitando a superfície visível.");
                } else {
                    state.checkpoint();
                    let scene = state.active_scene().clone();
                    let half = scene.terrain.size as i32 / 2;
                    let density = state.brush.density;
                    let layer = &mut state.active_scene_mut().vegetation[layer_index];
                    for z in -half..half {
                        for x in -half..half {
                            if let Some(height) =
                                scene.terrain.surface_height(x as f32 + 0.5, z as f32 + 0.5)
                            {
                                layer.cells.insert(
                                    format!("{x}:{z}"),
                                    vegetation::VegetationCell {
                                        x,
                                        z,
                                        reference_height: height,
                                        density,
                                        reference_normal: Vec3::Y,
                                        allowed_candidates: u64::MAX,
                                    },
                                );
                            }
                        }
                    }
                    state.dirty = true;
                }
            }
        }
    }
    ui.label(&state.brush.message);
    ui.weak(&state.vegetation_summary);
}
pub fn input(
    mut state: ResMut<EditorState>,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<crate::view::SceneCamera>>,
    cache: Res<crate::foliage::FoliageCache>,
) {
    if !state.terrain_tool
        || state.session.is_some()
        || state.game_view
        || state.standalone
        || state.utility_window_open()
    {
        state.brush.preview = None;
        state.brush.active_stroke = false;
        return;
    }
    let painting = mouse.pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Left);
    if !painting {
        state.brush.active_stroke = false;
        state.brush.last = None;
        state.brush.target = None;
    }
    let Some(cursor) = window.cursor_position() else {
        return;
    };
    if !state.viewport.contains(egui::pos2(cursor.x, cursor.y)) {
        return;
    }
    let Ok((camera, transform)) = cameras.single() else {
        return;
    };
    let point =
        (cursor - Vec2::new(state.viewport.left(), state.viewport.top())) * window.scale_factor();
    let Ok(ray) = camera.viewport_to_world(transform, point) else {
        return;
    };
    let mut restored = None;
    if state.brush.tool == Tool::Restore {
        let mut scene = state.scene.clone();
        scene.terrain.holes.clear();
        restored = Some(scene);
    }
    let scene = restored.as_ref().unwrap_or(&state.scene);
    let index = cache.surfaces.as_ref();
    let fallback;
    let index = if let Some(index) = index {
        index
    } else {
        fallback = SurfaceIndex::build(scene);
        &fallback
    };
    let Some(mut hit) = index.raycast(scene, ray.origin, *ray.direction, 500., None) else {
        state.brush.preview = None;
        return;
    };
    let mut valid = true;
    let mut message = String::new();
    if matches!(state.brush.tool, Tool::Vegetation | Tool::Erase) {
        if let Some(species) = scene
            .vegetation
            .get(state.brush.layer)
            .and_then(|l| l.species.first())
        {
            if let Err(reason) = vegetation::validate_placement(scene, index, species, &hit, 1.) {
                valid = false;
                message = reason.label().into();
            }
        } else {
            valid = false;
            message = "Importe um catálogo de espécies".into();
        }
    }
    state.brush.preview = Some((hit.position, hit.normal, valid));
    state.brush.message = message;
    if !painting {
        return;
    }
    if !state.brush.active_stroke {
        state.checkpoint();
        state.brush.active_stroke = true;
        state.brush.target = Some(hit.surface.clone());
        state.brush.anchor = hit.position.y;
    }
    if state.brush.target.as_ref() != Some(&hit.surface) {
        return;
    }
    let continuous = matches!(
        state.brush.tool,
        Tool::Raise | Tool::Lower | Tool::Smooth | Tool::Flatten | Tool::Soil
    );
    if !continuous
        && state
            .brush
            .last
            .is_some_and(|last| last.distance(hit.position) < (state.brush_radius * 0.15).max(0.08))
    {
        return;
    }
    let radius = state.brush_radius;
    let spacing = (radius * 0.15).max(0.08);
    let previous = state.brush.last.unwrap_or(hit.position);
    let steps = (previous.distance(hit.position) / spacing)
        .ceil()
        .clamp(1., 64.) as usize;
    state.brush.last = Some(hit.position);
    let strength = state.brush_strength
        * if continuous {
            time.delta_secs().min(0.1) * 6. / steps as f32
        } else {
            1.
        };
    let destination = hit.position;
    for step in 1..=steps {
        hit.position = previous.lerp(destination, step as f32 / steps as f32);
        let layer_index = state.brush.layer;
        match state.brush.tool {
            Tool::Vegetation | Tool::Erase => {
                let erase = state.brush.tool == Tool::Erase;
                let density = state.brush.density;
                if layer_index >= state.scene.vegetation.len() {
                    return;
                }
                if state.scene.vegetation[layer_index].surface != hit.surface {
                    if erase {
                        if let Some(index) = state
                            .scene
                            .vegetation
                            .iter()
                            .rposition(|layer| layer.surface == hit.surface)
                        {
                            state.brush.layer = index;
                        } else {
                            return;
                        }
                    } else {
                        let mut layer = state.scene.vegetation[layer_index].clone();
                        layer.id = state
                            .scene
                            .vegetation
                            .iter()
                            .map(|l| l.id)
                            .max()
                            .unwrap_or(0)
                            + 1;
                        layer.surface = hit.surface.clone();
                        if let SurfaceRef::Mesh(id) = hit.surface {
                            layer.surface_pose = state.scene.world_matrix(id);
                        }
                        layer.cells.clear();
                        layer.name = format!("{} · superfície", layer.name);
                        state.scene.vegetation.push(layer);
                        state.brush.layer = state.scene.vegetation.len() - 1;
                    }
                }
                let i = state.brush.layer;
                let mut layer = state.scene.vegetation[i].clone();
                let to_world = if let SurfaceRef::Mesh(id) = hit.surface {
                    state.scene.world_matrix(id) * layer.surface_pose.inverse()
                } else {
                    Mat4::IDENTITY
                };
                let from_world = to_world.inverse();
                let mut authored_hit = hit.clone();
                authored_hit.position = from_world.transform_point3(hit.position);
                authored_hit.normal = to_world
                    .transpose()
                    .transform_vector3(hit.normal)
                    .normalize_or_zero();
                let authored_radius = radius
                    * from_world
                        .x_axis
                        .truncate()
                        .length()
                        .max(from_world.z_axis.truncate().length());
                vegetation::paint_filtered(
                    &mut layer,
                    &authored_hit,
                    authored_radius,
                    density,
                    erase,
                    |point| {
                        let mut point = to_world.transform_point3(point);
                        if Vec2::new(point.x - hit.position.x, point.z - hit.position.z).length()
                            > radius
                        {
                            return false;
                        }
                        if hit.surface == SurfaceRef::Terrain {
                            let Some(y) = state.scene.terrain.surface_height(point.x, point.z)
                            else {
                                return false;
                            };
                            point.y = y;
                        }
                        let direction = point - ray.origin;
                        index
                            .raycast(
                                &state.scene,
                                ray.origin,
                                direction,
                                direction.length() + 0.05,
                                None,
                            )
                            .is_some_and(|visible| {
                                visible.surface == hit.surface
                                    && visible.position.distance(point) < 0.08
                            })
                    },
                );
                state.scene.vegetation[i] = layer;
            }
            Tool::Soil => {
                let layer = state.brush.soil;
                tdark_core::terrain::paint(
                    &mut state.scene.terrain,
                    hit.position,
                    radius,
                    strength,
                    layer,
                );
            }
            tool => {
                if hit.surface != SurfaceRef::Terrain {
                    return;
                }
                let reverse = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
                let mode = match tool {
                    Tool::Raise if reverse => SculptMode::Lower,
                    Tool::Lower if reverse => SculptMode::Raise,
                    Tool::Raise => SculptMode::Raise,
                    Tool::Lower => SculptMode::Lower,
                    Tool::Smooth => SculptMode::Smooth,
                    Tool::Flatten => SculptMode::Flatten,
                    Tool::Hole => SculptMode::Hole,
                    Tool::Restore => SculptMode::Restore,
                    _ => return,
                };
                if tool == Tool::Flatten {
                    hit.position.y = state.brush.anchor;
                }
                tdark_core::terrain::brush(
                    &mut state.scene.terrain,
                    hit.position,
                    radius,
                    strength,
                    mode,
                );
            }
        }
    }
    state.dirty = true;
}
pub fn gizmos(state: Res<EditorState>, mut gizmos: Gizmos) {
    if let Some((position, normal, valid)) = state.brush.preview
        && state.terrain_tool
    {
        if matches!(state.brush.tool, Tool::Vegetation | Tool::Erase) {
            if let Some(species) = state
                .active_scene()
                .vegetation
                .get(state.brush.layer)
                .and_then(|l| l.species.first())
            {
                let color = if valid {
                    Color::srgb(0.2, 0.95, 0.5)
                } else {
                    Color::srgb(1., 0.2, 0.15)
                };
                gizmos.cube(
                    Transform::from_translation(position + Vec3::Y * species.height * 0.5)
                        .with_scale(Vec3::new(
                            species.clearance_radius * 2.,
                            species.height,
                            species.clearance_radius * 2.,
                        )),
                    color,
                );
                gizmos.circle(
                    Isometry3d::new(
                        position + Vec3::Y * 0.03,
                        Quat::from_rotation_arc(Vec3::Z, normal),
                    ),
                    species.root_radius + species.edge_distance,
                    color,
                );
            }
        }
        gizmos.circle(
            Isometry3d::new(
                position + normal * 0.025,
                Quat::from_rotation_arc(Vec3::Z, normal),
            ),
            state.brush_radius,
            if valid {
                Color::srgb(0.2, 0.95, 0.5)
            } else {
                Color::srgb(1., 0.2, 0.15)
            },
        );
    }
}
