use tdark_core::{
    destruction::{DamageSource, Destructible},
    fracture::{FractureMesh, Triangle, Vertex},
    geometry::MeshData,
    math::{Vec2, Vec3, Vec4},
    prefab::Prefab,
    scene::{BodyKind, Primitive, Scene, SceneEntity},
    simulation::{InputFrame, Simulation},
};

fn cube() -> FractureMesh {
    let mesh = MeshData::primitive(Primitive::Cube, 8);
    FractureMesh {
        triangles: mesh
            .indices
            .chunks_exact(3)
            .map(|ids| Triangle {
                vertices: [ids[0], ids[1], ids[2]].map(|index| {
                    let i = index as usize;
                    Vertex {
                        position: Vec3::from_array(mesh.positions[i]),
                        normal: Vec3::from_array(mesh.normals[i]),
                        uv: Vec2::from_array(mesh.uvs[i]),
                        uv1: Vec2::ZERO,
                        tangent: Vec4::from_array(mesh.tangents[i]),
                        color: Vec4::ONE,
                    }
                }),
                material: 0,
            })
            .collect(),
    }
}
#[test]
fn cuts_preserve_volume_and_repeat_for_the_same_seed() {
    let source = cube();
    let original = source.triangles[0].vertices[0].position;
    let parts = tdark_core::fracture::prepare(&source, 16, 42, 1).unwrap();
    assert_eq!(parts.len(), 16);
    assert!((parts.iter().map(|part| part.volume()).sum::<f32>() - 1.).abs() < 1e-4);
    assert!(
        parts.iter().all(|part| part.volume() > 0.
            && part.triangles.iter().any(|triangle| triangle.material == 1))
    );
    let repeat = tdark_core::fracture::prepare(&source, 16, 42, 1).unwrap();
    for (a, b) in parts.iter().zip(repeat) {
        assert_eq!(a.volume(), b.volume());
    }
    assert_eq!(source.triangles[0].vertices[0].position, original);
    let mut open = source.clone();
    open.triangles.pop();
    assert!(tdark_core::fracture::prepare(&open, 4, 42, 1).is_err());
}

#[test]
fn contact_does_not_damage_a_pillar_and_only_runtime_activates_its_parts() {
    let mut scene = Scene::new(&Default::default());
    scene.entities.clear();
    let mut root = SceneEntity::primitive(Primitive::Cube, Vec3::new(0., 4., 0.));
    let id = root.id;
    let mut part = SceneEntity::primitive(Primitive::Cube, Vec3::ZERO);
    part.parent = Some(id);
    let fragment = part.id;
    root.destructible = Some(Destructible {
        fragments: vec![fragment],
        ..Default::default()
    });
    scene.entities.extend([root, part]);
    assert!(scene.render_visible(id));
    assert!(!scene.render_visible(fragment));
    assert!(!scene.damage(
        id,
        DamageSource::Impact {
            energy_j: 10000.,
            character: true
        }
    ));
    assert_eq!(
        scene
            .entity(id)
            .unwrap()
            .destructible
            .as_ref()
            .unwrap()
            .health,
        100.
    );
    assert!(scene.damage(id, DamageSource::Bullet(40.)));
    assert!(scene.damage(id, DamageSource::Bullet(60.)));
    let prefab = Prefab::capture(&scene, id).unwrap();
    let bytes = serde_json::to_vec(&prefab).unwrap();
    assert!(
        !scene
            .entity(id)
            .unwrap()
            .destructible
            .as_ref()
            .unwrap()
            .broken
    );
    assert_eq!(scene.entity(fragment).unwrap().body, BodyKind::Fixed);
    assert!(
        scene.render_visible(id),
        "zero authored health must not break an editor prefab"
    );
    let mut sim = Simulation::new(scene);
    assert!(
        !sim.physics
            .bodies
            .iter()
            .any(|(_, body)| body.user_data == u128::from(fragment))
    );
    sim.tick(&InputFrame::default());
    assert!(
        sim.scene
            .entity(id)
            .unwrap()
            .destructible
            .as_ref()
            .unwrap()
            .broken
    );
    assert_eq!(sim.scene.entity(fragment).unwrap().body, BodyKind::Dynamic);
    assert!(!sim.scene.render_visible(id));
    assert!(sim.scene.render_visible(fragment));
    let count = sim.physics.bodies.len();
    sim.tick(&InputFrame::default());
    assert_eq!(sim.physics.bodies.len(), count);
    assert_eq!(serde_json::to_vec(&prefab).unwrap(), bytes);
    let mut inserted = Scene::new(&Default::default());
    let new_root = prefab
        .instantiate(&mut inserted, Vec3::ZERO, "pillar.prefab.json")
        .unwrap();
    let config = inserted
        .entity(new_root)
        .unwrap()
        .destructible
        .as_ref()
        .unwrap();
    assert_ne!(config.fragments[0], fragment);
    assert_eq!(
        inserted.entity(config.fragments[0]).unwrap().parent,
        Some(new_root)
    );
}

