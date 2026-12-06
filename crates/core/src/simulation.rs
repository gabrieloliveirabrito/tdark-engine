use crate::{
    audio::{AnimationPlayback, FootstepEvent, FootstepMode, MAX_PENDING_FOOTSTEPS},
    navigation::{NavMesh, NavPath},
    physics::{FIXED_DT, Physics, QueryOptions},
    scene::{EntityId, Scene, SceneEntity, Terrain, Transform},
};
use glam::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InputRay {
    pub origin: Vec3,
    pub direction: Vec3,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InputFrame {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub actions: BTreeMap<String, u64>,
    pub direction: Vec3,
    pub jump: bool,
    pub interact: bool,
    pub paused: bool,
    pub stop: bool,
    pub sequence: u64,
    #[serde(default)]
    pub look_direction: Vec3,
    /// Ray through the center of the camera image displayed to the player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aim_ray: Option<InputRay>,
    #[serde(default)]
    pub jump_serial: u64,
    #[serde(default)]
    pub interact_serial: u64,
    #[serde(default)]
    pub acknowledged_footstep: u64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RuntimeMetrics {
    pub tick: u64,
    pub simulation_ms: f32,
    pub memory_bytes: u64,
    pub contacts: usize,
    pub footstep_count: u64,
    #[serde(default)]
    pub audio_events_dropped: u64,
    #[serde(default)]
    pub nav_polygons: usize,
    #[serde(default)]
    pub nav_revision: u64,
    #[serde(default)]
    pub nav_tiles_rebuilt: usize,
    #[serde(default)]
    pub terrain_tiles_rebuilt: usize,
    #[serde(default)]
    pub routes_rebuilt: u64,
    #[serde(default)]
    pub boundary_recoveries: u64,
    #[serde(default)]
    pub game_ms: Option<f32>,
    #[serde(default)]
    pub navigation_ms: Option<f32>,
    #[serde(default)]
    pub navigation_peak_ms: Option<f32>,
    #[serde(default)]
    pub routing_ms: Option<f32>,
    #[serde(default)]
    pub physics_ms: Option<f32>,
}

// Native diagnostics only: Instant is not available in the bare Wasm host.
#[derive(Default)]
struct TickTimer {
    #[cfg(not(target_arch = "wasm32"))]
    started: Option<std::time::Instant>,
}
impl TickTimer {
    fn start() -> Self {
        Self {
            #[cfg(not(target_arch = "wasm32"))]
            started: Some(std::time::Instant::now()),
        }
    }
    fn ms(&self) -> Option<f32> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(started) = self.started {
            return Some(started.elapsed().as_secs_f32() * 1000.);
        }
        None
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EntityPose {
    pub transform: Transform,
    pub ragdoll: Vec<Transform>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct WorldBoundsEdit {
    pub value: Option<crate::scene::WorldBounds>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SceneEdit {
    pub sequence: u64,
    pub entities: Vec<SceneEntity>,
    #[serde(default)]
    pub before_entities: BTreeMap<EntityId, SceneEntity>,
    pub removed: Vec<EntityId>,
    pub terrain: Option<Terrain>,
    pub environment: Option<crate::clock::Environment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vegetation: Option<Vec<crate::vegetation::VegetationLayer>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world_bounds: Option<WorldBoundsEdit>,
}
impl SceneEdit {
    pub fn between(sequence: u64, before: &Scene, after: &Scene) -> Self {
        Self {
            sequence,
            entities: after
                .entities
                .iter()
                .filter(|e| before.entity(e.id) != Some(*e))
                .cloned()
                .collect(),
            before_entities: before
                .entities
                .iter()
                .filter(|e| after.entity(e.id).is_some_and(|after| after != *e))
                .map(|e| (e.id, e.clone()))
                .collect(),
            removed: before
                .entities
                .iter()
                .filter(|e| after.entity(e.id).is_none())
                .map(|e| e.id)
                .collect(),
            terrain: (before.terrain != after.terrain).then(|| after.terrain.clone()),
            environment: (before.environment != after.environment)
                .then(|| after.environment.clone()),
            vegetation: (before.vegetation != after.vegetation).then(|| after.vegetation.clone()),
            world_bounds: (before.world_bounds != after.world_bounds).then(|| WorldBoundsEdit {
                value: after.world_bounds.clone(),
            }),
        }
    }
    pub fn apply(&self, scene: &mut Scene) -> Result<(), String> {
        scene.entities.retain(|e| !self.removed.contains(&e.id));
        for e in &self.entities {
            if let Some(old) = scene.entities.iter_mut().find(|old| old.id == e.id) {
                *old = if let Some(before) = self.before_entities.get(&e.id) {
                    merge_entity(before, e, old)?
                } else {
                    e.clone()
                };
            } else {
                scene.entities.push(e.clone());
            }
        }
        if let Some(t) = &self.terrain {
            scene.terrain = t.clone();
        }
        if let Some(e) = &self.environment {
            scene.environment = e.clone();
        }
        if let Some(v) = &self.vegetation {
            scene.vegetation = v.clone();
        }
        if let Some(bounds) = &self.world_bounds {
            scene.world_bounds = bounds.value.clone();
        }
        Ok(())
    }
    pub fn merge(&mut self, new: Self) -> Result<(), String> {
        self.sequence = new.sequence;
        for e in new.entities {
            self.removed.retain(|id| *id != e.id);
            if let Some(old) = self.entities.iter_mut().find(|old| old.id == e.id) {
                *old = if let Some(before) = new.before_entities.get(&e.id) {
                    merge_entity(before, &e, old)?
                } else {
                    e
                };
            } else {
                self.entities.push(e);
            }
        }
        for id in new.removed {
            self.entities.retain(|e| e.id != id);
            if !self.removed.contains(&id) {
                self.removed.push(id);
            }
        }
        if new.terrain.is_some() {
            self.terrain = new.terrain;
        }
        if new.environment.is_some() {
            self.environment = new.environment;
        }
        if new.vegetation.is_some() {
            self.vegetation = new.vegetation;
        }
        if new.world_bounds.is_some() {
            self.world_bounds = new.world_bounds;
        }
        for (id, before) in new.before_entities {
            self.before_entities.entry(id).or_insert(before);
        }
        Ok(())
    }
}
fn merge_entity(
    before: &SceneEntity,
    after: &SceneEntity,
    current: &SceneEntity,
) -> Result<SceneEntity, String> {
    let before = serde_json::to_value(before).map_err(|e| e.to_string())?;
    let after = serde_json::to_value(after).map_err(|e| e.to_string())?;
    let mut current = serde_json::to_value(current).map_err(|e| e.to_string())?;
    fn patch(
        before: &serde_json::Value,
        after: &serde_json::Value,
        current: &mut serde_json::Value,
    ) {
        if before == after {
            return;
        }
        match (before, after, &mut *current) {
            (
                serde_json::Value::Object(a),
                serde_json::Value::Object(b),
                serde_json::Value::Object(c),
            ) => {
                for (key, value) in b {
                    if let (Some(old), Some(current)) = (a.get(key), c.get_mut(key)) {
                        patch(old, value, current);
                    } else {
                        c.insert(key.clone(), value.clone());
                    }
                }
                for key in a.keys() {
                    if !b.contains_key(key) {
                        c.remove(key);
                    }
                }
            }
            (
                serde_json::Value::Array(a),
                serde_json::Value::Array(b),
                serde_json::Value::Array(c),
            ) if a.len() == b.len() && b.len() == c.len() => {
                for ((before, after), current) in a.iter().zip(b).zip(c) {
                    patch(before, after, current);
                }
            }
            _ => *current = after.clone(),
        }
    }
    patch(&before, &after, &mut current);
    serde_json::from_value(current).map_err(|e| e.to_string())
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snapshot {
    pub scene: Scene,
    pub metrics: RuntimeMetrics,
    pub footstep_events: Vec<FootstepEvent>,
    #[serde(default)]
    pub animation_playback: BTreeMap<EntityId, AnimationPlayback>,
    #[serde(default)]
    pub previous_poses: BTreeMap<EntityId, EntityPose>,
    #[serde(default)]
    pub interpolation_alpha: f32,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub sample_sequence: u64,
    #[serde(default)]
    pub last_edit_sequence: u64,
    #[serde(default)]
    pub edit_error: Option<String>,
    #[serde(default)]
    pub routes: BTreeMap<EntityId, NavPath>,
}
/// Transport only modified scene data across the script-library boundary.
/// Terrain recipes remain owned by both endpoints instead of being serialized every frame.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SnapshotDelta {
    pub edit: SceneEdit,
    pub scene_version: u32,
    pub scene_name: String,
    pub scene_warnings: Vec<String>,
    pub metrics: RuntimeMetrics,
    pub footstep_events: Vec<FootstepEvent>,
    pub animation_playback: BTreeMap<EntityId, AnimationPlayback>,
    pub previous_poses: BTreeMap<EntityId, EntityPose>,
    pub interpolation_alpha: f32,
    pub paused: bool,
    pub sample_sequence: u64,
    pub last_edit_sequence: u64,
    pub edit_error: Option<String>,
    pub routes: BTreeMap<EntityId, NavPath>,
}
impl SnapshotDelta {
    pub fn between(previous: &Scene, next: &Snapshot) -> Self {
        let mut edit = SceneEdit::between(next.sample_sequence, previous, &next.scene);
        // This channel is authoritative. Do not merge editor mutations into its private cache.
        edit.before_entities.clear();
        Self {
            edit,
            scene_version: next.scene.version,
            scene_name: next.scene.name.clone(),
            scene_warnings: next.scene.warnings.clone(),
            metrics: next.metrics.clone(),
            footstep_events: next.footstep_events.clone(),
            animation_playback: next.animation_playback.clone(),
            previous_poses: next.previous_poses.clone(),
            interpolation_alpha: next.interpolation_alpha,
            paused: next.paused,
            sample_sequence: next.sample_sequence,
            last_edit_sequence: next.last_edit_sequence,
            edit_error: next.edit_error.clone(),
            routes: next.routes.clone(),
        }
    }
    pub fn apply(self, snapshot: &mut Snapshot) -> Result<(), String> {
        self.edit.apply(&mut snapshot.scene)?;
        snapshot.scene.version = self.scene_version;
        snapshot.scene.name = self.scene_name;
        snapshot.scene.warnings = self.scene_warnings;
        snapshot.metrics = self.metrics;
        snapshot.footstep_events = self.footstep_events;
        snapshot.animation_playback = self.animation_playback;
        snapshot.previous_poses = self.previous_poses;
        snapshot.interpolation_alpha = self.interpolation_alpha;
        snapshot.paused = self.paused;
        snapshot.sample_sequence = self.sample_sequence;
        snapshot.last_edit_sequence = self.last_edit_sequence;
        snapshot.edit_error = self.edit_error;
        snapshot.routes = self.routes;
        Ok(())
    }
}
fn blend(a: &Transform, b: &Transform, alpha: f32) -> Transform {
    let q = a.rotation_quat().slerp(b.rotation_quat(), alpha);
    let (y, x, z) = q.to_euler(glam::EulerRot::YXZ);
    Transform {
        position: a.position.lerp(b.position, alpha),
        rotation: Vec3::new(x, y, z) * (180. / std::f32::consts::PI),
        scale: a.scale.lerp(b.scale, alpha),
    }
}
impl Snapshot {
    pub fn initial(scene: Scene) -> Self {
        Self {
            scene,
            metrics: Default::default(),
            footstep_events: vec![],
            animation_playback: BTreeMap::new(),
            previous_poses: BTreeMap::new(),
            interpolation_alpha: 1.,
            paused: false,
            sample_sequence: 0,
            last_edit_sequence: 0,
            edit_error: None,
            routes: BTreeMap::new(),
        }
    }
    pub fn transform(&self, id: EntityId, alpha: f32) -> Option<Transform> {
        let e = self.scene.entity(id)?;
        Some(
            self.previous_poses
                .get(&id)
                .map(|p| blend(&p.transform, &e.transform, alpha.clamp(0., 1.)))
                .unwrap_or_else(|| e.transform.clone()),
        )
    }
    pub fn world_matrix(&self, id: EntityId, alpha: f32) -> glam::Mat4 {
        fn walk(s: &Snapshot, id: EntityId, alpha: f32, depth: usize) -> glam::Mat4 {
            if depth > s.scene.entities.len() {
                return glam::Mat4::IDENTITY;
            }
            let Some(t) = s.transform(id, alpha) else {
                return glam::Mat4::IDENTITY;
            };
            let local =
                glam::Mat4::from_scale_rotation_translation(t.scale, t.rotation_quat(), t.position);
            s.scene
                .entity(id)
                .and_then(|e| e.parent)
                .map(|p| walk(s, p, alpha, depth + 1))
                .unwrap_or(glam::Mat4::IDENTITY)
                * local
        }
        walk(self, id, alpha, 0)
    }
    pub fn ragdoll_pose(&self, id: EntityId, index: usize, alpha: f32) -> Option<Transform> {
        let pose = self.scene.entity(id)?.ragdoll.as_ref()?.poses.get(index)?;
        Some(
            self.previous_poses
                .get(&id)
                .and_then(|p| p.ragdoll.get(index))
                .map(|old| blend(old, pose, alpha.clamp(0., 1.)))
                .unwrap_or_else(|| pose.clone()),
        )
    }
}
pub struct Simulation {
    game: Box<dyn crate::game::GameCode>,
    pub scene: Scene,
    pub physics: Physics,
    pub nav: NavMesh,
    pub metrics: RuntimeMetrics,
    pub footsteps: VecDeque<FootstepEvent>,
    pub animation_playback: BTreeMap<EntityId, AnimationPlayback>,
    accumulator: f32,
    previous_poses: BTreeMap<EntityId, EntityPose>,
    routes: BTreeMap<EntityId, NavPath>,
    failed_routes: BTreeMap<EntityId, (u64, Vec3)>,
    initial_positions: BTreeMap<EntityId, Vec3>,
    paused: bool,
    pending_jump: bool,
    pending_interact: bool,
    last_input_sequence: Option<u64>,
    last_jump_serial: u64,
    last_interact_serial: u64,
    sample_sequence: u64,
    pub last_edit_sequence: u64,
    pub edit_error: Option<String>,
}
impl Simulation {
    pub fn new(scene: Scene) -> Self {
        let physics = Physics::new(&scene);
        let nav = NavMesh::build(&scene);
        let previous_poses = poses(&scene);
        let initial_positions = scene
            .entities
            .iter()
            .map(|entity| (entity.id, scene.world_position(entity.id)))
            .collect();
        Self {
            game: crate::game::empty_game(),
            scene,
            physics,
            nav,
            metrics: Default::default(),
            footsteps: VecDeque::new(),
            animation_playback: BTreeMap::new(),
            accumulator: 0.,
            previous_poses,
            routes: BTreeMap::new(),
            failed_routes: BTreeMap::new(),
            initial_positions,
            paused: false,
            pending_jump: false,
            pending_interact: false,
            last_input_sequence: None,
            last_jump_serial: 0,
            last_interact_serial: 0,
            sample_sequence: 0,
            last_edit_sequence: 0,
            edit_error: None,
        }
    }
    pub fn advance(&mut self, dt: f32, input: &InputFrame) {
        self.footsteps
            .retain(|e| e.sequence > input.acknowledged_footstep);
        self.paused = input.paused;
        if self.last_input_sequence != Some(input.sequence) {
            self.pending_jump |= input.jump && input.jump_serial == 0;
            self.pending_interact |= input.interact && input.interact_serial == 0;
            self.last_input_sequence = Some(input.sequence);
        }
        if input.jump_serial != 0 && input.jump_serial != self.last_jump_serial {
            self.pending_jump = true;
            self.last_jump_serial = input.jump_serial;
        }
        if input.interact_serial != 0 && input.interact_serial != self.last_interact_serial {
            self.pending_interact = true;
            self.last_interact_serial = input.interact_serial;
        }
        if input.paused {
            self.pending_jump = false;
            self.pending_interact = false;
            return;
        }
        self.accumulator = (self.accumulator + dt.clamp(0., 0.25)).min(0.25);
        while self.accumulator >= FIXED_DT {
            let mut frame = input.clone();
            frame.jump = std::mem::take(&mut self.pending_jump);
            frame.interact = std::mem::take(&mut self.pending_interact);
            self.tick(&frame);
            self.accumulator -= FIXED_DT;
        }
    }
    pub fn tick(&mut self, input: &InputFrame) {
        self.paused = input.paused;
        if input.paused {
            return;
        }
        let tick_timer = TickTimer::start();
        let game_timer = TickTimer::start();
        self.game.receive_input(input);
        self.game
            .before_physics(&mut self.scene, &self.physics, FIXED_DT);
        self.metrics.game_ms = game_timer.ms();
        self.break_damaged_prefabs();
        self.physics.sync_character_poses(&self.scene);
        self.physics.sync_enabled(&self.scene);
        let player = self
            .scene
            .entities
            .iter()
            .find(|e| e.player_input.is_some() && self.scene.enabled_in_hierarchy(e.id))
            .map(|e| e.id);
        self.previous_poses = poses(&self.scene);
        let terrain = self.physics.update_terrain(&self.scene.terrain);
        self.metrics.terrain_tiles_rebuilt = terrain.rebuilt.len();
        let nav_timer = TickTimer::start();
        let nav = self.nav.update(&self.scene, &self.physics.terrain);
        self.metrics.navigation_ms = nav_timer.ms();
        if let Some(ms) = self.metrics.navigation_ms {
            self.metrics.navigation_peak_ms =
                Some(self.metrics.navigation_peak_ms.unwrap_or(0.).max(ms));
        }
        self.metrics.routing_ms = self.metrics.navigation_ms.map(|_| 0.);
        self.metrics.nav_tiles_rebuilt = nav.rebuilt.len();
        self.metrics.nav_polygons = self.nav.polygon_count();
        self.metrics.nav_revision = self.nav.revision;
        let mut before = self
            .scene
            .entities
            .iter()
            .map(|e| (e.id, self.scene.world_position(e.id)))
            .collect::<std::collections::HashMap<_, _>>();
        for e in &self.scene.entities {
            if !e.enabled {
                continue;
            }
            let Some(living) = &e.living else {
                continue;
            };
            let position = self.scene.world_position(e.id);
            let (dir, speed, jump) = if living.health <= 0. {
                (Vec3::ZERO, 0., false)
            } else if let Some(agent) = &e.navigation {
                let target = agent
                    .target
                    .and_then(|id| self.scene.entity(id))
                    .map(|p| self.scene.world_position(p.id))
                    .unwrap_or_else(|| {
                        agent
                            .patrol
                            .get(agent.patrol_index)
                            .copied()
                            .unwrap_or(position)
                    });
                let distance = (target - position).with_y(0.).length();
                let stale = self.routes.get(&e.id).is_none_or(|p| {
                    p.revision != self.nav.revision || (p.goal - target).with_y(0.).length() > 0.5
                });
                let known_failure =
                    self.failed_routes
                        .get(&e.id)
                        .is_some_and(|(revision, goal)| {
                            *revision == self.nav.revision
                                && (*goal - target).with_y(0.).length() <= 0.5
                        });
                if stale && !known_failure {
                    let route_timer = TickTimer::start();
                    self.metrics.routes_rebuilt += 1;
                    if let Some(path) = self.nav.path(position, target) {
                        self.routes.insert(e.id, path);
                        self.failed_routes.remove(&e.id);
                    } else {
                        self.routes.remove(&e.id);
                        self.failed_routes.insert(e.id, (self.nav.revision, target));
                    }
                    if let Some(ms) = route_timer.ms() {
                        self.metrics.routing_ms = Some(self.metrics.routing_ms.unwrap_or(0.) + ms);
                    }
                }
                let desired = if distance > 1.2 {
                    self.routes
                        .get_mut(&e.id)
                        .and_then(|p| p.next_point(position))
                        .map(|p| (p - position).with_y(0.).normalize_or_zero() * agent.speed)
                        .unwrap_or(Vec3::ZERO)
                } else {
                    Vec3::ZERO
                };
                let velocity = self.nav.avoid(&self.scene, e.id, desired);
                (velocity.normalize_or_zero(), velocity.length(), false)
            } else {
                (
                    input.direction.clamp_length_max(1.),
                    living.speed,
                    input.jump,
                )
            };
            self.physics.move_character(e.id, dir, speed, jump);
        }
        let look = if input.look_direction.length_squared() > 0. {
            input.look_direction.normalize_or_zero()
        } else {
            -Vec3::Z
        };
        if input.interact
            && let Some(player) = player.and_then(|id| self.scene.entity(id))
            && let Some(hit) = self.physics.raycast(
                self.scene.world_position(player.id),
                look,
                3.,
                QueryOptions {
                    ignore: Some(player.id),
                    ..Default::default()
                },
            )
        {
            self.physics.impulse(hit.entity, look * 8. + Vec3::Y * 2.);
        }
        let physics_timer = TickTimer::start();
        self.physics.step();
        self.physics.sync(&mut self.scene);
        for impact in &self.physics.impacts {
            self.scene.damage(
                impact.first,
                crate::destruction::DamageSource::Impact {
                    energy_j: impact.energy_j,
                    character: impact.second_character,
                },
            );
            self.scene.damage(
                impact.second,
                crate::destruction::DamageSource::Impact {
                    energy_j: impact.energy_j,
                    character: impact.first_character,
                },
            );
        }
        self.break_damaged_prefabs();
        self.metrics.physics_ms = physics_timer.ms();
        for id in self.enforce_world_bounds() {
            before.insert(id, self.scene.world_position(id));
        }
        self.scene.environment.tick(FIXED_DT, false);
        let surfaces = self
            .scene
            .entities
            .iter()
            .filter_map(|e| e.collider.as_ref().map(|c| (e.id, c.surface.clone())))
            .collect::<std::collections::HashMap<_, _>>();
        let after_positions = self
            .scene
            .entities
            .iter()
            .map(|e| (e.id, self.scene.world_position(e.id)))
            .collect::<BTreeMap<_, _>>();
        let mut marker_counts = BTreeMap::new();
        self.animation_playback.retain(|id, _| {
            self.scene.entity(*id).is_some_and(|e| {
                e.enabled && e.animator.is_some() && !e.ragdoll.as_ref().is_some_and(|r| r.enabled)
            })
        });
        for e in &self.scene.entities {
            if self.scene.enabled_in_hierarchy(e.id)
                && !e.ragdoll.as_ref().is_some_and(|r| r.enabled)
                && let Some(animator) = &e.animator
            {
                let state = self
                    .animation_playback
                    .entry(e.id)
                    .or_insert_with(|| AnimationPlayback::new(animator));
                marker_counts.insert(e.id, state.advance(animator, FIXED_DT));
            }
        }
        for e in &mut self.scene.entities {
            if !e.enabled {
                continue;
            }
            if let Some(nav) = &mut e.navigation
                && let Some(p) = nav.patrol.get(nav.patrol_index)
                && e.transform.position.distance(*p) < 1.5
            {
                nav.patrol_index = (nav.patrol_index + 1) % nav.patrol.len().max(1);
            }
            if let Some(f) = &mut e.footsteps
                && *self.physics.grounded.get(&e.id).unwrap_or(&false)
                && !e.ragdoll.as_ref().is_some_and(|r| r.enabled)
            {
                let distance = (after_positions[&e.id] - before[&e.id]).with_y(0.).length();
                let markers = f.mode == FootstepMode::AnimationMarkers
                    || (f.mode == FootstepMode::Auto
                        && (e.animator.is_some() || f.animation_source.is_some()));
                let animation_source = f.animation_source.as_ref().map(|r| r.id).unwrap_or(e.id);
                let count = if markers {
                    if distance > 0.0001 {
                        marker_counts.get(&animation_source).copied().unwrap_or(0)
                    } else {
                        0
                    }
                } else {
                    f.distance += distance;
                    let count = (f.distance / f.stride_metres).floor() as usize;
                    f.distance %= f.stride_metres;
                    count
                };
                if count > 0 {
                    let surface = self
                        .physics
                        .raycast(
                            after_positions[&e.id],
                            -Vec3::Y,
                            3.,
                            QueryOptions {
                                ignore: Some(e.id),
                                ..Default::default()
                            },
                        )
                        .and_then(|h| surfaces.get(&h.entity).cloned())
                        .unwrap_or_else(|| "stone".into());
                    f.last_surface = surface.clone();
                    self.metrics.audio_events_dropped +=
                        count.saturating_sub(MAX_PENDING_FOOTSTEPS) as u64;
                    for _ in 0..count.min(MAX_PENDING_FOOTSTEPS) {
                        self.metrics.footstep_count += 1;
                        if let Some(sample) =
                            f.sample(&surface, self.metrics.footstep_count.wrapping_add(e.id))
                        {
                            self.footsteps.push_back(FootstepEvent {
                                sequence: self.metrics.footstep_count,
                                tick: self.metrics.tick + 1,
                                entity: e.id,
                                position: after_positions[&e.id],
                                surface: surface.clone(),
                                sample: sample.into(),
                                volume: f.volume,
                            });
                        }
                    }
                }
            }
        }
        while self.footsteps.len() > MAX_PENDING_FOOTSTEPS {
            self.footsteps.pop_front();
            self.metrics.audio_events_dropped += 1;
        }
        self.metrics.tick += 1;
        self.metrics.contacts = self.physics.contacts.len();
        if let Some(ms) = tick_timer.ms() {
            self.metrics.simulation_ms = ms;
        }
    }
    fn break_damaged_prefabs(&mut self) {
        let roots = self
            .scene
            .entities
            .iter()
            .filter(|entity| {
                self.scene.enabled_in_hierarchy(entity.id)
                    && entity.destructible.as_ref().is_some_and(|config| {
                        !config.broken && config.health <= 0. && !config.fragments.is_empty()
                    })
            })
            .map(|entity| entity.id)
            .collect::<Vec<_>>();
        if roots.is_empty() {
            return;
        }
        let before = self.scene.clone();
        for root in roots {
            let _ = self.scene.break_prefab(root);
        }
        self.physics.reconcile(&before, &self.scene);
    }
    fn enforce_world_bounds(&mut self) -> Vec<EntityId> {
        let Some(bounds) = self.scene.world_bounds.clone() else {
            return Vec::new();
        };
        let spawn = self
            .scene
            .entities
            .iter()
            .find(|entity| entity.spawn_point && self.scene.enabled_in_hierarchy(entity.id))
            .map(|entity| self.scene.world_position(entity.id));
        let mut corrections = Vec::new();
        for entity in &self.scene.entities {
            if entity.body != crate::scene::BodyKind::Character
                || !self.scene.enabled_in_hierarchy(entity.id)
            {
                continue;
            }
            let (scale, _, position) = self
                .scene
                .world_matrix(entity.id)
                .to_scale_rotation_translation();
            self.initial_positions.entry(entity.id).or_insert(position);
            let half = entity.collider_dimensions() / entity.transform.scale * scale.abs() * 0.5;
            let min = bounds.min + half;
            let max = bounds.max - half;
            if !min.cmplt(max).all() {
                continue;
            }
            let fallen = position.y < bounds.min.y;
            let next = if fallen {
                let initial = self.initial_positions[&entity.id];
                if entity.player_input.is_some() {
                    spawn
                        .map(|feet| feet + Vec3::Y * (half.y + 0.05))
                        .unwrap_or(initial)
                } else {
                    initial
                }
            } else {
                position
            };
            let next = Vec3::new(
                next.x.clamp(min.x, max.x),
                if fallen {
                    next.y.clamp(min.y, max.y)
                } else {
                    next.y.min(max.y)
                },
                next.z.clamp(min.z, max.z),
            );
            if next != position {
                let parent = entity
                    .parent
                    .map(|id| self.scene.world_matrix(id))
                    .unwrap_or(glam::Mat4::IDENTITY);
                corrections.push((entity.id, parent.inverse().transform_point3(next), fallen));
            }
        }
        for (id, position, fallen) in &corrections {
            if let Some(entity) = self
                .scene
                .entities
                .iter_mut()
                .find(|entity| entity.id == *id)
            {
                entity.transform.position = *position;
                entity.velocity = Vec3::ZERO;
            }
            // Teleports must never interpolate through the void or emit walking sounds.
            if let Some(pose) = self.previous_poses.get_mut(id) {
                pose.transform.position = *position;
            }
            self.routes.remove(id);
            self.failed_routes.remove(id);
            if *fallen {
                self.metrics.boundary_recoveries += 1;
            }
        }
        if !corrections.is_empty() {
            self.physics.sync_character_poses(&self.scene);
        }
        corrections.into_iter().map(|(id, _, _)| id).collect()
    }
    pub fn snapshot(&mut self) -> Snapshot {
        self.sample_sequence += 1;
        Snapshot {
            scene: self.scene.clone(),
            metrics: self.metrics.clone(),
            footstep_events: self.footsteps.iter().cloned().collect(),
            animation_playback: self.animation_playback.clone(),
            previous_poses: self.previous_poses.clone(),
            interpolation_alpha: (self.accumulator / FIXED_DT).clamp(0., 1.),
            paused: self.paused,
            sample_sequence: self.sample_sequence,
            last_edit_sequence: self.last_edit_sequence,
            edit_error: self.edit_error.clone(),
            routes: self.routes.clone(),
        }
    }
    pub fn set_game(&mut self, game: Box<dyn crate::game::GameCode>) {
        self.game = game;
    }
    pub fn apply_edit(&mut self, edit: SceneEdit) -> Result<(), String> {
        self.last_edit_sequence = edit.sequence;
        let mut next = self.scene.clone();
        if let Err(e) = edit.apply(&mut next) {
            self.edit_error = Some(e.clone());
            return Err(e);
        }
        if let Err(e) = next.validate() {
            self.edit_error = Some(e.clone());
            return Err(e);
        }
        self.edit_error = None;
        let mut changed = self.physics.reconcile(&self.scene, &next);
        for entity in &next.entities {
            if self
                .scene
                .entity(entity.id)
                .is_none_or(|old| old.transform != entity.transform)
                && !changed.contains(&entity.id)
            {
                changed.push(entity.id);
            }
        }
        for id in changed {
            if let Some(entity) = next.entity(id) {
                self.previous_poses.insert(
                    id,
                    EntityPose {
                        transform: entity.transform.clone(),
                        ragdoll: entity
                            .ragdoll
                            .as_ref()
                            .map(|r| r.poses.clone())
                            .unwrap_or_default(),
                    },
                );
            } else {
                self.previous_poses.remove(&id);
            }
        }
        self.scene = next;
        self.nav.update(&self.scene, &self.physics.terrain);
        self.routes.retain(|id, _| self.scene.entity(*id).is_some());
        self.failed_routes
            .retain(|id, _| self.scene.entity(*id).is_some());
        Ok(())
    }
}
fn poses(scene: &Scene) -> BTreeMap<EntityId, EntityPose> {
    scene
        .entities
        .iter()
        .map(|e| {
            (
                e.id,
                EntityPose {
                    transform: e.transform.clone(),
                    ragdoll: e
                        .ragdoll
                        .as_ref()
                        .map(|r| r.poses.clone())
                        .unwrap_or_default(),
                },
            )
        })
        .collect()
}
