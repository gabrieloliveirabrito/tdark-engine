use super::Pathtracer;
use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::With,
    system::{Commands, Query, Res, ResMut},
};
use bevy_image::ToExtents;
use bevy_render::{
    camera::ExtractedCamera,
    render_resource::{TextureDescriptor, TextureDimension, TextureFormat, TextureUsages},
    renderer::RenderDevice,
    texture::{CachedTexture, TextureCache},
};

#[derive(Component)]
pub struct PathtracerAccumulationTexture(pub CachedTexture);
#[derive(Component)]
pub struct PathtracerFilterTextures {
    pub guide: CachedTexture,
    pub albedo: CachedTexture,
    pub ping: CachedTexture,
    pub pong: CachedTexture,
}

pub fn prepare_pathtracer_accumulation_texture(
    query: Query<(Entity, &ExtractedCamera), With<Pathtracer>>,
    mut texture_cache: ResMut<TextureCache>,
    render_device: Res<RenderDevice>,
    mut commands: Commands,
) {
    for (entity, camera) in &query {
        let Some(viewport) = camera.physical_viewport_size else {
            continue;
        };

        let descriptor = TextureDescriptor {
            label: Some("pathtracer_accumulation_texture"),
            size: viewport.to_extents(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba32Float,
            usage: TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        };

        let filtered = TextureDescriptor {
            label: Some("pathtracer_filter"),
            format: TextureFormat::Rgba16Float,
            ..descriptor.clone()
        };
        commands.entity(entity).insert(PathtracerFilterTextures {
            guide: texture_cache.get(&render_device, filtered.clone()),
            albedo: texture_cache.get(&render_device, filtered.clone()),
            ping: texture_cache.get(&render_device, filtered.clone()),
            pong: texture_cache.get(&render_device, filtered),
        });
        commands
            .entity(entity)
            .insert(PathtracerAccumulationTexture(
                texture_cache.get(&render_device, descriptor),
            ));
    }
}