#[test]
fn moving_a_piece_requires_an_explicit_edit_event_to_break_the_authoring_instance() {
    let mut scene = Scene::new(&Default::default());
    scene.entities.clear();
    let mut root = SceneEntity::primitive(Primitive::Cube, Vec3::ZERO);
    let id = root.id;
    let mut piece = SceneEntity::primitive(Primitive::Cube, Vec3::ZERO);
    piece.parent = Some(id);
    let part = piece.id;
    root.rigid_body.as_mut().unwrap().mass_kg = 10.;
    root.destructible = Some(Destructible {
        fragments: vec![part],
        rest_transforms: vec![piece.transform.clone()],
        ..Default::default()
    });
    scene.entities.extend([root, piece]);
    scene.break_edited_prefabs();
    assert!(
        !scene
            .entity(id)
            .unwrap()
            .destructible
            .as_ref()
            .unwrap()
            .broken
    );
    scene
        .entities
        .iter_mut()
        .find(|entity| entity.id == part)
        .unwrap()
        .transform
        .position
        .x = 2.;
    scene.validate().unwrap(); // Reading/validation must never mutate authoring state.
    assert!(scene.render_visible(id));
    scene.break_edited_prefabs();
    assert!(
        scene
            .entity(id)
            .unwrap()
            .destructible
            .as_ref()
            .unwrap()
            .broken
    );
    assert!(scene.render_visible(part));
    assert!(!scene.render_visible(id));
    assert_eq!(
        scene
            .entity(part)
            .unwrap()
            .rigid_body
            .as_ref()
            .unwrap()
            .mass_kg,
        10.
    );
}

#[test]
fn the_same_impulse_moves_light_objects_more_and_cannot_move_a_fixed_pillar() {
    let mut scene = Scene::new(&Default::default());
    scene.entities.clear();
    let mut light = SceneEntity::primitive(Primitive::Cube, Vec3::new(-3., 4., 0.));
    light.body = BodyKind::Dynamic;
    light.rigid_body.as_mut().unwrap().mass_kg = 1.;
    let light_id = light.id;
    let mut heavy = SceneEntity::primitive(Primitive::Cube, Vec3::new(3., 4., 0.));
    heavy.body = BodyKind::Dynamic;
    heavy.rigid_body.as_mut().unwrap().mass_kg = 100.;
    let heavy_id = heavy.id;
    let fixed = SceneEntity::primitive(Primitive::Cube, Vec3::new(8., 4., 0.));
    let fixed_id = fixed.id;
    scene.entities.extend([light, heavy, fixed]);
    let mut physics = tdark_core::physics::Physics::new(&scene);
    for id in [light_id, heavy_id, fixed_id] {
        physics.impulse(id, Vec3::X * 10.);
    }
    physics.sync(&mut scene);
    assert!((scene.entity(light_id).unwrap().velocity.x - 10.).abs() < 1e-4);
    assert!((scene.entity(heavy_id).unwrap().velocity.x - 0.1).abs() < 1e-4);
    assert_eq!(scene.entity(fixed_id).unwrap().velocity, Vec3::ZERO);
}

