//! Offline asset preparation. Publishing the prefab is the final atomic step.
use crate::{asset_browser, importer, state::EditorState};
use base64::Engine;
use bevy::prelude::*;
use bevy_egui::egui;
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Mutex, mpsc},
};
use tdark_core::{
    fracture::{FractureMesh, Triangle, Vertex},
    geometry::MeshData,
    prefab::Prefab,
    scene::{BodyKind, Primitive, SceneEntity},
};

#[derive(Resource, Default)]
struct Job(Option<Mutex<mpsc::Receiver<Result<PathBuf, String>>>>);
pub fn install(app: &mut App) {
    app.init_resource::<Job>().add_systems(Update, update);
}
fn update(mut state: ResMut<EditorState>, mut job: ResMut<Job>) {
    if let Some(receive) = &job.0 {
        let reply = receive.lock().ok().map(|receive| receive.try_recv());
        match reply {
            Some(Ok(result)) => {
                state.fracture_busy = false;
                job.0 = None;
                match result {
                    Ok(path) => state.log(format!("Prefab fraturado salvo: {}", path.display())),
                    Err(error) => state.log(format!("Não foi possível fraturar: {error}")),
                }
            }
            Some(Err(mpsc::TryRecvError::Disconnected)) => {
                state.fracture_busy = false;
                job.0 = None;
                state.log("A preparação da fratura foi interrompida");
            }
            _ => {}
        }
    }
    let Some(id) = state.fracture_request.take() else {
        return;
    };
    if job.0.is_some() || state.session.is_some() || state.standalone {
        return;
    }
    let prefab = match Prefab::capture(state.active_scene(), id) {
        Ok(prefab) => prefab,
        Err(error) => {
            state.log(error);
            return;
        }
    };
    let assets = asset_browser::root(&state.project_dir);
    let (send, receive) = mpsc::channel();
    job.0 = Some(Mutex::new(receive));
    state.fracture_busy = true;
    std::thread::spawn(move || {
        let _ = send.send(prepare_prefab(prefab, &assets));
    });
}

pub fn inspector(state: &mut EditorState, entity: &mut SceneEntity, ui: &mut egui::Ui) {
    if entity.mesh.is_none() && entity.gltf_asset.is_none() {
        return;
    }
    let mut enabled = entity.destructible.is_some();
    let prepared = entity
        .destructible
        .as_ref()
        .is_some_and(|config| !config.fragments.is_empty());
    if ui
        .add_enabled(
            !prepared,
            egui::Checkbox::new(&mut enabled, "Preparar destruição"),
        )
        .on_hover_text(
            "Em um prefab preparado, edite as peças ou crie uma nova versão a partir do original.",
        )
        .changed()
    {
        if enabled {
            entity.destructible = Some(Default::default());
        } else if entity
            .destructible
            .as_ref()
            .is_some_and(|config| config.fragments.is_empty())
        {
            entity.destructible = None;
        }
    }
    let Some(config) = &mut entity.destructible else {
        return;
    };
    ui.horizontal(|ui| {
        ui.label("Vida estrutural");
        ui.add(egui::DragValue::new(&mut config.health).range(0. ..=1_000_000.));
    });
    ui.horizontal(|ui| {
        ui.label("Multiplicador de tiros");
        ui.add(
            egui::DragValue::new(&mut config.bullet_multiplier)
                .speed(0.1)
                .range(0. ..=1000.),
        );
    });
    ui.horizontal(|ui| {
        ui.label("Resistência a impacto · J");
        ui.add(egui::DragValue::new(&mut config.impact_threshold_j).range(0. ..=1_000_000.));
    });
    ui.horizontal(|ui| {
        ui.label("Dano por joule excedente");
        ui.add(
            egui::DragValue::new(&mut config.impact_damage_per_j)
                .speed(0.1)
                .range(0. ..=1000.),
        );
    });
    ui.checkbox(
        &mut config.character_impacts,
        "Permitir dano por impacto de personagens",
    );
    ui.add_enabled_ui(config.fragments.is_empty(), |ui| {
        ui.add(egui::Slider::new(&mut config.pieces, 2..=128).text("Partes"));
        ui.horizontal(|ui| {
            ui.label("Semente");
            ui.add(egui::DragValue::new(&mut config.seed));
        });
        ui.horizontal(|ui| {
            ui.label("Material interno");
            ui.color_edit_button_rgb(&mut config.interior_color);
        });
    });
    let available = !state.fracture_busy
        && state.session.is_none()
        && config.fragments.is_empty()
        && entity.animator.is_none();
    if ui.add_enabled(available,egui::Button::new("Fraturar mesh"))
        .on_hover_text("Cria um prefab com peças filhas montadas. Requer malha estática fechada; o original é preservado.")
        .clicked() {state.fracture_request=Some(entity.id);}
    if state.fracture_busy {
        ui.spinner();
        ui.label("Preparando prefab…");
    }
    if !config.fragments.is_empty() {
        let mut preview = state.fracture_preview == Some(entity.id);
        if ui
            .checkbox(&mut preview, "Mostrar peças no Scene")
            .changed()
        {
            state.fracture_preview = preview.then_some(entity.id);
        }
        ui.weak("Prefab preparado. As peças só recebem física independente no runtime.");
    }
    if entity.animator.is_some() {
        ui.weak("Para fraturar um rig, exporte primeiro uma pose como malha estática.");
    }
}

