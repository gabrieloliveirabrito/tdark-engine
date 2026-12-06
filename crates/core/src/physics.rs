use crate::{
    scene::{BodyKind, CharacterController, EntityId, Primitive, Scene, SceneEntity, Terrain},
    terrain::{BakeDelta, TerrainBake, TileId},
};
use glam::Vec3;
use rapier3d::parry::query::ShapeCastOptions;
use rapier3d::{
    control::{CharacterAutostep, CharacterLength, KinematicCharacterController},
    prelude::*,
};
use std::collections::HashMap;
pub const FIXED_DT: f32 = 1. / 60.;
fn v(v: Vec3) -> Vector<f32> {
    vector![v.x, v.y, v.z]
}
fn g(v: Vector<f32>) -> Vec3 {
    Vec3::new(v.x, v.y, v.z)
}
fn rotation(q: glam::Quat) -> Rotation<f32> {
    Rotation::from_quaternion(rapier3d::na::Quaternion::new(q.w, q.x, q.y, q.z))
}
fn quat(q: &Rotation<f32>) -> glam::Quat {
    glam::Quat::from_xyzw(q.i, q.j, q.k, q.w)
}
#[derive(Clone, Copy, Debug)]
pub struct QueryOptions {
    pub layers: u32,
    pub ignore: Option<EntityId>,
    pub sensors: bool,
}
impl Default for QueryOptions {
    fn default() -> Self {
        Self {
            layers: u32::MAX,
            ignore: None,
            sensors: false,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Hit {
    pub entity: EntityId,
    pub collider: (u32, u32),
    pub point: Vec3,
    pub normal: Vec3,
    pub distance: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub first: EntityId,
    pub second: EntityId,
    pub energy_j: f32,
    pub first_character: bool,
    pub second_character: bool,
}
pub struct Physics {
    pipeline: PhysicsPipeline,
    islands: IslandManager,
    broad: BroadPhaseBvh,
    query_bvh: rapier3d::parry::partitioning::Bvh,
    narrow: NarrowPhase,
    pub bodies: RigidBodySet,
    pub colliders: ColliderSet,
    joints: ImpulseJointSet,
    multibody: MultibodyJointSet,
    ccd: CCDSolver,
    handles: HashMap<EntityId, RigidBodyHandle>,
    vertical: HashMap<EntityId, f32>,
    controllers: HashMap<EntityId, CharacterController>,
    ragdolls: HashMap<(EntityId, usize), RigidBodyHandle>,
    ragdoll_scales: HashMap<EntityId, Vec3>,
    pub terrain: TerrainBake,
    terrain_handles: HashMap<TileId, ColliderHandle>,
    pub grounded: HashMap<EntityId, bool>,
    pub contacts: Vec<(EntityId, EntityId)>,
    pub impacts: Vec<Impact>,
}
impl Physics {
    pub fn new(scene: &Scene) -> Self {
        let mut p = Self {
            pipeline: PhysicsPipeline::new(),
            impacts: Vec::new(),
            islands: IslandManager::new(),
            broad: BroadPhaseBvh::new(),
            query_bvh: rapier3d::parry::partitioning::Bvh::new(),
            narrow: NarrowPhase::new(),
            bodies: RigidBodySet::new(),
            colliders: ColliderSet::new(),
            joints: ImpulseJointSet::new(),
            multibody: MultibodyJointSet::new(),
            ccd: CCDSolver::new(),
            handles: HashMap::new(),
            vertical: HashMap::new(),
            controllers: HashMap::new(),
            ragdolls: HashMap::new(),
            ragdoll_scales: HashMap::new(),
            terrain: TerrainBake::default(),
            terrain_handles: HashMap::new(),
            grounded: HashMap::new(),
            contacts: vec![],
        };
        p.update_terrain(&scene.terrain);
        for e in &scene.entities {
            p.insert_actor(scene, e);
            p.insert_ragdoll(scene, e);
        }
        for e in &scene.entities {
            p.insert_joint(e);
        }
        p.refresh_queries();
        p
    }
    fn insert_actor(&mut self, scene: &Scene, e: &SceneEntity) {
        let p = self;
        if scene.is_intact_fragment(e.id) {
            return;
        }
        if e.ragdoll.as_ref().is_some_and(|r| r.enabled) {
            return;
        }
        let Some(c) = &e.collider else {
            return;
        };
        let (world_scale, world_rotation, world_position) =
            scene.world_matrix(e.id).to_scale_rotation_translation();
        let d = (e.dimensions() / e.transform.scale * world_scale.abs()).max(Vec3::splat(0.02));
        let mut body = match e.body {
            BodyKind::Fixed => RigidBodyBuilder::fixed(),
            BodyKind::Dynamic => RigidBodyBuilder::dynamic().ccd_enabled(true),
            BodyKind::Character => RigidBodyBuilder::kinematic_position_based(),
        };
        if let Some(config) = &e.rigid_body {
            body = body
                .linear_damping(config.linear_damping)
                .angular_damping(config.angular_damping)
                .ccd_enabled(config.ccd);
        }
        if let Some(config) = &e.character_controller {
            p.controllers.insert(e.id, config.clone());
        }
        body = body
            .enabled(scene.enabled_in_hierarchy(e.id))
            .pose(Isometry::from_parts(
                Translation::from(v(world_position)),
                rotation(world_rotation),
            ))
            .linvel(v(e.velocity))
            .user_data(e.id as u128);
        let bh = p.bodies.insert(body);
        let shape = if let Some(mesh) = &e.surface_mesh {
            let vertices: Vec<_> = mesh
                .vertices
                .iter()
                .map(|point| {
                    let point = *point * world_scale;
                    point![point.x, point.y, point.z]
                })
                .collect();
            if mesh.convex_collision {
                let Some(shape) = ColliderBuilder::convex_hull(&vertices) else {
                    return;
                };
                shape
            } else {
                let Ok(shape) = ColliderBuilder::trimesh(vertices, mesh.triangles.clone()) else {
                    return;
                };
                shape
            }
        } else if e.body == BodyKind::Character {
            let radius = d.x.max(d.z) * 0.5;
            ColliderBuilder::capsule_y((d.y * 0.5 - radius).max(0.), radius)
        } else {
            match e
                .mesh
                .as_ref()
                .map(|m| m.primitive)
                .unwrap_or(Primitive::Cube)
            {
                Primitive::Sphere => ColliderBuilder::ball(d.max_element() / 2.),
                Primitive::Cylinder => ColliderBuilder::cylinder(d.y / 2., d.x.max(d.z) / 2.),
                Primitive::Capsule => ColliderBuilder::capsule_y(
                    (d.y / 2. - d.x.max(d.z) / 2.).max(0.),
                    d.x.max(d.z) / 2.,
                ),
                Primitive::Cone => ColliderBuilder::cone(d.y / 2., d.x.max(d.z) / 2.),
                _ => ColliderBuilder::cuboid(d.x / 2., d.y / 2., d.z / 2.),
            }
        };
        let shape = if let Some(config) = &e.rigid_body {
            shape.mass(config.mass_kg.max(0.001))
        } else {
            shape
        };
        p.colliders.insert_with_parent(
            shape
                .enabled(scene.enabled_in_hierarchy(e.id))
                .friction(c.friction)
                .restitution(c.restitution)
                .sensor(c.sensor)
                .collision_groups(InteractionGroups::new(
                    Group::from_bits_truncate(c.layer),
                    Group::ALL,
                ))
                .user_data(e.id as u128),
            bh,
            &mut p.bodies,
        );
        p.handles.insert(e.id, bh);
    }
    fn insert_ragdoll(&mut self, scene: &Scene, e: &SceneEntity) {
        let p = self;
        if let Some(ragdoll) = &e.ragdoll
            && ragdoll.enabled
        {
            let matrix = scene.world_matrix(e.id);
            let (scale, entity_rot, _) = matrix.to_scale_rotation_translation();
            p.ragdoll_scales.insert(e.id, scale);
            for (index, bone) in ragdoll.setup.iter().enumerate() {
                let center = matrix.transform_point3(bone.center);
                let q = entity_rot * bone.rotation;
                let handle = p.bodies.insert(
                    RigidBodyBuilder::dynamic()
                        .enabled(scene.enabled_in_hierarchy(e.id))
                        .pose(Isometry::from_parts(
                            Translation::from(v(center)),
                            rotation(q),
                        ))
                        .ccd_enabled(true)
                        .linear_damping(0.15)
                        .angular_damping(0.2)
                        .user_data(e.id as u128),
                );
                let radius = bone.radius * scale.x.max(scale.z);
                let half = bone.half_length * scale.y;
                p.colliders.insert_with_parent(
                    ColliderBuilder::capsule_y(half.max(0.), radius.max(0.01))
                        .enabled(scene.enabled_in_hierarchy(e.id))
                        .mass(bone.mass_kg.max(0.01))
                        .friction(0.7)
                        .user_data(e.id as u128),
                    handle,
                    &mut p.bodies,
                );
                p.ragdolls.insert((e.id, index), handle);
            }
            for (index, bone) in ragdoll.setup.iter().enumerate() {
                if let Some(parent) = bone.parent
                    && let (Some(&a), Some(&b)) = (
                        p.ragdolls.get(&(e.id, parent)),
                        p.ragdolls.get(&(e.id, index)),
                    )
                {
                    let world = matrix.transform_point3(bone.joint_origin);
                    let point = point![world.x, world.y, world.z];
                    let a_point = p.bodies[a].position().inverse_transform_point(&point);
                    let b_point = p.bodies[b].position().inverse_transform_point(&point);
                    p.joints.insert(
                        a,
                        b,
                        SphericalJointBuilder::new()
                            .local_anchor1(a_point)
                            .local_anchor2(b_point)
                            .contacts_enabled(false),
                        true,
                    );
                }
            }
        }
    }
    fn insert_joint(&mut self, e: &SceneEntity) {
        let p = self;
        if let Some(j) = &e.joint
            && let (Some(&a), Some(&b)) = (p.handles.get(&j.connected), p.handles.get(&e.id))
        {
            let joint = RevoluteJointBuilder::new(Vector::y_axis())
                .local_anchor1(point![j.other_anchor.x, j.other_anchor.y, j.other_anchor.z])
                .local_anchor2(point![j.local_anchor.x, j.local_anchor.y, j.local_anchor.z])
                .limits(j.limits)
                .contacts_enabled(false);
            p.joints.insert(a, b, joint, true);
        }
    }
    /// Replace only actors affected by physical edits, keeping every other Rapier handle/island.
    pub fn reconcile(&mut self, before: &Scene, after: &Scene) -> Vec<EntityId> {
        let mut changed = after
            .entities
            .iter()
            .filter(|e| actor_changed(before, after, e.id))
            .map(|e| e.id)
            .collect::<Vec<_>>();
        changed.extend(
            before
                .entities
                .iter()
                .filter(|e| after.entity(e.id).is_none())
                .map(|e| e.id),
        );
        changed.sort_unstable();
        changed.dedup();
        let mut angular = HashMap::new();
        for id in &changed {
            if let Some(handle) = self.handles.remove(id) {
                if let Some(body) = self.bodies.get(handle) {
                    angular.insert(*id, *body.angvel());
                }
                self.bodies.remove(
                    handle,
                    &mut self.islands,
                    &mut self.colliders,
                    &mut self.joints,
                    &mut self.multibody,
                    true,
                );
            }
            let bones = self
                .ragdolls
                .iter()
                .filter(|((entity, _), _)| entity == id)
                .map(|(key, handle)| (*key, *handle))
                .collect::<Vec<_>>();
            for (key, handle) in bones {
                self.ragdolls.remove(&key);
                self.bodies.remove(
                    handle,
                    &mut self.islands,
                    &mut self.colliders,
                    &mut self.joints,
                    &mut self.multibody,
                    true,
                );
            }
            self.vertical.remove(id);
            self.grounded.remove(id);
            self.controllers.remove(id);
            self.ragdoll_scales.remove(id);
        }
        for id in &changed {
            if let Some(e) = after.entity(*id) {
                self.insert_actor(after, e);
                self.insert_ragdoll(after, e);
                if let (Some(handle), Some(velocity)) = (self.handles.get(id), angular.get(id)) {
                    self.bodies[*handle].set_angvel(*velocity, true);
                }
            }
        }
        for e in &after.entities {
            if e.joint
                .as_ref()
                .is_some_and(|joint| changed.contains(&e.id) || changed.contains(&joint.connected))
            {
                self.insert_joint(e);
            }
        }
        self.update_terrain(&after.terrain);
        self.refresh_queries();
        changed
    }
    pub fn update_terrain(&mut self, terrain: &Terrain) -> BakeDelta {
        let delta = self.terrain.update(terrain);
        for id in delta.removed.iter().chain(&delta.rebuilt) {
            if let Some(handle) = self.terrain_handles.remove(id) {
                self.colliders
                    .remove(handle, &mut self.islands, &mut self.bodies, true);
            }
        }
        for id in &delta.rebuilt {
            let tile = &self.terrain.tiles[id];
            if tile.triangles.is_empty() {
                continue;
            }
            let vertices = tile
                .vertices
                .iter()
                .map(|p| point![p[0], p[1], p[2]])
                .collect();
            let collider = ColliderBuilder::trimesh(vertices, tile.triangles.clone())
                .expect("generated terrain tile")
                .friction(0.8)
                .user_data(0)
                .build();
            let handle = self.colliders.insert(collider);
            self.terrain_handles.insert(*id, handle);
        }
        if !delta.is_empty() {
            self.refresh_queries();
        }
        delta
    }
    fn refresh_queries(&mut self) {
        self.bodies
            .propagate_modified_body_positions_to_colliders(&mut self.colliders);
        self.query_bvh = rapier3d::parry::partitioning::Bvh::from_iter(
            rapier3d::parry::partitioning::BvhBuildStrategy::Binned,
            self.colliders
                .iter()
                .filter(|(_, c)| c.is_enabled())
                .map(|(h, c)| (h.into_raw_parts().0 as usize, c.compute_aabb())),
        );
    }
    fn queries<'a>(&'a self, filter: QueryFilter<'a>) -> QueryPipeline<'a> {
        QueryPipeline {
            dispatcher: self.narrow.query_dispatcher(),
            bvh: &self.query_bvh,
            bodies: &self.bodies,
            colliders: &self.colliders,
            filter,
        }
    }
    /// Apply game-driven activation without destroying or duplicating physics resources.
    /// A disabled ancestor also disables every attached actor in its subtree.
    pub fn sync_enabled(&mut self, scene: &Scene) {
        let mut changed = false;
        for (id, handle) in self
            .handles
            .iter()
            .map(|(id, handle)| (*id, *handle))
            .chain(self.ragdolls.iter().map(|((id, _), handle)| (*id, *handle)))
        {
            let enabled = scene.enabled_in_hierarchy(id);
            let Some(body) = self.bodies.get_mut(handle) else {
                continue;
            };
            if body.is_enabled() != enabled {
                body.set_enabled(enabled);
                changed = true;
            }
            for handle in body.colliders() {
                if let Some(collider) = self.colliders.get_mut(*handle)
                    && collider.is_enabled() != enabled
                {
                    collider.set_enabled(enabled);
                    changed = true;
                }
            }
        }
        if changed {
            self.refresh_queries();
        }
    }
    pub fn step(&mut self) {
        let previous = self
            .contacts
            .iter()
            .map(|&(a, b)| (a.min(b), a.max(b)))
            .collect::<std::collections::HashSet<_>>();
        let velocities = self
            .bodies
            .iter()
            .map(|(handle, body)| {
                (
                    handle,
                    if body.is_fixed() {
                        (Vector::zeros(), 0., false)
                    } else {
                        (*body.linvel(), body.mass(), body.is_kinematic())
                    },
                )
            })
            .collect::<HashMap<_, _>>();
        let params = IntegrationParameters {
            dt: FIXED_DT,
            ..Default::default()
        };
        self.pipeline.step(
            &vector![0., -9.81, 0.],
            &params,
            &mut self.islands,
            &mut self.broad,
            &mut self.narrow,
            &mut self.bodies,
            &mut self.colliders,
            &mut self.joints,
            &mut self.multibody,
            &mut self.ccd,
            &(),
            &(),
        );
        self.refresh_queries();
        self.impacts.clear();
        for pair in self
            .narrow
            .contact_pairs()
            .filter(|pair| pair.has_any_active_contact)
        {
            let (Some(a), Some(b)) = (
                self.colliders.get(pair.collider1),
                self.colliders.get(pair.collider2),
            ) else {
                continue;
            };
            let (first, second) = (a.user_data as u64, b.user_data as u64);
            if first == second {
                continue;
            }
            if previous.contains(&(first.min(second), first.max(second))) {
                continue;
            }
            let (va, ma, ca) = a
                .parent()
                .and_then(|handle| velocities.get(&handle))
                .copied()
                .unwrap_or((Vector::zeros(), 0., false));
            let (vb, mb, cb) = b
                .parent()
                .and_then(|handle| velocities.get(&handle))
                .copied()
                .unwrap_or((Vector::zeros(), 0., false));
            let speed = pair
                .manifolds
                .iter()
                .map(|manifold| (va - vb).dot(&manifold.data.normal).max(0.))
                .fold(0_f32, f32::max);
            let mass = if ma > 0. && mb > 0. {
                ma * mb / (ma + mb)
            } else {
                ma.max(mb)
            };
            let energy_j = 0.5 * mass * speed * speed;
            if energy_j > 0. {
                self.impacts.push(Impact {
                    first,
                    second,
                    energy_j,
                    first_character: ca,
                    second_character: cb,
                });
            }
        }
        self.contacts = self
            .narrow
            .contact_pairs()
            .filter(|c| c.has_any_active_contact)
            .filter_map(|c| {
                Some((
                    self.colliders.get(c.collider1)?.user_data as u64,
                    self.colliders.get(c.collider2)?.user_data as u64,
                ))
            })
            .collect();
    }
    /// Apply explicit game teleports and facing changes without recreating bodies.
    pub fn sync_character_poses(&mut self, scene: &Scene) {
        let mut changed = false;
        for entity in &scene.entities {
            if entity.body != BodyKind::Character {
                continue;
            }
            let Some(&handle) = self.handles.get(&entity.id) else {
                continue;
            };
            let (_, facing, position) = scene
                .world_matrix(entity.id)
                .to_scale_rotation_translation();
            let body = &mut self.bodies[handle];
            let moved = g(*body.translation()).distance_squared(position) > 0.000001;
            if moved || quat(body.rotation()).dot(facing).abs() < 0.999999 {
                let pose = Isometry::from_parts(Translation::from(v(position)), rotation(facing));
                body.set_position(pose, true);
                body.set_next_kinematic_position(pose);
                if moved {
                    body.set_linvel(Vector::zeros(), true);
                    self.vertical.insert(entity.id, 0.);
                    self.grounded.insert(entity.id, false);
                }
                changed = true;
            }
        }
        if changed {
            self.refresh_queries();
        }
    }
    pub fn move_character(&mut self, id: EntityId, direction: Vec3, speed: f32, jump: bool) {
        let Some(&handle) = self.handles.get(&id) else {
            return;
        };
        let body = &self.bodies[handle];
        let Some(&ch) = body.colliders().first() else {
            return;
        };
        let collider = &self.colliders[ch];
        let config = self.controllers.get(&id).cloned().unwrap_or_default();
        let grounded = *self.grounded.get(&id).unwrap_or(&false);
        let vy = self.vertical.entry(id).or_default();
        if grounded {
            *vy = if jump { config.jump_speed } else { -0.2 };
        } else {
            *vy -= 9.81 * FIXED_DT;
        }
        let desired = direction * speed * FIXED_DT + Vec3::Y * (*vy * FIXED_DT);
        let controller = KinematicCharacterController {
            autostep: Some(CharacterAutostep {
                max_height: CharacterLength::Absolute(config.step_height),
                min_width: CharacterLength::Absolute(0.2),
                include_dynamic_bodies: false,
            }),
            snap_to_ground: Some(CharacterLength::Absolute(config.snap_distance)),
            max_slope_climb_angle: config.slope_degrees.to_radians(),
            ..Default::default()
        };
        let queries = self.queries(
            QueryFilter::default()
                .exclude_rigid_body(handle)
                .exclude_sensors(),
        );
        let mut collisions = vec![];
        let movement = controller.move_shape(
            FIXED_DT,
            &queries,
            collider.shape(),
            body.position(),
            v(desired),
            |c| collisions.push(c),
        );
        let mut next = *body.position();
        next.translation.vector += movement.translation;
        self.bodies[handle].set_next_kinematic_position(next);
        self.grounded.insert(id, movement.grounded);
        for collision in collisions {
            if let Some(parent) = self.colliders[collision.handle].parent()
                && self.bodies[parent].is_dynamic()
            {
                self.bodies[parent].apply_impulse_at_point(
                    v(direction.normalize_or_zero()) * config.push_force_newtons * FIXED_DT,
                    collision.hit.witness1,
                    true,
                );
            }
        }
    }
    pub fn sync(&self, scene: &mut Scene) {
        let world = scene
            .entities
            .iter()
            .map(|e| {
                let matrix = if let Some(h) = self.handles.get(&e.id) {
                    let body = &self.bodies[*h];
                    let (scale, _, _) = scene.world_matrix(e.id).to_scale_rotation_translation();
                    glam::Mat4::from_scale_rotation_translation(
                        scale,
                        quat(body.rotation()),
                        g(*body.translation()),
                    )
                } else {
                    scene.world_matrix(e.id)
                };
                (e.id, matrix)
            })
            .collect::<HashMap<_, _>>();
        for e in &mut scene.entities {
            if let Some(ragdoll) = &mut e.ragdoll
                && ragdoll.enabled
            {
                ragdoll.poses = ragdoll
                    .setup
                    .iter()
                    .enumerate()
                    .map(|(i, bone)| {
                        if let Some(handle) = self.ragdolls.get(&(e.id, i)) {
                            let b = &self.bodies[*handle];
                            let q = quat(b.rotation());
                            let scale =
                                self.ragdoll_scales.get(&e.id).copied().unwrap_or(Vec3::ONE);
                            let origin = g(*b.translation())
                                + q * (bone.rotation.inverse()
                                    * (scale * (bone.joint_origin - bone.center)));
                            let node = q * bone.rotation.inverse() * bone.node_rotation;
                            let (y, x, z) = node.to_euler(glam::EulerRot::YXZ);
                            crate::scene::Transform {
                                position: origin,
                                rotation: Vec3::new(x, y, z) * (180. / std::f32::consts::PI),
                                scale,
                            }
                        } else {
                            Default::default()
                        }
                    })
                    .collect();
            }
            if e.body == BodyKind::Fixed && e.parent.is_none() {
                continue;
            }
            if let Some(h) = self.handles.get(&e.id) {
                let b = &self.bodies[*h];
                let parent = e
                    .parent
                    .and_then(|id| world.get(&id))
                    .copied()
                    .unwrap_or(glam::Mat4::IDENTITY);
                let (_, q, position) =
                    (parent.inverse() * world[&e.id]).to_scale_rotation_translation();
                e.transform.position = position;
                let (y, x, z) = q.to_euler(glam::EulerRot::YXZ);
                e.transform.rotation = Vec3::new(x, y, z) * (180. / std::f32::consts::PI);
                e.velocity = g(*b.linvel());
            }
        }
    }
    /// Mirror render poses into a query-only world without integrating gravity or recreating bodies.
    pub fn sync_query_poses(&mut self, scene: &Scene, world: impl Fn(EntityId) -> glam::Mat4) {
        self.update_terrain(&scene.terrain);
        for e in &scene.entities {
            if let Some(&handle) = self.handles.get(&e.id) {
                let (_, q, p) = world(e.id).to_scale_rotation_translation();
                self.bodies[handle].set_position(
                    Isometry::from_parts(Translation::from(v(p)), rotation(q)),
                    false,
                );
            }
        }
        self.refresh_queries();
    }
    pub fn impulse(&mut self, id: EntityId, impulse: Vec3) {
        if let Some(&h) = self.handles.get(&id) {
            self.bodies[h].apply_impulse(v(impulse), true);
        }
    }
    pub fn force(&mut self, id: EntityId, force: Vec3) {
        if let Some(&h) = self.handles.get(&id) {
            self.bodies[h].add_force(v(force), true);
        }
    }
    /// Intersect a sphere or capsule against collider shapes, respecting the same filters.
    pub fn overlap(
        &self,
        center: Vec3,
        radius: f32,
        half_height: f32,
        options: QueryOptions,
    ) -> Vec<EntityId> {
        let shape = SharedShape::capsule_y(half_height.max(0.), radius.max(0.001));
        let pos = Isometry::translation(center.x, center.y, center.z);
        self.colliders
            .iter()
            .filter(|(_, c)| self.matches(c, options))
            .filter_map(|(_, c)| {
                rapier3d::parry::query::intersection_test(
                    &pos,
                    shape.as_ref(),
                    c.position(),
                    c.shape(),
                )
                .ok()
                .filter(|hit| *hit)
                .map(|_| c.user_data as u64)
            })
            .collect()
    }
    fn matches(&self, c: &rapier3d::prelude::Collider, o: QueryOptions) -> bool {
        c.is_enabled()
            && (o.sensors || !c.is_sensor())
            && o.ignore != Some(c.user_data as u64)
            && c.collision_groups().memberships.bits() & o.layers != 0
    }
    pub fn raycast_all(
        &self,
        origin: Vec3,
        direction: Vec3,
        max: f32,
        options: QueryOptions,
    ) -> Vec<Hit> {
        let d = direction.normalize_or_zero();
        if d == Vec3::ZERO {
            return vec![];
        }
        let ray = Ray::new(point![origin.x, origin.y, origin.z], v(d));
        let predicate =
            |_: ColliderHandle, c: &rapier3d::prelude::Collider| self.matches(c, options);
        let q = self.queries(QueryFilter {
            predicate: Some(&predicate),
            ..Default::default()
        });
        let mut hits = q
            .intersect_ray(ray, max, true)
            .map(|(h, c, i)| Hit {
                entity: c.user_data as u64,
                collider: h.into_raw_parts(),
                point: origin + d * i.time_of_impact,
                normal: g(i.normal),
                distance: i.time_of_impact,
            })
            .collect::<Vec<_>>();
        hits.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        hits
    }
    pub fn raycast(
        &self,
        origin: Vec3,
        direction: Vec3,
        max: f32,
        options: QueryOptions,
    ) -> Option<Hit> {
        self.raycast_all(origin, direction, max, options)
            .into_iter()
            .next()
    }
    pub fn sweep(
        &self,
        origin: Vec3,
        direction: Vec3,
        distance: f32,
        radius: f32,
        half_height: f32,
        options: QueryOptions,
    ) -> Option<Hit> {
        let predicate =
            |_: ColliderHandle, c: &rapier3d::prelude::Collider| self.matches(c, options);
        let q = self.queries(QueryFilter {
            predicate: Some(&predicate),
            ..Default::default()
        });
        let shape = SharedShape::capsule_y(half_height.max(0.), radius.max(0.001));
        let dir = direction.normalize_or_zero();
        q.cast_shape(
            &Isometry::translation(origin.x, origin.y, origin.z),
            &v(dir),
            shape.as_ref(),
            ShapeCastOptions {
                max_time_of_impact: distance,
                ..Default::default()
            },
        )
        .map(|(h, i)| Hit {
            entity: self.colliders[h].user_data as u64,
            collider: h.into_raw_parts(),
            point: origin + dir * i.time_of_impact,
            normal: g(*i.normal1),
            distance: i.time_of_impact,
        })
    }
    pub fn project(&self, point: Vec3, options: QueryOptions) -> Option<Hit> {
        let predicate =
            |_: ColliderHandle, c: &rapier3d::prelude::Collider| self.matches(c, options);
        let q = self.queries(QueryFilter {
            predicate: Some(&predicate),
            ..Default::default()
        });
        q.project_point(&point![point.x, point.y, point.z], 10000., true)
            .map(|(h, p)| {
                let at = g(p.point.coords);
                Hit {
                    entity: self.colliders[h].user_data as u64,
                    collider: h.into_raw_parts(),
                    point: at,
                    normal: (point - at).normalize_or_zero(),
                    distance: point.distance(at),
                }
            })
    }
}

fn actor_changed(before: &Scene, after: &Scene, id: EntityId) -> bool {
    let Some(a) = before.entity(id) else {
        return after
            .entity(id)
            .is_some_and(|e| e.collider.is_some() || e.ragdoll.is_some());
    };
    let Some(b) = after.entity(id) else {
        return true;
    };
    if a.collider.is_none()
        && b.collider.is_none()
        && !a.ragdoll.as_ref().is_some_and(|r| r.enabled)
        && !b.ragdoll.as_ref().is_some_and(|r| r.enabled)
    {
        return false;
    }
    before.enabled_in_hierarchy(id) != after.enabled_in_hierarchy(id)
        || a.body != b.body
        || a.collider != b.collider
        || a.surface_mesh != b.surface_mesh
        || a.rigid_body != b.rigid_body
        || a.character_controller != b.character_controller
        || a.joint != b.joint
        || a.mesh.as_ref().map(|m| m.primitive) != b.mesh.as_ref().map(|m| m.primitive)
        || a.dimensions() != b.dimensions()
        || before.world_matrix(id) != after.world_matrix(id)
        || a.ragdoll.as_ref().map(|r| (&r.setup, r.enabled))
            != b.ragdoll.as_ref().map(|r| (&r.setup, r.enabled))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gravity_queries_character_and_sensor() {
        let mut s = Scene::new(&Default::default());
        let mut e = crate::scene::SceneEntity::primitive(Primitive::Cube, Vec3::new(3., 3., 0.));
        e.body = BodyKind::Dynamic;
        let id = e.id;
        s.entities.push(e);
        let mut p = Physics::new(&s);
        for _ in 0..180 {
            p.step();
        }
        p.sync(&mut s);
        assert!((s.entity(id).unwrap().transform.position.y - 0.5).abs() < 0.1);
        let h = p
            .raycast(Vec3::new(3., 10., 0.), -Vec3::Y, 20., Default::default())
            .unwrap();
        assert_eq!(h.entity, id);
        assert!(h.distance > 9.);
        assert!(
            p.sweep(
                Vec3::new(3., 10., 0.),
                -Vec3::Y,
                20.,
                0.3,
                0.,
                Default::default()
            )
            .is_some()
        );
        assert!(
            p.project(Vec3::new(3., 2., 0.), Default::default())
                .is_some()
        );
        let player = s.entities[1].id;
        for _ in 0..120 {
            p.move_character(player, Vec3::X, 4., false);
            p.step();
        }
        p.sync(&mut s);
        assert!(s.entity(player).unwrap().transform.position.x > 4.);
        assert!(s.entity(player).unwrap().transform.position.y > 0.5);
    }
    #[test]
    fn articulated_ragdoll_falls_and_keeps_joint_connected() {
        use crate::scene::{Ragdoll, RagdollBone, SceneEntity};
        let mut scene = Scene::new(&Default::default());
        let mut e = SceneEntity::living();
        e.transform.position = Vec3::new(5., 3., 0.);
        e.transform.scale = Vec3::ONE;
        let bone = |name: &str, parent, origin, center| RagdollBone {
            name: name.into(),
            parent,
            joint_origin: origin,
            center,
            rotation: glam::Quat::IDENTITY,
            node_rotation: glam::Quat::IDENTITY,
            radius: 0.12,
            half_length: 0.2,
            mass_kg: 1.,
        };
        e.ragdoll = Some(Ragdoll {
            bones: vec!["hip".into(), "chest".into()],
            enabled: true,
            setup: vec![
                bone("hip", None, Vec3::ZERO, Vec3::Y * 0.3),
                bone("chest", Some(0), Vec3::Y * 0.6, Vec3::Y * 0.9),
            ],
            poses: vec![],
        });
        let id = e.id;
        scene.entities.push(e);
        let mut p = Physics::new(&scene);
        for _ in 0..180 {
            p.step();
        }
        p.sync(&mut scene);
        let rag = scene.entity(id).unwrap().ragdoll.as_ref().unwrap();
        assert_eq!(rag.poses.len(), 2);
        assert!(rag.poses[0].position.y < 2.);
        assert!((rag.poses[0].position.distance(rag.poses[1].position) - 0.6).abs() < 0.05);
    }
}