#[test]
fn a_fixed_pillar_does_not_reduce_the_energy_of_a_heavy_moving_object() {
    let mut scene = Scene::new(&Default::default());
    scene.entities.clear();
    let mut object = SceneEntity::primitive(Primitive::Cube, Vec3::new(0., 4., 0.));
    object.body = BodyKind::Dynamic;
    object.velocity = Vec3::X * 10.;
    object.rigid_body.as_mut().unwrap().mass_kg = 50.;
    let pillar = SceneEntity::primitive(Primitive::Cube, Vec3::new(1., 4., 0.));
    scene.entities.extend([object, pillar]);
    let mut physics = tdark_core::physics::Physics::new(&scene);
    physics.step();
    assert!(
        physics
            .impacts
            .iter()
            .any(|impact| (impact.energy_j - 2500.).abs() < 1.)
    );
}

#[test]
fn cuts_preserve_the_volume_of_a_solid_with_a_through_hole() {
    let rings = [
        vec![[-2., -2.], [2., -2.], [2., 2.], [-2., 2.]],
        vec![[-1., -1.], [-1., 1.], [1., 1.], [1., -1.]],
    ];
    let coords = rings
        .iter()
        .flatten()
        .flatten()
        .map(|&v| v as f64)
        .collect::<Vec<_>>();
    let indices = earcutr::earcut(&coords, &[4], 2).unwrap();
    let points = rings.iter().flatten().copied().collect::<Vec<_>>();
    let mut mesh = FractureMesh::default();
    let mut triangle = |mut positions: [Vec3; 3], normal: Vec3| {
        if (positions[1] - positions[0])
            .cross(positions[2] - positions[0])
            .dot(normal)
            < 0.
        {
            positions.swap(1, 2);
        }
        mesh.triangles.push(Triangle {
            vertices: positions.map(|position| Vertex {
                position,
                normal,
                uv: Vec2::ZERO,
                uv1: Vec2::ZERO,
                tangent: Vec4::X,
                color: Vec4::ONE,
            }),
            material: 0,
        });
    };
    for (y, normal) in [(-4., -Vec3::Y), (4., Vec3::Y)] {
        for ids in indices.chunks_exact(3) {
            triangle(
                [ids[0], ids[1], ids[2]].map(|i| Vec3::new(points[i][0], y, points[i][1])),
                normal,
            );
        }
    }
    for ring in &rings {
        for i in 0..ring.len() {
            let a = ring[i];
            let b = ring[(i + 1) % ring.len()];
            let p = Vec3::new(a[0], -4., a[1]);
            let q = Vec3::new(b[0], -4., b[1]);
            let normal = Vec3::new(b[1] - a[1], 0., a[0] - b[0]).normalize();
            triangle([p, q, q + Vec3::Y * 8.], normal);
            triangle([p, q + Vec3::Y * 8., p + Vec3::Y * 8.], normal);
        }
    }
    mesh.validate_closed().unwrap();
    let parts = tdark_core::fracture::prepare(&mesh, 8, 51, 1).unwrap();
    assert!((parts.iter().map(|part| part.volume()).sum::<f32>() - 96.).abs() < 0.001);
    for triangle in parts
        .iter()
        .flat_map(|part| &part.triangles)
        .filter(|triangle| triangle.material == 1)
    {
        for a in 0..=4 {
            for b in 0..=4 - a {
                let p = triangle.vertices[0].position * (a as f32 / 4.)
                    + triangle.vertices[1].position * (b as f32 / 4.)
                    + triangle.vertices[2].position * ((4 - a - b) as f32 / 4.);
                assert!(
                    p.x.abs() >= 1. - 0.0001 || p.z.abs() >= 1. - 0.0001,
                    "cut sealed the through hole at {p}"
                );
            }
        }
    }
}