struct Source {
    mesh: FractureMesh,
    document: Value,
    images: Vec<(String, Vec<u8>)>,
}
fn primitive_source(entity: &SceneEntity) -> Result<Source, String> {
    if entity.surface_mesh.as_ref().is_some_and(|mesh| mesh.render) {
        return Err(
            "Exporte a superfície autoral como modelo estático fechado antes de fraturar".into(),
        );
    }
    let renderer = entity.mesh.as_ref().ok_or("Objeto sem geometria")?;
    if renderer
        .color
        .iter()
        .chain(&renderer.emissive)
        .any(|value| !value.is_finite() || !(0. ..=1.).contains(value))
        || !renderer.metallic.is_finite()
        || !(0. ..=1.).contains(&renderer.metallic)
        || !renderer.roughness.is_finite()
        || !(0. ..=1.).contains(&renderer.roughness)
    {
        return Err("Material da primitiva fora dos limites glTF; preserve o HDR exportando um modelo com extensão de emissividade".into());
    }
    let data = MeshData::primitive(renderer.primitive, renderer.tessellation);
    let mut mesh = FractureMesh::default();
    for indices in data.indices.chunks_exact(3) {
        let vertices = [indices[0], indices[1], indices[2]].map(|i| {
            let i = i as usize;
            Vertex {
                position: tdark_core::math::Vec3::from_array(data.positions[i]),
                normal: tdark_core::math::Vec3::from_array(data.normals[i]),
                uv: tdark_core::math::Vec2::from_array(data.uvs[i]),
                uv1: tdark_core::math::Vec2::ZERO,
                tangent: tdark_core::math::Vec4::from_array(data.tangents[i]),
                color: tdark_core::math::Vec4::ONE,
            }
        });
        let [a, b, c] = vertices.map(|v| v.position);
        if (b - a).cross(c - a).length_squared() > 1e-16 {
            mesh.triangles.push(Triangle {
                vertices,
                material: 0,
            });
        }
    }
    Ok(Source {
        mesh,
        images: vec![],
        document: json!({"materials":[{
            "pbrMetallicRoughness":{"baseColorFactor":[renderer.color[0],renderer.color[1],renderer.color[2],1.],
            "metallicFactor":renderer.metallic,"roughnessFactor":renderer.roughness},"emissiveFactor":renderer.emissive
        }]}),
    })
}
fn model_source(path: &Path) -> Result<Source, String> {
    importer::validate_geometry(path)?;
    let gltf = gltf::Gltf::open(path).map_err(|e| e.to_string())?;
    let base = path.parent().ok_or("Diretório do modelo ausente")?;
    let buffers = gltf::import_buffers(&gltf.document, Some(base), gltf.blob.clone())
        .map_err(|e| e.to_string())?;
    let mut document = serde_json::to_value(gltf.document.as_json()).map_err(|e| e.to_string())?;
    if document.get("materials").is_none() {
        document["materials"] = json!([]);
    }
    let materials = document["materials"]
        .as_array_mut()
        .ok_or("Materiais do modelo ausentes")?;
    let default_material = materials.len() as u32;
    materials.push(json!({}));
    let mut mesh = FractureMesh::default();
    fn walk(
        node: gltf::Node<'_>,
        parent: tdark_core::math::Mat4,
        buffers: &[gltf::buffer::Data],
        output: &mut FractureMesh,
        default_material: u32,
    ) -> Result<(), String> {
        use tdark_core::math::{Mat3, Mat4, Vec2, Vec3, Vec4};
        let matrix = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        let linear = Mat3::from_mat4(matrix);
        if !linear.determinant().is_finite() || linear.determinant().abs() < 1e-10 {
            return Err("Transformação singular no modelo".into());
        }
        let normals_matrix = linear.inverse().transpose();
        if node.skin().is_some() {
            return Err("Fratura exige malha estática, sem skinning".into());
        }
        if let Some(mesh) = node.mesh() {
            for primitive in mesh.primitives() {
                if primitive.mode() != gltf::mesh::Mode::Triangles
                    || primitive.morph_targets().len() > 0
                {
                    return Err(
                        "Converta a geometria em triângulos estáticos antes de fraturar".into(),
                    );
                }
                if primitive
                    .attributes()
                    .any(|(semantic, _)| matches!(semantic,gltf::Semantic::TexCoords(set) if set>1))
                {
                    return Err(
                        "A fratura suporta dois canais UV; o original foi preservado".into(),
                    );
                }
                let reader = primitive.reader(|buffer| Some(&buffers[buffer.index()].0[..]));
                let positions = reader
                    .read_positions()
                    .ok_or("Posições ausentes")?
                    .map(|p| matrix.transform_point3(Vec3::from_array(p)))
                    .collect::<Vec<_>>();
                let normals = reader.read_normals().map(|it| {
                    it.map(|n| (normals_matrix * Vec3::from_array(n)).normalize_or_zero())
                        .collect::<Vec<_>>()
                });
                let uvs = reader
                    .read_tex_coords(0)
                    .map(|it| it.into_f32().collect::<Vec<_>>());
                let uv1 = reader
                    .read_tex_coords(1)
                    .map(|it| it.into_f32().collect::<Vec<_>>());
                let tangents = reader.read_tangents().map(|it| it.collect::<Vec<_>>());
                let colors = reader
                    .read_colors(0)
                    .map(|it| it.into_rgba_f32().collect::<Vec<_>>());
                let indices = reader
                    .read_indices()
                    .map(|it| it.into_u32().collect::<Vec<_>>())
                    .unwrap_or_else(|| (0..positions.len() as u32).collect());
                if indices.len() % 3 != 0 {
                    return Err("Quantidade de índices incompatível com triângulos".into());
                }
                for ids in indices.chunks_exact(3) {
                    let mut ids = [ids[0] as usize, ids[1] as usize, ids[2] as usize];
                    if linear.determinant() < 0. {
                        ids.swap(1, 2);
                    }
                    let [a, b, c] = ids.map(|i| positions[i]);
                    let face = (b - a).cross(c - a).normalize_or_zero();
                    if face == Vec3::ZERO {
                        continue;
                    }
                    let vertices = ids.map(|i| {
                        let normal = normals.as_ref().map(|v| v[i]).unwrap_or(face);
                        let tangent = tangents
                            .as_ref()
                            .map(|values| {
                                let t = Vec4::from_array(values[i]);
                                let direction = linear * t.truncate();
                                (direction - normal * direction.dot(normal))
                                    .normalize_or_zero()
                                    .extend(t.w * linear.determinant().signum())
                            })
                            .unwrap_or_else(|| {
                                normal
                                    .cross(if normal.y.abs() < 0.9 {
                                        Vec3::Y
                                    } else {
                                        Vec3::X
                                    })
                                    .normalize_or_zero()
                                    .extend(1.)
                            });
                        Vertex {
                            position: positions[i],
                            normal,
                            uv: uvs
                                .as_ref()
                                .map(|v| Vec2::from_array(v[i]))
                                .unwrap_or_default(),
                            uv1: uv1
                                .as_ref()
                                .map(|v| Vec2::from_array(v[i]))
                                .unwrap_or_default(),
                            tangent,
                            color: colors
                                .as_ref()
                                .map(|v| Vec4::from_array(v[i]))
                                .unwrap_or(Vec4::ONE),
                        }
                    });
                    output.triangles.push(Triangle {
                        vertices,
                        material: primitive
                            .material()
                            .index()
                            .map(|i| i as u32)
                            .unwrap_or(default_material),
                    });
                }
            }
        }
        for child in node.children() {
            walk(child, matrix, buffers, output, default_material)?;
        }
        Ok(())
    }
    let scene = gltf.scenes().next().ok_or("Modelo sem cena")?;
    for node in scene.nodes() {
        walk(
            node,
            tdark_core::math::Mat4::IDENTITY,
            &buffers,
            &mut mesh,
            default_material,
        )?;
    }
    let mut images = vec![];
    for image in gltf.images() {
        let (bytes, mime) = match image.source() {
            gltf::image::Source::View { view, mime_type } => (
                buffers[view.buffer().index()].0[view.offset()..view.offset() + view.length()]
                    .to_vec(),
                mime_type.to_owned(),
            ),
            gltf::image::Source::Uri { uri, mime_type } => {
                if let Some(data) = uri.strip_prefix("data:") {
                    let (header, data) = data.split_once(',').ok_or("Imagem data URI inválida")?;
                    if !header.ends_with(";base64") {
                        return Err("Imagem data URI sem base64".into());
                    }
                    (
                        base64::engine::general_purpose::STANDARD
                            .decode(data)
                            .map_err(|e| e.to_string())?,
                        header.trim_end_matches(";base64").to_owned(),
                    )
                } else {
                    let relative = percent_encoding::percent_decode_str(uri)
                        .decode_utf8()
                        .map_err(|e| e.to_string())?;
                    if Path::new(relative.as_ref()).is_absolute()
                        || relative.contains(':')
                        || relative.split(['/', '\\']).any(|part| part == "..")
                    {
                        return Err("Imagem fora da pasta do modelo".into());
                    }
                    let mime = mime_type.map(str::to_owned).unwrap_or_else(|| {
                        if relative.to_lowercase().ends_with(".png") {
                            "image/png".into()
                        } else {
                            "image/jpeg".into()
                        }
                    });
                    (
                        std::fs::read(base.join(relative.as_ref())).map_err(|e| e.to_string())?,
                        mime,
                    )
                }
            }
        };
        let extension = match mime.as_str() {
            "image/png" => "png",
            "image/jpeg" => "jpg",
            _ => return Err(format!("Textura {mime} não suportada pela preparação")),
        };
        let name = format!("image-{}.{extension}", image.index());
        document["images"][image.index()] = json!({"uri":name});
        images.push((name, bytes));
    }
    Ok(Source {
        mesh,
        document,
        images,
    })
}

