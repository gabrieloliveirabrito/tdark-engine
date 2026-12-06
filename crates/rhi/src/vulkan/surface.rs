//! One-window presentation with explicit synchronous ownership. No CPU pixel copy.
use super::raster::Target;
use super::{Device, error};
use crate::{Error, Result};
use ash::vk;
use std::sync::Arc;

pub(crate) struct Surface {
    device: Device,
    loader: ash::khr::swapchain::Device,
    surface: ash::khr::surface::Instance,
    chain: vk::SwapchainKHR,
    images: Vec<vk::Image>,
    size: [u32; 2],
    dirty: bool,
    pub presented: u64,
    pub recreations: u64,
}
impl Surface {
    pub fn new(device: Device) -> Result<Self> {
        let instance = &device.inner._instance;
        let loader = ash::khr::swapchain::Device::new(&instance.raw, &device.inner.raw);
        let surface = ash::khr::surface::Instance::new(&instance._entry, &instance.raw);
        Ok(Self {
            device,
            loader,
            surface,
            chain: vk::SwapchainKHR::null(),
            images: vec![],
            size: [0, 0],
            dirty: true,
            presented: 0,
            recreations: 0,
        })
    }
    fn recreate(&mut self, requested: [u32; 2]) -> Result<bool> {
        let inner = &self.device.inner;
        let handle = inner._instance.surface;
        let caps = unsafe {
            self.surface
                .get_physical_device_surface_capabilities(inner.physical, handle)
        }
        .map_err(error)?;
        if !caps
            .supported_usage_flags
            .contains(vk::ImageUsageFlags::TRANSFER_DST)
        {
            return Err(Error::Unavailable(
                "swapchain sem destino de transferência".into(),
            ));
        }
        let formats = unsafe {
            self.surface
                .get_physical_device_surface_formats(inner.physical, handle)
        }
        .map_err(error)?;
        let format = formats
            .into_iter()
            .find(|f| {
                matches!(
                    f.format,
                    vk::Format::B8G8R8A8_UNORM | vk::Format::R8G8B8A8_UNORM
                ) && f.color_space == vk::ColorSpaceKHR::SRGB_NONLINEAR
            })
            .ok_or_else(|| {
                Error::Unavailable("swapchain UNORM com espaço sRGB indisponível".into())
            })?;
        for (format, feature) in [
            (vk::Format::R8G8B8A8_UNORM, vk::FormatFeatureFlags::BLIT_SRC),
            (format.format, vk::FormatFeatureFlags::BLIT_DST),
        ] {
            let properties = unsafe {
                inner
                    ._instance
                    .raw
                    .get_physical_device_format_properties(inner.physical, format)
            };
            if !properties.optimal_tiling_features.contains(feature) {
                return Err(Error::Unavailable(
                    "formato sem suporte a blit na GPU".into(),
                ));
            }
        }
        let extent = if caps.current_extent.width != u32::MAX {
            caps.current_extent
        } else {
            vk::Extent2D {
                width: requested[0].clamp(caps.min_image_extent.width, caps.max_image_extent.width),
                height: requested[1]
                    .clamp(caps.min_image_extent.height, caps.max_image_extent.height),
            }
        };
        if extent.width == 0 || extent.height == 0 {
            return Ok(false);
        }
        let count = (caps.min_image_count + 1).min(if caps.max_image_count == 0 {
            u32::MAX
        } else {
            caps.max_image_count
        });
        let alpha = [
            vk::CompositeAlphaFlagsKHR::OPAQUE,
            vk::CompositeAlphaFlagsKHR::INHERIT,
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::POST_MULTIPLIED,
        ]
        .into_iter()
        .find(|flag| caps.supported_composite_alpha.contains(*flag))
        .ok_or(Error::Invalid("composição da superfície"))?;
        let chain = unsafe {
            self.loader.create_swapchain(
                &vk::SwapchainCreateInfoKHR::default()
                    .surface(handle)
                    .min_image_count(count)
                    .image_format(format.format)
                    .image_color_space(format.color_space)
                    .image_extent(extent)
                    .image_array_layers(1)
                    .image_usage(vk::ImageUsageFlags::TRANSFER_DST)
                    .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
                    .pre_transform(caps.current_transform)
                    .composite_alpha(alpha)
                    .present_mode(vk::PresentModeKHR::FIFO)
                    .clipped(true)
                    .old_swapchain(self.chain),
                None,
            )
        }
        .map_err(error)?;
        let images = match unsafe { self.loader.get_swapchain_images(chain) } {
            Ok(images) => images,
            Err(e) => {
                unsafe {
                    self.loader.destroy_swapchain(chain, None);
                }
                return Err(error(e));
            }
        };
        if self.chain != vk::SwapchainKHR::null() {
            unsafe {
                self.loader.destroy_swapchain(self.chain, None);
            }
        }
        self.chain = chain;
        self.images = images;
        self.size = [extent.width, extent.height];
        self.dirty = false;
        self.recreations += 1;
        Ok(true)
    }
    pub fn present(&mut self, target: &Target, size: [u32; 2]) -> Result<bool> {
        if size.contains(&0) {
            return Ok(false);
        }
        if !Arc::ptr_eq(&self.device.inner, &target.color.owner) {
            return Err(Error::Invalid("framebuffer de outro dispositivo"));
        }
        if self.dirty || size != self.size {
            self.device.wait_idle()?;
            if !self.recreate(size)? {
                return Ok(false);
            }
        }
        let device = self.device.clone();
        let _submit = device
            .inner
            .submit
            .lock()
            .map_err(|_| Error::Invalid("fila indisponível"))?;
        let raw = &device.inner.raw;
        let fence =
            unsafe { raw.create_fence(&vk::FenceCreateInfo::default(), None) }.map_err(error)?;
        let acquired = unsafe {
            self.loader
                .acquire_next_image(self.chain, u64::MAX, vk::Semaphore::null(), fence)
        };
        let (index, suboptimal) = match acquired {
            Ok(value) => value,
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                unsafe {
                    raw.destroy_fence(fence, None);
                }
                self.dirty = true;
                return Ok(false);
            }
            Err(e) => {
                unsafe {
                    raw.destroy_fence(fence, None);
                }
                return Err(error(e));
            }
        };
        let waited = unsafe { raw.wait_for_fences(&[fence], true, u64::MAX) };
        unsafe {
            raw.destroy_fence(fence, None);
        }
        waited.map_err(error)?;
        device.execute_locked(|command| {
            let range = vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1);
            let image = self.images[index as usize];
            unsafe {
                raw.cmd_pipeline_barrier(
                    command,
                    vk::PipelineStageFlags::TOP_OF_PIPE,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[],
                    &[vk::ImageMemoryBarrier::default()
                        .old_layout(vk::ImageLayout::UNDEFINED)
                        .new_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                        .dst_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .image(image)
                        .subresource_range(range)],
                );
                let layers = vk::ImageSubresourceLayers::default()
                    .aspect_mask(vk::ImageAspectFlags::COLOR)
                    .layer_count(1);
                raw.cmd_blit_image(
                    command,
                    target.color.handle,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    image,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &[vk::ImageBlit::default()
                        .src_subresource(layers)
                        .src_offsets([
                            vk::Offset3D::default(),
                            vk::Offset3D {
                                x: target.width as i32,
                                y: target.height as i32,
                                z: 1,
                            },
                        ])
                        .dst_subresource(layers)
                        .dst_offsets([
                            vk::Offset3D::default(),
                            vk::Offset3D {
                                x: self.size[0] as i32,
                                y: self.size[1] as i32,
                                z: 1,
                            },
                        ])],
                    vk::Filter::NEAREST,
                );
                raw.cmd_pipeline_barrier(
                    command,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[],
                    &[vk::ImageMemoryBarrier::default()
                        .old_layout(vk::ImageLayout::TRANSFER_DST_OPTIMAL)
                        .new_layout(vk::ImageLayout::PRESENT_SRC_KHR)
                        .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .image(image)
                        .subresource_range(range)],
                );
            }
            Ok(())
        })?;
        let indices = [index];
        let chains = [self.chain];
        let result = unsafe {
            self.loader.queue_present(
                device.inner.queue,
                &vk::PresentInfoKHR::default()
                    .swapchains(&chains)
                    .image_indices(&indices),
            )
        };
        unsafe { raw.queue_wait_idle(device.inner.queue) }.map_err(error)?;
        match result {
            Ok(changed) => {
                self.dirty = suboptimal || changed;
                self.presented += 1;
                Ok(true)
            }
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => {
                self.dirty = true;
                Ok(false)
            }
            Err(e) => Err(error(e)),
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        let _ = self.device.wait_idle();
        if self.chain != vk::SwapchainKHR::null() {
            unsafe {
                self.loader.destroy_swapchain(self.chain, None);
            }
        }
    }
}
