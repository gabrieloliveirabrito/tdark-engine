//! Editor-only overlay, composited after lighting/path tracing.
use crate::{
    state::EditorState,
    view::{RenderCache, SceneCamera},
};
use bevy::{
    camera::{
        RenderTarget,
        visibility::{RenderLayers, VisibilitySystems},
    },
    gizmos::config::{DefaultGizmoConfigGroup, GizmoConfigStore},
    mesh::{morph::MeshMorphWeights, skinning::SkinnedMesh},
    pbr::wireframe::{Wireframe, WireframeColor, WireframePlugin, WireframeXray},
    prelude::*,
    transform::TransformSystems,
};
use std::collections::{HashMap, HashSet};

pub const LAYER: usize = 31;
#[derive(Component)]
pub struct SelectionCamera;
#[derive(Component)]
pub struct SelectionMesh;

pub fn install(app: &mut App) {
    app.add_plugins(WireframePlugin::default())
        .add_systems(Startup, configure)
        .add_systems(
            PostUpdate,
            update
                .after(TransformSystems::Propagate)
                .before(VisibilitySystems::CheckVisibility),
        );
}
fn configure(mut gizmos: ResMut<GizmoConfigStore>) {
    gizmos
        .config_mut::<DefaultGizmoConfigGroup>()
        .0
        .render_layers = RenderLayers::layer(LAYER);
}
fn update(
    mut commands: Commands,
    state: Res<EditorState>,
    cache: Res<RenderCache>,
    camera: Query<
        (
            &Camera,
            &Projection,
            &GlobalTransform,
            Option<&RenderTarget>,
        ),
        With<SceneCamera>,
    >,
    mut overlay: Query<
        (
            &mut Camera,
            &mut Projection,
            &mut Transform,
            &mut GlobalTransform,
        ),
        (With<SelectionCamera>, Without<SceneCamera>),
    >,
    children: Query<&Children>,
    meshes: Query<
        (
            &Mesh3d,
            &GlobalTransform,
            Option<&SkinnedMesh>,
            Option<&MeshMorphWeights>,
        ),
        (Without<SelectionMesh>, Without<SelectionCamera>),
    >,
    mut copies: Local<HashMap<Entity, (Entity, AssetId<Mesh>, GlobalTransform)>>,
) {
    let enabled = !state.standalone && !state.launcher && !state.game_view;
    if let (
        Ok((camera, projection, transform, _)),
        Ok((mut target, mut lens, mut pose, mut global)),
    ) = (camera.single(), overlay.single_mut())
    {
        target.is_active = enabled && camera.is_active;
        *lens = projection.clone();
        pose.set_if_neq(transform.compute_transform());
        global.set_if_neq(*transform);
    }
    let scene = state.active_scene();
    let mut selected = HashSet::new();
    if enabled && let Some(id) = state.selected {
        let mut ids = HashSet::from([id]);
        loop {
            let before = ids.len();
            for object in &scene.entities {
                if object.parent.is_some_and(|parent| ids.contains(&parent)) {
                    ids.insert(object.id);
                }
            }
            if ids.len() == before {
                break;
            }
        }
        for id in ids {
            if !scene.enabled_in_hierarchy(id) {
                continue;
            }
            if let Some((root, _)) = cache.objects.get(&id) {
                selected.insert(*root);
                selected.extend(children.iter_descendants(*root));
            }
        }
    }
    copies.retain(|source, (copy, _, _)| {
        if selected.contains(source) && meshes.contains(*source) {
            true
        } else {
            commands.entity(*copy).despawn();
            false
        }
    });
    for source in selected {
        let Ok((mesh, global, skin, morph)) = meshes.get(source) else {
            continue;
        };
        let record = copies.entry(source).or_insert_with(|| {
            let copy = commands
                .spawn((
                    SelectionMesh,
                    Mesh3d(mesh.0.clone()),
                    Wireframe,
                    WireframeColor {
                        color: Color::srgb(0.35, 0.95, 0.65),
                    },
                    WireframeXray(true),
                    Visibility::Visible,
                    RenderLayers::layer(LAYER),
                    global.compute_transform(),
                    *global,
                ))
                .id();
            if let Some(skin) = skin {
                commands.entity(copy).insert(skin.clone());
            }
            (copy, mesh.0.id(), *global)
        });
        let mut entity = commands.entity(record.0);
        if record.1 != mesh.0.id() {
            entity.insert(mesh.clone());
            record.1 = mesh.0.id();
        }
        if record.2 != *global {
            entity.insert((global.compute_transform(), *global));
            record.2 = *global;
        }
        if let Some(morph) = morph {
            entity.insert(morph.clone());
        }
    }
}