fn attribute<const N: usize>(
    values: &[[f32; N]],
    kind: &str,
    binary: &mut Vec<u8>,
    views: &mut Vec<Value>,
    accessors: &mut Vec<Value>,
    bounds: bool,
) -> usize {
    let offset = binary.len();
    for value in values.iter().flatten() {
        binary.extend(value.to_le_bytes());
    }
    let view = views.len();
    views.push(json!({"buffer":0,"byteOffset":offset,"byteLength":binary.len()-offset}));
    let mut accessor =
        json!({"bufferView":view,"componentType":5126,"count":values.len(),"type":kind});
    if bounds {
        accessor["min"] = json!(
            (0..N)
                .map(|i| values.iter().map(|v| v[i]).fold(f32::INFINITY, f32::min))
                .collect::<Vec<_>>()
        );
        accessor["max"] = json!(
            (0..N)
                .map(|i| values
                    .iter()
                    .map(|v| v[i])
                    .fold(f32::NEG_INFINITY, f32::max))
                .collect::<Vec<_>>()
        );
    }
    let index = accessors.len();
    accessors.push(accessor);
    index
}
fn export_part(
    mesh: &FractureMesh,
    center: tdark_core::math::Vec3,
    source: &Value,
    buffer_name: &str,
) -> (Value, Vec<u8>) {
    let mut binary = vec![];
    let mut views = vec![];
    let mut accessors = vec![];
    let mut primitives = vec![];
    let mut groups: BTreeMap<u32, Vec<Vertex>> = BTreeMap::new();
    for triangle in &mesh.triangles {
        groups
            .entry(triangle.material)
            .or_default()
            .extend(triangle.vertices);
    }
    for (material, vertices) in groups {
        let positions = vertices
            .iter()
            .map(|v| (v.position - center).to_array())
            .collect::<Vec<_>>();
        let normals = vertices
            .iter()
            .map(|v| v.normal.to_array())
            .collect::<Vec<_>>();
        let uvs = vertices.iter().map(|v| v.uv.to_array()).collect::<Vec<_>>();
        let uv1 = vertices
            .iter()
            .map(|v| v.uv1.to_array())
            .collect::<Vec<_>>();
        let tangents = vertices
            .iter()
            .map(|v| v.tangent.to_array())
            .collect::<Vec<_>>();
        let colors = vertices
            .iter()
            .map(|v| v.color.to_array())
            .collect::<Vec<_>>();
        let p = attribute(
            &positions,
            "VEC3",
            &mut binary,
            &mut views,
            &mut accessors,
            true,
        );
        let n = attribute(
            &normals,
            "VEC3",
            &mut binary,
            &mut views,
            &mut accessors,
            false,
        );
        let uv = attribute(&uvs, "VEC2", &mut binary, &mut views, &mut accessors, false);
        let uv1 = attribute(&uv1, "VEC2", &mut binary, &mut views, &mut accessors, false);
        let t = attribute(
            &tangents,
            "VEC4",
            &mut binary,
            &mut views,
            &mut accessors,
            false,
        );
        let color = attribute(
            &colors,
            "VEC4",
            &mut binary,
            &mut views,
            &mut accessors,
            false,
        );
        primitives.push(json!({"attributes":{"POSITION":p,"NORMAL":n,"TEXCOORD_0":uv,"TEXCOORD_1":uv1,"TANGENT":t,"COLOR_0":color},"material":material}));
    }
    let mut document = json!({"asset":{"version":"2.0","generator":"TDark offline fracture"},
        "buffers":[{"uri":buffer_name,"byteLength":binary.len()}],"bufferViews":views,"accessors":accessors,
        "meshes":[{"primitives":primitives}],"nodes":[{"mesh":0}],"scenes":[{"nodes":[0]}],"scene":0});
    if let Some(copyright) = source.get("asset").and_then(|asset| asset.get("copyright")) {
        document["asset"]["copyright"] = copyright.clone();
    }
    for field in [
        "materials",
        "textures",
        "images",
        "samplers",
        "extensionsUsed",
        "extensionsRequired",
    ] {
        if let Some(value) = source.get(field) {
            document[field] = value.clone();
        }
    }
    (document, binary)
}
struct Output {
    directory: PathBuf,
    files: Vec<PathBuf>,
    published: bool,
}
impl Output {
    fn write(&mut self, name: &str, bytes: &[u8]) -> Result<(), String> {
        let path = self.directory.join(name);
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|e| e.to_string())?;
        self.files.push(path);
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        if !self.published {
            for path in &self.files {
                let _ = std::fs::remove_file(path);
            }
            let _ = std::fs::remove_dir(&self.directory);
        }
    }
}
fn prepare_prefab(mut prefab: Prefab, assets: &Path) -> Result<PathBuf, String> {
    let root = prefab
        .entities
        .iter()
        .find(|e| e.id == prefab.root)
        .ok_or("Raiz ausente")?;
    if root.animator.is_some() {
        return Err("Exporte uma pose estática antes de fraturar".into());
    }
    let config = root
        .destructible
        .clone()
        .ok_or("Configure a destruição primeiro")?;
    if !config.fragments.is_empty() {
        return Err("Prefab já preparado".into());
    }
    let mut source = if root.mesh.is_some() {
        primitive_source(root)?
    } else if let Some(asset) = &root.gltf_asset {
        model_source(&assets.join(asset))?
    } else {
        return Err("Objeto sem geometria".into());
    };
    let interior = source.document["materials"]
        .as_array()
        .ok_or("Materiais ausentes")?
        .len() as u32;
    source.document["materials"].as_array_mut().unwrap().push(json!({"name":"Interior da fratura",
        "pbrMetallicRoughness":{"baseColorFactor":[config.interior_color[0],config.interior_color[1],config.interior_color[2],1.],"metallicFactor":0.,"roughnessFactor":0.9}}));
    let fragments =
        tdark_core::fracture::prepare(&source.mesh, config.pieces, config.seed, interior)?;
    let mass = root
        .rigid_body
        .as_ref()
        .map(|body| body.mass_kg)
        .unwrap_or(1.);
    let physical = root.rigid_body.clone().unwrap_or_default();
    let intact_collision = if root.mesh.is_none() && root.surface_mesh.is_none() {
        Some(source.mesh.collision_hull(tdark_core::math::Vec3::ZERO)?)
    } else {
        None
    };
    let collider = root.collider.clone().unwrap_or_default();
    let volume = fragments.iter().map(|m| m.volume()).sum::<f32>();
    let name = root
        .name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect::<String>();
    let suffix = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let relative = format!("Prefabs/Fractured/{name}-{}-{suffix}", std::process::id());
    let directory = assets.join(&relative);
    let parent = directory.parent().unwrap();
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    if !parent
        .canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(assets.canonicalize().map_err(|e| e.to_string())?)
    {
        return Err("Destino fora dos Assets".into());
    }
    std::fs::create_dir(&directory).map_err(|e| e.to_string())?;
    let mut output = Output {
        directory: directory.clone(),
        files: vec![],
        published: false,
    };
    for (name, bytes) in &source.images {
        output.write(name, bytes)?;
    }
    let mut ids = vec![];
    let mut rest_transforms = vec![];
    for (i, fragment) in fragments.into_iter().enumerate() {
        let (lo, hi) = fragment.bounds();
        let center = (lo + hi) * 0.5;
        let buffer_name = format!("part-{i:03}.bin");
        let model_name = format!("part-{i:03}.gltf");
        let (document, binary) = export_part(&fragment, center, &source.document, &buffer_name);
        output.write(&buffer_name, &binary)?;
        output.write(
            &model_name,
            &serde_json::to_vec(&document).map_err(|e| e.to_string())?,
        )?;
        let mut part = SceneEntity::primitive(Primitive::Cube, center);
        part.name = format!("Parte {:03}", i + 1);
        part.parent = Some(prefab.root);
        part.mesh = None;
        part.gltf_asset = Some(format!("{relative}/{model_name}"));
        part.body = BodyKind::Fixed;
        part.collider = Some(collider.clone());
        part.rigid_body = Some(physical.clone());
        part.rigid_body.as_mut().unwrap().mass_kg =
            (mass * fragment.volume() / volume).max(0.000001);
        part.surface_mesh = Some(fragment.collision_hull(center)?);
        ids.push(part.id);
        rest_transforms.push(part.transform.clone());
        prefab.entities.push(part);
    }
    let root = prefab
        .entities
        .iter_mut()
        .find(|entity| entity.id == prefab.root)
        .unwrap();
    root.collider.get_or_insert(collider);
    if let Some(collision) = intact_collision {
        root.surface_mesh = Some(collision);
    }
    root.destructible.as_mut().unwrap().fragments = ids;
    root.destructible.as_mut().unwrap().rest_transforms = rest_transforms;
    root.destructible.as_mut().unwrap().broken = false;
    prefab.validate()?;
    let path = directory.join(format!("{name}.prefab.json"));
    tdark_core::io::atomic_write(&path, &prefab).map_err(|e| e.to_string())?;
    output.published = true;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            if let (Ok(path), Ok(base)) =
                (self.0.canonicalize(), std::env::temp_dir().canonicalize())
            {
                if path.parent() == Some(base.as_path())
                    && path
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with("tdark-fracture-test-")
                {
                    let _ = std::fs::remove_dir_all(path);
                }
            }
        }
    }
    #[test]
    fn publishes_an_intact_prefab_with_materials_children_and_reusable_geometry() {
        let directory = Temp(std::env::temp_dir().join(
            format!("tdark-fracture-test-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()),
        ));
        std::fs::create_dir(&directory.0).unwrap();
        let mut scene = tdark_core::scene::Scene::new(&Default::default());
        scene.entities.clear();
        let mut root =
            SceneEntity::primitive(Primitive::Cube, tdark_core::math::Vec3::new(2., 3., 4.));
        let id = root.id;
        root.rigid_body.as_mut().unwrap().mass_kg = 20.;
        root.destructible = Some(tdark_core::destruction::Destructible {
            pieces: 8,
            ..Default::default()
        });
        scene.entities.push(root);
        let original = serde_json::to_vec(&scene).unwrap();
        let prefab = Prefab::capture(&scene, id).unwrap();
        let path = prepare_prefab(prefab, &directory.0).unwrap();
        assert_eq!(serde_json::to_vec(&scene).unwrap(), original);
        let saved: Prefab = tdark_core::io::read(&path).unwrap();
        saved.validate().unwrap();
        let root = saved
            .entities
            .iter()
            .find(|entity| entity.id == saved.root)
            .unwrap();
        assert!(!root.destructible.as_ref().unwrap().broken);
        assert_eq!(root.destructible.as_ref().unwrap().fragments.len(), 8);
        assert_eq!(root.destructible.as_ref().unwrap().rest_transforms.len(), 8);
        assert!(root.mesh.is_some());
        let mut mass = 0.;
        for part in saved
            .entities
            .iter()
            .filter(|entity| entity.parent == Some(saved.root))
        {
            assert_eq!(part.body, BodyKind::Fixed);
            mass += part.rigid_body.as_ref().unwrap().mass_kg;
            importer::validate_geometry(&directory.0.join(part.gltf_asset.as_ref().unwrap()))
                .unwrap();
            assert!(!part.surface_mesh.as_ref().unwrap().render);
            assert!(part.surface_mesh.as_ref().unwrap().convex_collision);
        }
        assert!((mass - 20.).abs() < 0.0001);
    }
}
