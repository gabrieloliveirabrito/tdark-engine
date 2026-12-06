use crate::{SceneType, clock::Environment};
use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    marker::PhantomData,
    sync::atomic::{AtomicU64, Ordering},
};

pub type EntityId = u64;
static NEXT: AtomicU64 = AtomicU64::new(1000);
pub(crate) fn next_id() -> EntityId {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Vec3,
    pub scale: Vec3,
}
impl Default for Transform {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }
}
impl Transform {
    pub fn snap(&mut self) {
        self.position = self.position.round();
    }
    pub fn rotation_quat(&self) -> Quat {
        Quat::from_euler(
            glam::EulerRot::YXZ,
            self.rotation.y.to_radians(),
            self.rotation.x.to_radians(),
            self.rotation.z.to_radians(),
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Primitive {
    Cube,
    Plane,
    Sphere,
    Cylinder,
    Capsule,
    Cone,
}
impl Primitive {
    pub const ALL: [Self; 6] = [
        Self::Cube,
        Self::Plane,
        Self::Sphere,
        Self::Cylinder,
        Self::Capsule,
        Self::Cone,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Cube => "Cubo",
            Self::Plane => "Plano",
            Self::Sphere => "Esfera",
            Self::Cylinder => "Cilindro",
            Self::Capsule => "Cápsula",
            Self::Cone => "Cone",
        }
    }
    pub fn dimensions(self) -> Vec3 {
        match self {
            Self::Plane => Vec3::new(1., 0.02, 1.),
            Self::Capsule => Vec3::new(0.5, 1., 0.5),
            _ => Vec3::ONE,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct MeshRenderer {
    pub primitive: Primitive,
    pub tessellation: u32,
    pub color: [f32; 3],
    pub metallic: f32,
    pub roughness: f32,
    #[serde(default)]
    pub emissive: [f32; 3],
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenAnchor {
    #[default]
    TopLeft,
    TopRight,
    Center,
    BottomLeft,
    BottomRight,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct ScreenText {
    pub text: String,
    pub anchor: ScreenAnchor,
    pub margin: [f32; 2],
    pub font_size: f32,
    pub color: [f32; 4],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BodyKind {
    Fixed,
    Dynamic,
    Character,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct Collider {
    pub sensor: bool,
    pub layer: u32,
    pub friction: f32,
    pub restitution: f32,
    pub surface: String,
}
impl Default for Collider {
    fn default() -> Self {
        Self {
            sensor: false,
            layer: 1,
            friction: 0.7,
            restitution: 0.1,
            surface: "stone".into(),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Perspective {
    First,
    Third,
    Toggle,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct Camera {
    pub mode: Perspective,
    pub initial_third_person: bool,
    pub distance: f32,
    pub fov: f32,
}
impl Default for Camera {
    fn default() -> Self {
        Self {
            mode: Perspective::Third,
            initial_third_person: true,
            distance: 5.,
            fov: 60.,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct AudioSource {
    #[serde(default)]
    pub bus: crate::audio::AudioBus,
    pub path: String,
    pub volume: f32,
    pub spatial: bool,
    pub looping: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct LightingSource {
    pub directional: bool,
    pub color: [f32; 3],
    pub intensity: f32,
    pub range: f32,
    pub shadows: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct CharacterController {
    #[serde(default = "default_push_force")]
    pub push_force_newtons: f32,
    pub step_height: f32,
    pub slope_degrees: f32,
    pub snap_distance: f32,
    pub jump_speed: f32,
}
impl Default for CharacterController {
    fn default() -> Self {
        Self {
            push_force_newtons: default_push_force(),
            step_height: 0.35,
            slope_degrees: 45.,
            snap_distance: 0.25,
            jump_speed: 5.5,
        }
    }
}
fn default_push_force() -> f32 {
    48.
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct RigidBody {
    pub mass_kg: f32,
    pub linear_damping: f32,
    pub angular_damping: f32,
    pub ccd: bool,
}
impl Default for RigidBody {
    fn default() -> Self {
        Self {
            mass_kg: 1.,
            linear_damping: 0.1,
            angular_damping: 0.1,
            ccd: true,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct PlayerInput {
    pub move_action: String,
    pub jump_action: String,
    pub interact_action: String,
}
impl Default for PlayerInput {
    fn default() -> Self {
        Self {
            move_action: "Move".into(),
            jump_action: "Jump".into(),
            interact_action: "Interact".into(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct FootstepEmitter {
    pub stride_metres: f32,
    pub distance: f32,
    pub last_surface: String,
    #[serde(default)]
    pub mode: crate::audio::FootstepMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation_source: Option<EntityRef<Animator>>,
    #[serde(default)]
    pub surface_sounds: BTreeMap<String, Vec<String>>,
    #[serde(default = "default_footstep_samples")]
    pub fallback_sounds: Vec<String>,
    #[serde(default = "default_footstep_volume")]
    pub volume: f32,
}
fn default_footstep_samples() -> Vec<String> {
    vec!["step.wav".into()]
}
fn default_footstep_volume() -> f32 {
    0.5
}
impl Default for FootstepEmitter {
    fn default() -> Self {
        Self {
            stride_metres: 1.6,
            distance: 0.,
            last_surface: "stone".into(),
            mode: crate::audio::FootstepMode::Auto,
            animation_source: None,
            surface_sounds: BTreeMap::new(),
            fallback_sounds: default_footstep_samples(),
            volume: default_footstep_volume(),
        }
    }
}
impl FootstepEmitter {
    pub fn sample(&self, surface: &str, variation: u64) -> Option<&str> {
        let samples = self
            .surface_sounds
            .get(surface)
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.fallback_sounds);
        (!samples.is_empty()).then(|| samples[variation as usize % samples.len()].as_str())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct NavigationAgent {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<EntityId>,
    pub speed: f32,
    pub patrol: Vec<Vec3>,
    pub patrol_index: usize,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct Joint {
    pub connected: EntityId,
    pub local_anchor: Vec3,
    pub other_anchor: Vec3,
    pub limits: [f32; 2],
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct BoneSocket {
    pub rig: EntityId,
    pub bone: String,
}
/// An attachment rendered in a first-person camera's coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct CameraAnchor {
    pub camera: EntityId,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct Animator {
    pub asset: String,
    pub clip: usize,
    pub speed: f32,
    #[serde(default = "default_animation_duration")]
    pub duration_seconds: f32,
    /// Authored contact markers in seconds, in [0, duration_seconds).
    pub foot_markers: Vec<f32>,
    #[serde(default)]
    pub once: bool,
    /// Increment to replay the same clip from its beginning.
    #[serde(default)]
    pub restart: u64,
}
fn default_animation_duration() -> f32 {
    1.
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct Ragdoll {
    pub bones: Vec<String>,
    pub enabled: bool,
    #[serde(default)]
    pub setup: Vec<RagdollBone>,
    #[serde(default)]
    pub poses: Vec<Transform>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct RagdollBone {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<usize>,
    pub joint_origin: Vec3,
    pub center: Vec3,
    pub rotation: Quat,
    pub node_rotation: Quat,
    pub radius: f32,
    pub half_length: f32,
    pub mass_kg: f32,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct Living {
    pub health: f32,
    pub speed: f32,
}
impl Default for Living {
    fn default() -> Self {
        Self {
            health: 100.,
            speed: 4.5,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EntityRef<T> {
    pub id: EntityId,
    #[serde(skip)]
    marker: PhantomData<T>,
}
impl<T> EntityRef<T> {
    pub fn new(id: EntityId) -> Self {
        Self {
            id,
            marker: PhantomData,
        }
    }
}
impl EntityRef<Living> {
    pub fn resolve<'a>(&self, scene: &'a Scene) -> Option<&'a SceneEntity> {
        scene
            .entities
            .iter()
            .find(|e| e.id == self.id && e.living.is_some())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct SceneEntity {
    pub id: EntityId,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<ClassInstance>,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<EntityId>,
    #[component]
    pub transform: Transform,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mesh: Option<MeshRenderer>,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collider: Option<Collider>,
    pub body: BodyKind,
    pub velocity: Vec3,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefab: Option<String>,
    pub spawn_point: bool,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<Camera>,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub living: Option<Living>,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<AudioSource>,
    pub audio_listener: bool,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footsteps: Option<FootstepEmitter>,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub navigation: Option<NavigationAgent>,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub joint: Option<Joint>,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animator: Option<Animator>,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ragdoll: Option<Ragdoll>,
    pub interactable: bool,
    pub navigation_obstacle: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gltf_asset: Option<String>,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lighting: Option<LightingSource>,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rigid_body: Option<RigidBody>,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character_controller: Option<CharacterController>,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_input: Option<PlayerInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[component]
    pub ui_text: Option<ScreenText>,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bone_socket: Option<BoneSocket>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_mesh: Option<crate::surface::SurfaceMesh>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planar_reflection: Option<crate::surface::PlanarReflection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reflection_probe: Option<crate::surface::ReflectionProbe>,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_anchor: Option<CameraAnchor>,
    #[component]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destructible: Option<crate::destruction::Destructible>,
}
impl SceneEntity {
    pub fn primitive(kind: Primitive, position: Vec3) -> Self {
        Self {
            id: next_id(),
            name: kind.label().into(),
            class: None,
            enabled: true,
            parent: None,
            transform: Transform {
                position,
                ..Default::default()
            },
            mesh: Some(MeshRenderer {
                primitive: kind,
                tessellation: 24,
                color: [0.46, 0.68, 0.62],
                metallic: 0.1,
                roughness: 0.55,
                emissive: [0.; 3],
            }),
            collider: Some(Collider::default()),
            body: BodyKind::Fixed,
            velocity: Vec3::ZERO,
            prefab: None,
            spawn_point: false,
            camera: None,
            living: None,
            audio: None,
            audio_listener: false,
            footsteps: None,
            navigation: None,
            joint: None,
            animator: None,
            ragdoll: None,
            interactable: false,
            navigation_obstacle: false,
            gltf_asset: None,
            lighting: None,
            rigid_body: Some(RigidBody::default()),
            character_controller: None,
            player_input: None,
            ui_text: None,
            bone_socket: None,
            surface_mesh: None,
            planar_reflection: None,
            reflection_probe: None,
            camera_anchor: None,
            destructible: None,
        }
    }
    pub fn living() -> Self {
        let mut e = Self::primitive(Primitive::Cylinder, Vec3::new(0., 1., 0.));
        e.name = "Living".into();
        e.transform.scale = Vec3::new(0.65, 1.8, 0.65);
        e.body = BodyKind::Character;
        e.character_controller = Some(CharacterController::default());
        e.player_input = Some(PlayerInput::default());
        e.living = Some(Living::default());
        e.camera = Some(Camera::default());
        e.audio_listener = true;
        e.audio = Some(AudioSource {
            bus: crate::audio::AudioBus::Footsteps,
            path: "step.wav".into(),
            volume: 0.5,
            spatial: true,
            looping: false,
        });
        e.footsteps = Some(FootstepEmitter::default());
        e
    }
    pub fn dimensions(&self) -> Vec3 {
        self.mesh
            .as_ref()
            .map(|m| m.primitive.dimensions())
            .unwrap_or(Vec3::ONE)
            * self.transform.scale.abs()
    }
    pub fn mesh_dimensions(&self) -> Vec3 {
        let d = self.dimensions();
        if self
            .mesh
            .as_ref()
            .is_some_and(|m| m.primitive == Primitive::Plane)
        {
            d.with_y(0.)
        } else {
            d
        }
    }
    pub fn collider_dimensions(&self) -> Vec3 {
        let d = self.dimensions().max(Vec3::splat(0.02));
        if self.body == BodyKind::Character {
            let radius = d.x.max(d.z);
            return Vec3::new(radius, d.y.max(radius), radius);
        }
        match self.mesh.as_ref().map(|m| m.primitive) {
            Some(Primitive::Sphere) => Vec3::splat(d.max_element()),
            Some(Primitive::Cylinder | Primitive::Cone | Primitive::Capsule) => {
                Vec3::new(d.x.max(d.z), d.y, d.x.max(d.z))
            }
            _ => d,
        }
    }
    pub fn resize_metres(&mut self, dimensions: Vec3, proportional: bool) {
        let before = self.dimensions();
        let basis = self
            .mesh
            .as_ref()
            .map(|m| m.primitive.dimensions())
            .unwrap_or(Vec3::ONE);
        let desired = dimensions.max(Vec3::splat(0.01));
        if proportional {
            let ratios = desired / before.max(Vec3::splat(0.001));
            let factor = ratios
                .to_array()
                .into_iter()
                .find(|r| (r - 1.).abs() > 0.0001)
                .unwrap_or(1.);
            self.transform.scale *= factor;
        } else {
            self.transform.scale = desired / basis;
        }
    }
    pub fn settle(&mut self, terrain: &Terrain) {
        self.transform.position.y = terrain
            .height(self.transform.position.x, self.transform.position.z)
            + self.dimensions().y / 2.;
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, SceneType)]
pub struct Terrain {
    pub size: u32,
    #[serde(skip_serializing_if = "flat_heights")]
    pub heights: Vec<f32>,
    pub revision: u64,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub holes: std::collections::BTreeSet<u32>,
    #[serde(
        default,
        skip_serializing_if = "crate::terrain::TerrainPaint::is_empty"
    )]
    pub paint: crate::terrain::TerrainPaint,
}
fn flat_heights(heights: &[f32]) -> bool {
    heights.iter().all(|height| *height == 0.)
}
impl<'de> Deserialize<'de> for Terrain {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Data {
            size: u32,
            #[serde(default)]
            heights: Vec<f32>,
            #[serde(default)]
            revision: u64,
            #[serde(default)]
            holes: std::collections::BTreeSet<u32>,
            #[serde(default)]
            paint: crate::terrain::TerrainPaint,
        }
        let data = Data::deserialize(deserializer)?;
        if data.size == 0 || data.size > 2048 {
            return Err(serde::de::Error::custom(
                "Terreno deve ter entre 1 e 2048 metros",
            ));
        }
        let count = (data.size as usize + 1).pow(2);
        let heights = if data.heights.is_empty() {
            vec![0.; count]
        } else {
            data.heights
        };
        if heights.len() != count {
            return Err(serde::de::Error::custom(
                "Quantidade de alturas incompatível com o tamanho do terreno",
            ));
        }
        Ok(Self {
            size: data.size,
            heights,
            revision: data.revision,
            holes: data.holes,
            paint: data.paint,
        })
    }
}
impl Default for Terrain {
    fn default() -> Self {
        Self {
            size: 32,
            heights: vec![0.; 33 * 33],
            revision: 0,
            holes: Default::default(),
            paint: Default::default(),
        }
    }
}
impl Terrain {
    pub fn is_hole(&self, x: u32, z: u32) -> bool {
        x >= self.size || z >= self.size || self.holes.contains(&(z * self.size + x))
    }
    pub fn surface_height(&self, x: f32, z: f32) -> Option<f32> {
        let half = self.size as f32 * 0.5;
        if x < -half || z < -half || x >= half || z >= half {
            return None;
        }
        (!self.is_hole((x + half).floor() as u32, (z + half).floor() as u32))
            .then(|| self.height(x, z))
    }
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let n = self.size as usize + 1;
        let x = (x + self.size as f32 / 2.).clamp(0., self.size as f32);
        let z = (z + self.size as f32 / 2.).clamp(0., self.size as f32);
        let (ix, iz) = (x.floor() as usize, z.floor() as usize);
        let (jx, jz) = ((ix + 1).min(n - 1), (iz + 1).min(n - 1));
        let (fx, fz) = (x.fract(), z.fract());
        let a = self.heights[iz * n + ix];
        let b = self.heights[iz * n + jx];
        let c = self.heights[jz * n + ix];
        let d = self.heights[jz * n + jx];
        if fx + fz <= 1. {
            a + (b - a) * fx + (c - a) * fz
        } else {
            d + (c - d) * (1. - fx) + (b - d) * (1. - fz)
        }
    }
    pub fn sculpt(&mut self, center: Vec3, radius: f32, amount: f32) {
        let n = self.size as usize + 1;
        for z in 0..n {
            for x in 0..n {
                let distance = glam::Vec2::new(
                    x as f32 - self.size as f32 / 2. - center.x,
                    z as f32 - self.size as f32 / 2. - center.z,
                )
                .length();
                if distance < radius {
                    self.heights[z * n + x] += amount * (1. - distance / radius);
                }
            }
        }
        self.revision += 1;
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClassInstance {
    pub rust_type: String,
    #[serde(default)]
    pub properties: BTreeMap<String, serde_json::Value>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClassDefinition {
    pub rust_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    pub source: String,
    pub description: String,
}
fn default_entry_scene() -> String {
    "Assets/Scenes/main.json".into()
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    #[serde(default = "default_entry_scene")]
    pub entry_scene: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_binary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_manifest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_crate: Option<String>,
    #[serde(default)]
    pub class_export: bool,
    #[serde(default)]
    pub classes: Vec<ClassDefinition>,
    #[serde(default)]
    pub initial_settings: crate::settings::GameSettings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_player_prefab: Option<String>,
    pub prefabs: BTreeMap<String, SceneEntity>,
    pub camera: Camera,
    pub actions: BTreeMap<String, String>,
    pub modules: Vec<String>,
    pub ram_budget_mb: u32,
    pub vram_budget_mb: u32,
}
impl Default for Project {
    fn default() -> Self {
        Self {
            name: "Meu projeto".into(),
            entry_scene: default_entry_scene(),
            runtime_binary: None,
            code_manifest: None,
            game_crate: None,
            class_export: false,
            classes: vec![],
            initial_settings: Default::default(),
            default_player_prefab: None,
            prefabs: BTreeMap::new(),
            camera: Camera::default(),
            actions: BTreeMap::from([
                ("Move".into(), "WASD".into()),
                ("Jump".into(), "Space".into()),
                ("Fire".into(), "MouseLeft".into()),
                ("Reload".into(), "R".into()),
                ("ToggleCameraPerspective".into(), "V".into()),
                ("Interact".into(), "E".into()),
            ]),
            modules: vec!["physics".into(), "audio".into(), "navigation".into()],
            ram_budget_mb: 1024,
            vram_budget_mb: 512,
        }
    }
}
/// Optional safety volume for characters, in world metres. Falling below min.y
/// returns a player to SpawnPoint (feet position), or to its initial position.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, SceneType)]
pub struct WorldBounds {
    pub min: Vec3,
    pub max: Vec3,
}
impl Default for WorldBounds {
    fn default() -> Self {
        Self {
            min: Vec3::new(-15.5, -12., -15.5),
            max: Vec3::new(15.5, 128., 15.5),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub version: u32,
    pub name: String,
    pub environment: Environment,
    pub terrain: Terrain,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world_bounds: Option<WorldBounds>,
    pub entities: Vec<SceneEntity>,
    pub warnings: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vegetation: Vec<crate::vegetation::VegetationLayer>,
}
impl Scene {
    pub fn new(project: &Project) -> Self {
        let mut warnings = vec![];
        let mut player = match project.default_player_prefab.as_ref() {
            Some(key) => project.prefabs.get(key).cloned().unwrap_or_else(|| {
                warnings.push(format!("Prefab de jogador inválido: {key}; usando Living"));
                SceneEntity::living()
            }),
            None => SceneEntity::living(),
        };
        player.id = next_id();
        player.camera = Some(project.camera.clone());
        let mut spawn = SceneEntity::primitive(Primitive::Cube, Vec3::new(0., 0.1, 0.));
        spawn.name = "SpawnPoint".into();
        spawn.mesh = None;
        spawn.collider = None;
        spawn.spawn_point = true;
        Self {
            version: 1,
            name: "Nova cena".into(),
            environment: Environment::default(),
            terrain: Terrain::default(),
            world_bounds: Some(WorldBounds::default()),
            entities: vec![spawn, player],
            warnings,
            vegetation: vec![],
        }
    }
    pub fn entity(&self, id: EntityId) -> Option<&SceneEntity> {
        self.entities.iter().find(|e| e.id == id)
    }
    pub fn enabled_in_hierarchy(&self, id: EntityId) -> bool {
        let mut current = Some(id);
        for _ in 0..=self.entities.len() {
            let Some(id) = current else { return true };
            let Some(entity) = self.entity(id) else {
                return false;
            };
            if !entity.enabled {
                return false;
            }
            current = entity.parent;
        }
        false
    }
    pub fn world_position(&self, id: EntityId) -> Vec3 {
        self.world_matrix(id).transform_point3(Vec3::ZERO)
    }
    pub fn world_matrix(&self, id: EntityId) -> glam::Mat4 {
        fn walk(s: &Scene, id: EntityId, depth: usize) -> glam::Mat4 {
            if depth > s.entities.len() {
                return glam::Mat4::IDENTITY;
            }
            s.entity(id)
                .map(|e| {
                    let local = glam::Mat4::from_scale_rotation_translation(
                        e.transform.scale,
                        e.transform.rotation_quat(),
                        e.transform.position,
                    );
                    e.parent
                        .map(|p| walk(s, p, depth + 1))
                        .unwrap_or(glam::Mat4::IDENTITY)
                        * local
                })
                .unwrap_or(glam::Mat4::IDENTITY)
        }
        walk(self, id, 0)
    }
    pub fn validate(&self) -> Result<(), String> {
        self.environment.wind.validate()?;
        if self
            .environment
            .exposure_ev100
            .is_some_and(|ev| !ev.is_finite() || !(-6. ..=20.).contains(&ev))
        {
            return Err("Exposição da cena inválida".into());
        }
        if self.version != 1 {
            return Err("Versão de cena incompatível".into());
        }
        if self.terrain.size == 0
            || self.terrain.size > 512
            || self.terrain.heights.len() != (self.terrain.size as usize + 1).pow(2)
            || self.terrain.heights.iter().any(|h| !h.is_finite())
        {
            return Err("Dados de terreno inválidos".into());
        }
        crate::vegetation::validate_layers(self)?;
        if let Some(bounds) = &self.world_bounds
            && (!bounds.min.is_finite()
                || !bounds.max.is_finite()
                || !bounds.min.cmplt(bounds.max).all())
        {
            return Err("Limites do mundo inválidos".into());
        }
        let mut ids = std::collections::HashSet::new();
        for e in &self.entities {
            if e.id == 0 || !ids.insert(e.id) {
                return Err("ID persistente duplicado".into());
            }
            if !e.transform.position.is_finite()
                || !e.transform.rotation.is_finite()
                || !e.transform.scale.is_finite()
                || e.transform.scale.min_element() <= 0.
            {
                return Err("Transform inválido".into());
            }
            NEXT.fetch_max(e.id.saturating_add(1), Ordering::Relaxed);
            let nonnegative = |v: f32| v.is_finite() && v >= 0.;
            if !e.velocity.is_finite() {
                return Err(format!("Velocidade inválida: {}", e.name));
            }
            if let Some(c) = &e.collider
                && (!nonnegative(c.friction) || !nonnegative(c.restitution))
            {
                return Err(format!("Material físico inválido: {}", e.name));
            }
            if let Some(b) = &e.rigid_body
                && (!b.mass_kg.is_finite()
                    || b.mass_kg <= 0.
                    || !nonnegative(b.linear_damping)
                    || !nonnegative(b.angular_damping))
            {
                return Err(format!("RigidBody inválido: {}", e.name));
            }
            if let Some(c) = &e.character_controller
                && (!nonnegative(c.push_force_newtons)
                    || !nonnegative(c.step_height)
                    || !nonnegative(c.snap_distance)
                    || !nonnegative(c.jump_speed)
                    || !c.slope_degrees.is_finite()
                    || !(0. ..90.).contains(&c.slope_degrees))
            {
                return Err(format!("CharacterController inválido: {}", e.name));
            }
            if let Some(config) = &e.destructible {
                config.validate()?;
                let ids = config
                    .fragments
                    .iter()
                    .copied()
                    .collect::<std::collections::HashSet<_>>();
                if ids.len() != config.fragments.len()
                    || ids.iter().any(|id| {
                        self.entity(*id)
                            .is_none_or(|part| part.parent != Some(e.id))
                    })
                {
                    return Err(format!("Fragmentos inválidos: {}", e.name));
                }
            }
            if let Some(f) = &e.footsteps
                && (!f.stride_metres.is_finite()
                    || f.stride_metres <= 0.
                    || !nonnegative(f.distance)
                    || !nonnegative(f.volume)
                    || f.volume > 1.
                    || f.fallback_sounds
                        .iter()
                        .chain(f.surface_sounds.values().flatten())
                        .any(|p| !crate::audio::valid_sample_path(p)))
            {
                return Err(format!("Passada inválida: {}", e.name));
            }
            if let Some(source) = e
                .footsteps
                .as_ref()
                .and_then(|f| f.animation_source.as_ref())
                && self.entity(source.id).is_none_or(|e| e.animator.is_none())
            {
                return Err(format!("Referência de Animator inválida: {}", e.name));
            }
            if let Some(anchor) = &e.camera_anchor
                && (anchor.camera == e.id
                    || self
                        .entity(anchor.camera)
                        .is_none_or(|target| target.camera.is_none()))
            {
                return Err(format!("CameraAnchor inválido: {}", e.name));
            }
            if let Some(socket) = &e.bone_socket
                && (socket.rig == e.id
                    || socket.bone.trim().is_empty()
                    || self
                        .entity(socket.rig)
                        .is_none_or(|rig| rig.gltf_asset.is_none()))
            {
                return Err(format!("BoneSocket inválido: {}", e.name));
            }
            if let Some(a) = &e.audio
                && (!nonnegative(a.volume)
                    || a.volume > 1.
                    || (!a.path.is_empty() && !crate::audio::valid_sample_path(&a.path)))
            {
                return Err(format!("AudioSource inválido: {}", e.name));
            }
            if let Some(a) = &e.animator
                && (!a.speed.is_finite()
                    || a.speed.abs() > 32.
                    || !a.duration_seconds.is_finite()
                    || a.duration_seconds <= 0.
                    || a.duration_seconds > 86400.
                    || a.foot_markers.len() > 128
                    || a.foot_markers
                        .iter()
                        .any(|m| !m.is_finite() || *m < 0. || *m >= a.duration_seconds))
            {
                return Err(format!("Animator inválido: {}", e.name));
            }
            if let Some(nav) = &e.navigation
                && (!nonnegative(nav.speed) || nav.patrol.iter().any(|p| !p.is_finite()))
            {
                return Err(format!("NavigationAgent inválido: {}", e.name));
            }
            if let Some(living) = &e.living
                && (!living.health.is_finite() || !nonnegative(living.speed))
            {
                return Err(format!("Living inválido: {}", e.name));
            }
            if let Some(rig) = &e.ragdoll {
                for (index, bone) in rig.setup.iter().enumerate() {
                    if !bone.center.is_finite()
                        || !bone.joint_origin.is_finite()
                        || !bone.rotation.is_finite()
                        || bone.rotation.length_squared() < 0.0001
                        || !bone.node_rotation.is_finite()
                        || bone.node_rotation.length_squared() < 0.0001
                        || !bone.radius.is_finite()
                        || bone.radius <= 0.
                        || !nonnegative(bone.half_length)
                        || !bone.mass_kg.is_finite()
                        || bone.mass_kg <= 0.
                    {
                        return Err(format!("Osso de ragdoll inválido: {}", bone.name));
                    }
                    let mut visited = std::collections::HashSet::from([index]);
                    let mut parent = bone.parent;
                    while let Some(p) = parent {
                        if !visited.insert(p) {
                            return Err("Ciclo no ragdoll".into());
                        }
                        parent = rig.setup.get(p).ok_or("Pai de ragdoll inválido")?.parent;
                    }
                }
            }
        }
        if !self.environment.minutes.is_finite()
            || !self.environment.day_seconds.is_finite()
            || self.environment.day_seconds <= 0.
        {
            return Err("Relógio inválido".into());
        }
        for e in &self.entities {
            let mut visited = std::collections::HashSet::from([e.id]);
            let mut parent = e.parent;
            while let Some(id) = parent {
                if !visited.insert(id) {
                    return Err("Ciclo na hierarquia".into());
                }
                parent = self.entity(id).ok_or("Referência de pai inválida")?.parent;
            }
        }
        Ok(())
    }
    pub fn apply_editable(&mut self, runtime: &Self, selected: Option<EntityId>) {
        for e in &mut self.entities {
            if selected.is_some_and(|id| id != e.id) {
                continue;
            }
            if let Some(update) = runtime.entity(e.id) {
                let id = e.id;
                *e = update.clone();
                e.id = id;
                e.velocity = Vec3::ZERO;
                if let Some(f) = &mut e.footsteps {
                    f.distance = 0.;
                }
                if let Some(r) = &mut e.ragdoll {
                    r.poses.clear();
                }
            }
        }
        if selected.is_none() {
            self.environment = runtime.environment.clone();
            self.environment.wind_seconds = 0.;
            self.environment.wind_transition = None;
            self.terrain = runtime.terrain.clone();
            self.vegetation = runtime.vegetation.clone();
        }
    }
}
#[derive(Default)]
pub struct History {
    undo: Vec<Scene>,
    redo: Vec<Scene>,
}
impl History {
    pub fn checkpoint(&mut self, scene: &Scene) {
        self.undo.push(scene.clone());
        if self.undo.len() > 128 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    pub fn undo(&mut self, scene: &mut Scene) {
        if let Some(old) = self.undo.pop() {
            self.redo.push(scene.clone());
            *scene = old;
        }
    }
    pub fn redo(&mut self, scene: &mut Scene) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(scene.clone());
            *scene = next;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefab_fallback_and_next_scene() {
        let mut p = Project::default();
        let s = Scene::new(&p);
        assert!(s.warnings.is_empty());
        p.default_player_prefab = Some("missing".into());
        assert_eq!(Scene::new(&p).warnings.len(), 1);
        p.prefabs.insert("missing".into(), SceneEntity::living());
        assert!(Scene::new(&p).warnings.is_empty());
        assert_eq!(s.environment.time(), "12:00");
    }
    #[test]
    fn persistent_apply_and_undo() {
        let mut s = Scene::new(&Default::default());
        let mut runtime = s.clone();
        let id = s.entities[1].id;
        runtime.entities[1].transform.position.x = 15.;
        let mut h = History::default();
        h.checkpoint(&s);
        s.apply_editable(&runtime, Some(id));
        assert_eq!(s.entity(id).unwrap().transform.position.x, 15.);
        h.undo(&mut s);
        assert_eq!(s.entity(id).unwrap().transform.position.x, 0.);
        #[derive(SceneType)]
        struct ExampleMonster {
            #[base]
            living: Living,
        }
        assert_eq!(ExampleMonster::fields()[0].2, "base");
        let example = ExampleMonster {
            living: Living::default(),
        };
        assert_eq!(example.living.health, 100.);
        assert!(EntityRef::<Living>::new(id).resolve(&s).is_some());
    }
}
