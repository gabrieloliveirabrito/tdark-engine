//! Small CPU previews. Full source geometry is read on one background worker;
//! no game builds, GPU scene clones or modifications to imported models.
use bevy::math::{Mat4, Vec2, Vec3};
use bevy_egui::egui::{self, Color32};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Mutex, mpsc},
};

struct Completed {
    path: PathBuf,
    version: u64,
    image: Option<egui::ColorImage>,
}
struct Worker {
    send: mpsc::Sender<(PathBuf, PathBuf, u64)>,
    receive: Mutex<mpsc::Receiver<Completed>>,
}
#[derive(Default)]
pub struct Thumbnails {
    worker: Option<Worker>,
    pending: HashSet<PathBuf>,
    images: HashMap<PathBuf, Option<egui::TextureHandle>>,
    versions: HashMap<PathBuf, u64>,
}
impl Default for Worker {
    fn default() -> Self {
        let (send, jobs) = mpsc::channel::<(PathBuf, PathBuf, u64)>();
        let (finished, receive) = mpsc::channel();
        std::thread::Builder::new()
            .name("asset-previews".into())
            .spawn(move || {
                while let Ok((root, path, version)) = jobs.recv() {
                    let image = render(&root, &path).ok();
                    if finished
                        .send(Completed {
                            path,
                            version,
                            image,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .expect("Could not start asset preview worker");
        Self {
            send,
            receive: Mutex::new(receive),
        }
    }
}
impl Thumbnails {
    pub fn refresh(&mut self, root: &Path, paths: impl Iterator<Item = PathBuf>) {
        use std::hash::{Hash, Hasher};
        let paths = paths.collect::<HashSet<_>>();
        self.images.retain(|path, _| paths.contains(path));
        self.versions.retain(|path, _| paths.contains(path));
        for path in paths {
            let mut sources = vec![path.clone()];
            if path.to_string_lossy().ends_with(".prefab.json")
                && let Ok(prefab) = tdark_core::io::read::<tdark_core::prefab::Prefab>(&path)
            {
                sources.extend(
                    prefab
                        .entities
                        .into_iter()
                        .filter_map(|entity| entity.gltf_asset)
                        .map(|path| root.join(path)),
                );
            }
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            for source in sources {
                if let Ok(meta) = source.metadata() {
                    meta.len().hash(&mut hash);
                    meta.modified().ok().hash(&mut hash);
                }
            }
            let version = hash.finish();
            if self.versions.insert(path.clone(), version) != Some(version) {
                self.images.remove(&path);
            }
        }
    }
    pub fn poll(&mut self, ctx: &egui::Context) {
        let Some(worker) = &self.worker else { return };
        let receive = worker.receive.lock().unwrap();
        while let Ok(result) = receive.try_recv() {
            self.pending.remove(&result.path);
            if self.versions.get(&result.path) == Some(&result.version) {
                let texture = result.image.map(|image| {
                    ctx.load_texture(
                        result.path.display().to_string(),
                        image,
                        egui::TextureOptions::LINEAR,
                    )
                });
                self.images.insert(result.path, texture);
            }
        }
    }
    pub fn get(&mut self, root: &Path, path: &Path) -> Option<egui::TextureId> {
        let path = root.join(path);
        if let Some(image) = self.images.get(&path) {
            return image.as_ref().map(egui::TextureHandle::id);
        }
        // A bounded queue prevents opening a huge directory from saturating the CPU.
        if self.pending.len() < 2 && self.pending.insert(path.clone()) {
            let version = self.versions.get(&path).copied().unwrap_or_default();
            let worker = self.worker.get_or_insert_with(Worker::default);
            let _ = worker.send.send((root.to_owned(), path, version));
        }
        None
    }
}

#[derive(Clone, Copy)]
struct Vertex {
    position: Vec3,
    color: Vec3,
}
type Triangle = [Vertex; 3];

fn append_model(
    path: &Path,
    transform: Mat4,
    triangles: &mut Vec<Triangle>,
) -> Result<HashMap<String, Mat4>, String> {
    let (document, buffers, images) = gltf::import(path).map_err(|error| error.to_string())?;
    fn visit(
        node: gltf::Node,
        parent: Mat4,
        buffers: &[gltf::buffer::Data],
        images: &[gltf::image::Data],
        triangles: &mut Vec<Triangle>,
        bones: &mut HashMap<String, Mat4>,
    ) -> Result<(), String> {
        let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
        if let Some(name) = node.name() {
            bones.insert(name.to_owned(), world);
        }
        if let Some(mesh) = node.mesh() {
            for primitive in mesh.primitives() {
                if primitive.mode() != gltf::mesh::Mode::Triangles {
                    continue;
                }
                let reader = primitive
                    .reader(|buffer| buffers.get(buffer.index()).map(|data| data.0.as_slice()));
                let Some(positions) = reader.read_positions() else {
                    continue;
                };
                let positions = positions
                    .map(|p| world.transform_point3(Vec3::from_array(p)))
                    .collect::<Vec<_>>();
                let uvs = reader
                    .read_tex_coords(0)
                    .map(|values| values.into_f32().map(Vec2::from_array).collect::<Vec<_>>())
                    .unwrap_or_default();
                let material = primitive.material().pbr_metallic_roughness();
                let factor = material.base_color_factor();
                let factor = Vec3::new(factor[0], factor[1], factor[2]);
                let texture = material
                    .base_color_texture()
                    .and_then(|texture| images.get(texture.texture().source().index()));
                let colors = (0..positions.len())
                    .map(|index| {
                        let color = texture
                            .zip(uvs.get(index))
                            .map(|(image, uv)| texel(image, *uv))
                            .unwrap_or(Vec3::ONE);
                        color * factor
                    })
                    .collect::<Vec<_>>();
                let indices = reader
                    .read_indices()
                    .map(|indices| indices.into_u32().collect::<Vec<_>>())
                    .unwrap_or_else(|| (0..positions.len() as u32).collect());
                if triangles.len() + indices.len() / 3 > 2_000_000 {
                    return Err("Preview geometry budget exceeded".into());
                }
                for indices in indices.chunks_exact(3) {
                    let mut triangle = [Vertex {
                        position: Vec3::ZERO,
                        color: Vec3::ONE,
                    }; 3];
                    for i in 0..3 {
                        let index = indices[i] as usize;
                        triangle[i] = Vertex {
                            position: *positions.get(index).ok_or("Invalid mesh index")?,
                            color: colors[index],
                        };
                    }
                    triangles.push(triangle);
                }
            }
        }
        for child in node.children() {
            visit(child, world, buffers, images, triangles, bones)?;
        }
        Ok(())
    }
    let scene = document
        .default_scene()
        .or_else(|| document.scenes().next())
        .ok_or("Empty model")?;
    let mut bones = HashMap::new();
    for node in scene.nodes() {
        visit(node, transform, &buffers, &images, triangles, &mut bones)?;
    }
    Ok(bones)
}
fn texel(image: &gltf::image::Data, uv: Vec2) -> Vec3 {
    let channels = match image.format {
        gltf::image::Format::R8G8B8 => 3,
        gltf::image::Format::R8G8B8A8 => 4,
        _ => return Vec3::ONE,
    };
    if image.width == 0 || image.height == 0 {
        return Vec3::ONE;
    }
    let x = ((uv.x.rem_euclid(1.) * image.width as f32) as u32).min(image.width - 1);
    let y = ((uv.y.rem_euclid(1.) * image.height as f32) as u32).min(image.height - 1);
    let index = ((y * image.width + x) as usize) * channels;
    let Some(rgb) = image.pixels.get(index..index + 3) else {
        return Vec3::ONE;
    };
    Vec3::new(rgb[0] as f32, rgb[1] as f32, rgb[2] as f32) / 255.
}
fn render(root: &Path, path: &Path) -> Result<egui::ColorImage, String> {
    let mut triangles = Vec::new();
    if path.to_string_lossy().ends_with(".prefab.json") {
        let prefab = tdark_core::io::read::<tdark_core::prefab::Prefab>(path)
            .map_err(|error| error.to_string())?;
        prefab.validate()?;
        let scene = tdark_core::scene::Scene {
            version: 1,
            name: "Preview".into(),
            world_bounds: None,
            environment: Default::default(),
            terrain: tdark_core::scene::Terrain {
                size: 1,
                heights: vec![0.; 4],
                revision: 0,
                holes: Default::default(),
                paint: Default::default(),
            },
            entities: prefab.entities,
            warnings: Vec::new(),
            vegetation: vec![],
        };
        let mut bones = HashMap::new();
        let mut objects = scene.entities.iter().collect::<Vec<_>>();
        objects.sort_by_key(|object| object.bone_socket.is_some());
        for object in objects {
            if !scene.enabled_in_hierarchy(object.id) {
                continue;
            }
            let world = if let Some(socket) = &object.bone_socket {
                let bone = bones
                    .get(&(socket.rig, socket.bone.clone()))
                    .ok_or("Preview socket not found")?;
                *bone
                    * Mat4::from_scale_rotation_translation(
                        object.transform.scale,
                        object.transform.rotation_quat(),
                        object.transform.position,
                    )
            } else {
                scene.world_matrix(object.id)
            };
            if let Some(asset) = &object.gltf_asset {
                let asset = root
                    .join(asset)
                    .canonicalize()
                    .map_err(|error| error.to_string())?;
                let root = root.canonicalize().map_err(|error| error.to_string())?;
                if !asset.starts_with(root) {
                    return Err("Model outside Assets".into());
                }
                for (name, matrix) in append_model(&asset, world, &mut triangles)? {
                    bones.insert((object.id, name), matrix);
                }
            } else if let Some(mesh) = &object.mesh {
                let data =
                    tdark_core::geometry::MeshData::primitive(mesh.primitive, mesh.tessellation);
                for indices in data.indices.chunks_exact(3) {
                    triangles.push(std::array::from_fn(|i| Vertex {
                        position: world.transform_point3(Vec3::from_array(
                            data.positions[indices[i] as usize],
                        )),
                        color: Vec3::from_array(mesh.color),
                    }));
                }
            }
        }
    } else {
        append_model(path, Mat4::IDENTITY, &mut triangles)?;
    }
    rasterize(&triangles)
}
fn rasterize(triangles: &[Triangle]) -> Result<egui::ColorImage, String> {
    const SIZE: usize = 128;
    if triangles.is_empty() {
        return Err("No visible geometry".into());
    }
    let forward = Vec3::new(1., 0.55, 1.).normalize();
    let right = Vec3::Y.cross(forward).normalize();
    let up = forward.cross(right);
    let project = |p: Vec3| Vec3::new(p.dot(right), -p.dot(up), p.dot(forward));
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for vertex in triangles.iter().flatten() {
        let p = project(vertex.position);
        if !p.is_finite() {
            return Err("Invalid preview bounds".into());
        }
        min = min.min(p);
        max = max.max(p);
    }
    let scale = 112. / (max - min).truncate().max_element().max(0.001);
    let center = (min + max) * 0.5;
    let screen = |p: Vec3| (project(p) - center) * scale + Vec3::new(64., 64., 0.);
    let mut pixels = vec![Color32::TRANSPARENT; SIZE * SIZE];
    let mut depth = vec![f32::NEG_INFINITY; SIZE * SIZE];
    let edge = |a: Vec2, b: Vec2, p: Vec2| (b - a).perp_dot(p - a);
    let light = Vec3::new(-0.4, 0.8, 0.5).normalize();
    for triangle in triangles {
        let p = triangle.map(|v| screen(v.position));
        let area = edge(p[0].truncate(), p[1].truncate(), p[2].truncate());
        if area.abs() < 0.00001 {
            continue;
        }
        let lo = p[0].min(p[1]).min(p[2]).floor().max(Vec3::ZERO);
        let hi = p[0].max(p[1]).max(p[2]).ceil().min(Vec3::splat(127.));
        let normal = (triangle[1].position - triangle[0].position)
            .cross(triangle[2].position - triangle[0].position)
            .normalize_or_zero();
        let shading = 0.4 + 0.6 * normal.dot(light).abs();
        for y in lo.y as usize..=hi.y.max(0.) as usize {
            for x in lo.x as usize..=hi.x.max(0.) as usize {
                if x >= SIZE || y >= SIZE {
                    continue;
                }
                let pixel = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let weights = Vec3::new(
                    edge(p[1].truncate(), p[2].truncate(), pixel),
                    edge(p[2].truncate(), p[0].truncate(), pixel),
                    edge(p[0].truncate(), p[1].truncate(), pixel),
                ) / area;
                if weights.min_element() < 0. {
                    continue;
                }
                let z = weights.dot(Vec3::new(p[0].z, p[1].z, p[2].z));
                let index = y * SIZE + x;
                if z <= depth[index] {
                    continue;
                }
                depth[index] = z;
                let color = (triangle[0].color * weights.x
                    + triangle[1].color * weights.y
                    + triangle[2].color * weights.z)
                    * shading;
                let rgb = (color.clamp(Vec3::ZERO, Vec3::ONE) * 255.).as_uvec3();
                pixels[index] = Color32::from_rgb(rgb.x as u8, rgb.y as u8, rgb.z as u8);
            }
        }
    }
    Ok(egui::ColorImage::new([SIZE, SIZE], pixels))
}
