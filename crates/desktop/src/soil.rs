//! Background PBR tile baking. Raster and rays use exactly the same derived maps.
use crate::{state::EditorState, view::TerrainTileId};
use bevy::{
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::{
    collections::BTreeMap,
    hash::{Hash, Hasher},
    sync::{Arc, Mutex, mpsc},
};
use tdark_core::terrain::{TerrainLayer, TileId};
#[derive(Clone)]
struct Texture {
    data: Arc<Vec<u8>>,
    width: usize,
    height: usize,
    channels: usize,
}
impl Texture {
    fn from(image: &Image) -> Option<Self> {
        let bytes = image.data.as_ref()?;
        let width = image.width() as usize;
        let height = image.height() as usize;
        let channels = bytes.len() / (width * height);
        (matches!(channels, 1 | 2 | 4) && bytes.len() == width * height * channels).then(|| Self {
            data: Arc::new(bytes.clone()),
            width,
            height,
            channels,
        })
    }
    fn sample(&self, uv: Vec2) -> Vec3 {
        let x = uv.x.rem_euclid(1.) * self.width as f32 - 0.5;
        let y = uv.y.rem_euclid(1.) * self.height as f32 - 0.5;
        let get = |x: i32, y: i32| {
            let i = (y.rem_euclid(self.height as i32) as usize * self.width
                + x.rem_euclid(self.width as i32) as usize)
                * self.channels;
            if self.channels < 3 {
                return Vec3::splat(self.data[i] as f32 / 255.);
            }
            Vec3::new(
                self.data[i] as f32,
                self.data[i + 1] as f32,
                self.data[i + 2] as f32,
            ) / 255.
        };
        get(x.floor() as i32, y.floor() as i32)
            .lerp(
                get(x.floor() as i32 + 1, y.floor() as i32),
                x.fract().rem_euclid(1.),
            )
            .lerp(
                get(x.floor() as i32, y.floor() as i32 + 1).lerp(
                    get(x.floor() as i32 + 1, y.floor() as i32 + 1),
                    x.fract().rem_euclid(1.),
                ),
                y.fract().rem_euclid(1.),
            )
    }
}
#[derive(Clone)]
struct Input {
    layer: TerrainLayer,
    color: Option<Texture>,
    normal: Option<Texture>,
    roughness: Option<Texture>,
}
struct Job {
    id: TileId,
    signature: u64,
    origin: Vec2,
    extent: Vec2,
    resolution: u32,
    weights: Vec<[f32; 4]>,
    width: usize,
    inputs: Arc<Vec<Input>>,
}
struct Output {
    id: TileId,
    signature: u64,
    resolution: u32,
    color: Vec<u8>,
    normal: Vec<u8>,
    roughness: Vec<u8>,
}
fn bake(job: Job) -> Output {
    let n = job.resolution as usize;
    let mut color = Vec::with_capacity(n * n * 4);
    let mut normal = Vec::with_capacity(n * n * 4);
    let mut roughness = Vec::with_capacity(n * n * 4);
    for z in 0..n {
        for x in 0..n {
            let local =
                Vec2::new((x as f32 + 0.5) / n as f32, (z as f32 + 0.5) / n as f32) * job.extent;
            let a = local.floor();
            let t = local - a;
            let ix = a.x as usize;
            let iz = a.y as usize;
            let mut weights = [0.; 4];
            for (i, w) in weights.iter_mut().enumerate() {
                let at = |x: usize, z: usize| job.weights[z * job.width + x][i];
                let a = at(ix, iz) * (1. - t.x) + at(ix + 1, iz) * t.x;
                let b = at(ix, iz + 1) * (1. - t.x) + at(ix + 1, iz + 1) * t.x;
                *w = a * (1. - t.y) + b * t.y;
            }
            let sum = weights.iter().take(job.inputs.len()).sum::<f32>().max(1.);
            let mut rgb = Vec3::ZERO;
            let mut nor = Vec3::ZERO;
            let mut rough = 0.;
            for (i, input) in job.inputs.iter().enumerate() {
                let w = weights[i] / sum;
                let uv = (job.origin + local) / input.layer.tile_meters.max(0.1);
                let tint = Vec3::from_array(input.layer.tint);
                let base = input.color.as_ref().map_or(Vec3::ONE, |v| v.sample(uv)) * tint;
                rgb += base.powf(2.2) * w;
                nor += input
                    .normal
                    .as_ref()
                    .map_or(Vec3::Z, |v| v.sample(uv) * 2. - Vec3::ONE)
                    * w;
                rough += input.roughness.as_ref().map_or(0.9, |v| v.sample(uv).x) * w;
            }
            let encode = |v: Vec3| {
                let v = (v.clamp(Vec3::ZERO, Vec3::ONE) * 255.).round();
                [v.x as u8, v.y as u8, v.z as u8, 255]
            };
            color.extend(encode(rgb.powf(1. / 2.2)));
            normal.extend(encode(nor.normalize_or_zero() * 0.5 + Vec3::splat(0.5)));
            roughness.extend([255, (rough.clamp(0., 1.) * 255.).round() as u8, 0, 255]);
        }
    }
    Output {
        id: job.id,
        signature: job.signature,
        resolution: job.resolution,
        color,
        normal,
        roughness,
    }
}
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct SoilStats {
    pub ready: usize,
    pub total: usize,
    pub pending: usize,
    pub loading: bool,
    pub errors: Vec<String>,
}
#[derive(Resource)]
pub struct SoilCache {
    pub stats: SoilStats,
    sender: mpsc::Sender<Job>,
    receiver: Mutex<mpsc::Receiver<Output>>,
    signatures: BTreeMap<TileId, u64>,
    pending: BTreeMap<TileId, u64>,
    materials: BTreeMap<TileId, Handle<StandardMaterial>>,
    input_signature: String,
    requested_input_signature: String,
    inputs: Arc<Vec<Input>>,
    input_handles: Vec<Handle<Image>>,
}
impl Default for SoilCache {
    fn default() -> Self {
        let (sender, jobs) = mpsc::channel();
        let (results, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            while let Ok(job) = jobs.recv() {
                if results.send(bake(job)).is_err() {
                    break;
                }
            }
        });
        Self {
            stats: SoilStats::default(),
            sender,
            receiver: Mutex::new(receiver),
            signatures: BTreeMap::new(),
            pending: BTreeMap::new(),
            materials: BTreeMap::new(),
            input_signature: String::new(),
            requested_input_signature: String::new(),
            inputs: Arc::new(vec![]),
            input_handles: vec![],
        }
    }
}
pub fn install(app: &mut App) {
    app.init_resource::<SoilCache>()
        .add_systems(Update, update.after(crate::view::sync_scene));
}
fn image(bytes: Vec<u8>, resolution: u32, srgb: bool) -> Image {
    Image::new(
        Extent3d {
            width: resolution,
            height: resolution,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes,
        if srgb {
            TextureFormat::Rgba8UnormSrgb
        } else {
            TextureFormat::Rgba8Unorm
        },
        bevy::asset::RenderAssetUsages::default(),
    )
}
pub fn update(
    timings: Res<crate::diagnostics::CpuTimings>,
    state: Res<EditorState>,
    mut cache: ResMut<SoilCache>,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut tiles: Query<(&TerrainTileId, &mut MeshMaterial3d<StandardMaterial>)>,
    mut events: MessageReader<AssetEvent<Image>>,
) {
    let _timer = timings.measure("terrain_materials");
    let terrain = &state.active_scene().terrain;
    cache.stats = SoilStats::default();
    for event in events.read() {
        if let AssetEvent::Modified { id } = event
            && cache.input_handles.iter().any(|handle| handle.id() == *id)
        {
            cache.input_signature.clear();
        }
    }
    if terrain.paint.layers.is_empty() {
        return;
    }
    let input_signature = format!("{:?}", terrain.paint.layers);
    if input_signature != cache.requested_input_signature {
        cache.input_handles = terrain
            .paint
            .layers
            .iter()
            .flat_map(|l| [&l.base_color, &l.normal, &l.roughness])
            .filter(|p| !p.is_empty())
            .map(|path| {
                assets
                    .load_builder()
                    .with_settings(|settings: &mut bevy::image::ImageLoaderSettings| {
                        settings.asset_usage = bevy::asset::RenderAssetUsages::MAIN_WORLD
                            | bevy::asset::RenderAssetUsages::RENDER_WORLD;
                    })
                    .load(path.clone())
            })
            .collect();
        cache.requested_input_signature = input_signature.clone();
    }
    if input_signature != cache.input_signature {
        cache.stats.loading = true;
        cache.stats.errors = cache
            .input_handles
            .iter()
            .filter_map(|handle| match assets.get_load_state(handle.id()) {
                Some(bevy::asset::LoadState::Failed(error)) => Some(error.to_string()),
                _ => None,
            })
            .take(4)
            .collect();
        let mut inputs = vec![];
        let mut handles = vec![];
        for layer in &terrain.paint.layers {
            let mut load = |path: &String| -> Option<Option<Texture>> {
                if path.is_empty() {
                    return Some(None);
                }
                let handle = assets.load::<Image>(path.clone());
                let data = images.get(&handle).and_then(Texture::from);
                handles.push(handle);
                data.map(Some)
            };
            let Some(color) = load(&layer.base_color) else {
                return;
            };
            let Some(normal) = load(&layer.normal) else {
                return;
            };
            let Some(roughness) = load(&layer.roughness) else {
                return;
            };
            inputs.push(Input {
                layer: layer.clone(),
                color,
                normal,
                roughness,
            });
        }
        cache.inputs = Arc::new(inputs);
        cache.input_signature = input_signature.clone();
        cache.input_handles = handles;
        cache.stats.loading = false;
    }
    let results = cache
        .receiver
        .lock()
        .unwrap()
        .try_iter()
        .collect::<Vec<_>>();
    for result in results {
        if cache.pending.get(&result.id) != Some(&result.signature) {
            continue;
        }
        cache.pending.remove(&result.id);
        cache.signatures.insert(result.id, result.signature);
        let base = images.add(image(result.color, result.resolution, true));
        let normal = images.add(image(result.normal, result.resolution, false));
        let rough = images.add(image(result.roughness, result.resolution, false));
        let material = StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(base),
            normal_map_texture: Some(normal),
            metallic_roughness_texture: Some(rough),
            perceptual_roughness: 1.,
            metallic: 0.,
            ..default()
        };
        if let Some(handle) = cache.materials.get(&result.id) {
            if let Some(mut current) = materials.get_mut(handle) {
                *current = material;
            }
        } else {
            cache.materials.insert(result.id, materials.add(material));
        }
    }
    for (tile, mut material) in &mut tiles {
        let origin = Vec2::new((tile.0.x * 8) as f32, (tile.0.z * 8) as f32);
        let extent = Vec2::new(
            (terrain.size - tile.0.x * 8).min(8) as f32,
            (terrain.size - tile.0.z * 8).min(8) as f32,
        );
        cache.stats.total += 1;
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        terrain.size.hash(&mut hash);
        input_signature.hash(&mut hash);
        terrain.paint.bake_resolution.hash(&mut hash);
        let mut weights = vec![];
        for z in 0..=extent.y as u32 {
            for x in 0..=extent.x as u32 {
                let w = terrain.paint.weights_at(
                    terrain.size,
                    origin.x as u32 + x,
                    origin.y as u32 + z,
                );
                w.hash(&mut hash);
                weights.push(w.map(f32::from));
            }
        }
        let signature = hash.finish();
        if let Some(handle) = cache.materials.get(&tile.0) {
            material.0 = handle.clone();
        }
        if cache.signatures.get(&tile.0) == Some(&signature) {
            cache.stats.ready += 1;
            continue;
        }
        if cache.pending.contains_key(&tile.0) || cache.pending.len() >= 8 {
            continue;
        }
        let job = Job {
            id: tile.0,
            signature,
            origin: origin - Vec2::splat(terrain.size as f32 * 0.5),
            extent,
            resolution: terrain.paint.bake_resolution.clamp(64, 1024),
            weights,
            width: extent.x as usize + 1,
            inputs: cache.inputs.clone(),
        };
        if cache.sender.send(job).is_ok() {
            cache.pending.insert(tile.0, signature);
        }
    }
    cache.stats.pending = cache.pending.len();
}
