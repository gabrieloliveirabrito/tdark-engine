#![cfg(feature = "vulkan-raster")]
use tdark_core::{
    geometry::MeshData,
    math::{Mat4, Vec3, camera},
    scene::{Primitive, Scene},
};
use tdark_renderer::{
    PreparedScene,
    pbr::{Frame, Material, RasterRenderer},
    scene::{CpuDraw, RenderScene},
};
use tdark_rhi::Device;
#[test]
#[ignore = "requires Vulkan hardware and shaders compiled with DXC"]
fn native_pbr_depth_materials_and_light_are_executed_on_the_gpu() {
    let device = Device::vulkan().unwrap();
    println!("Adapter: {:?}", device.adapter());
    let pipeline = RasterRenderer::new(&device).unwrap();
    let target = device.create_target(128, 128).unwrap();
    let scene = RenderScene {
        draws: vec![
            CpuDraw {
                id: None,
                mesh: MeshData::primitive(Primitive::Sphere, 32),
                world: Mat4::IDENTITY,
                material: Material {
                    base_color: [0.8, 0.1, 0.05],
                    metallic: 0.2,
                    roughness: 0.4,
                },
            },
            CpuDraw {
                id: None,
                mesh: MeshData::primitive(Primitive::Cube, 8),
                world: Mat4::from_translation(Vec3::new(0., 0., -0.7)),
                material: Material {
                    base_color: [0.05, 0.8, 0.05],
                    metallic: 0.,
                    roughness: 0.7,
                },
            },
        ],
    };
    let mut prepared = PreparedScene::upload(&device, &scene).unwrap();
    let camera = Vec3::new(0., 0., 2.);
    let mut frame = Frame {
        view_projection: camera::rh::proj::directx::perspective(45_f32.to_radians(), 1., 0.1, 100.)
            * camera::rh::view::look_at_mat4(camera, Vec3::ZERO, Vec3::Y),
        camera,
        light_direction: Vec3::new(1., 1., 2.),
        light_intensity: 4.,
        ambient: 0.03,
        exposure: 1.,
    };
    let lit = pipeline
        .render(&device, &target, &prepared, &frame)
        .unwrap();
    assert_eq!(lit.len(), 128 * 128 * 4);
    let center = (64 * 128 + 64) * 4;
    assert!(
        lit[center] > lit[center + 1] + 30,
        "PBR output must reflect the red material"
    );
    prepared.draws[0].material.base_color = [0.05, 0.1, 0.8];
    let blue = pipeline
        .render(&device, &target, &prepared, &frame)
        .unwrap();
    assert!(blue[center + 2] > blue[center] + 30);
    frame.light_intensity = 0.;
    frame.ambient = 0.;
    let dark = pipeline
        .render(&device, &target, &prepared, &frame)
        .unwrap();
    assert_eq!(&dark[center..center + 3], &[0, 0, 0]);
    drop(prepared);
    drop(target);
    drop(pipeline);
    assert_eq!(device.memory_stats().allocated_bytes, 0);
}
#[test]
fn extraction_rejects_unsupported_content_and_respects_disabled_hierarchies() {
    let mut scene = Scene::new(&Default::default());
    scene.entities.clear();
    let mut entity = tdark_core::scene::SceneEntity::primitive(Primitive::Cube, Vec3::ZERO);
    entity.gltf_asset = Some("model.glb".into());
    scene.entities.push(entity);
    assert!(RenderScene::extract(&scene, None, 1.).is_err());
    scene.entities[0].enabled = false;
    assert_eq!(
        RenderScene::extract(&scene, None, 1.).unwrap().draws.len(),
        1
    );
}
