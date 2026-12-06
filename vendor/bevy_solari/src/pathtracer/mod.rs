mod extract;
mod node;
mod prepare;

use crate::{SolariPlugins, scene::RaytracingSceneBindings};
use bevy_app::{App, Plugin};
use bevy_asset::embedded_asset;
use bevy_camera::Hdr;
use bevy_core_pipeline::{
    schedule::{Core3d, Core3dSystems},
    tonemapping::tonemapping,
};
use bevy_ecs::{component::Component, reflect::ReflectComponent, schedule::IntoScheduleConfigs};
use bevy_reflect::{Reflect, std_traits::ReflectDefault};
use bevy_render::{
    ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems, init_gpu_resource,
    renderer::RenderDevice,
};
use extract::extract_pathtracer;
use node::{init_pathtracer_pipelines, pathtracer};
use prepare::prepare_pathtracer_accumulation_texture;
use tracing::warn;

/// Non-realtime pathtracing.
///
/// This plugin is meant to generate reference screenshots to compare against,
/// and is not intended to be used by games.
pub struct PathtracingPlugin;

impl Plugin for PathtracingPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "pathtracer.wesl");
        embedded_asset!(app, "denoise.wesl");
    }

    fn finish(&self, app: &mut App) {
        let render_app = app.sub_app_mut(RenderApp);

        let render_device = render_app.world().resource::<RenderDevice>();
        let features = render_device.features();
        let required = SolariPlugins::required_wgpu_features_for(features);
        if !features.contains(required) {
            warn!(
                "PathtracingPlugin not loaded. GPU lacks support for required features: {:?}.",
                required.difference(features)
            );
            return;
        }

        render_app
            .add_systems(
                RenderStartup,
                init_pathtracer_pipelines.after(init_gpu_resource::<RaytracingSceneBindings>),
            )
            .add_systems(ExtractSchedule, extract_pathtracer)
            .add_systems(
                Render,
                prepare_pathtracer_accumulation_texture.in_set(RenderSystems::PrepareResources),
            )
            .add_systems(
                Core3d,
                pathtracer
                    .after(Core3dSystems::MainPass)
                    .before(tonemapping),
            );
    }
}

#[derive(Component, Reflect, Clone)]
#[reflect(Component, Default, Clone)]
#[require(Hdr)]
pub struct Pathtracer {
    pub reset: bool,
    /// Filter the displayed image; the accumulated radiance remains unfiltered.
    pub denoise: bool,
}
impl Default for Pathtracer {
    fn default() -> Self {
        Self {
            reset: false,
            denoise: true,
        }
    }
}
