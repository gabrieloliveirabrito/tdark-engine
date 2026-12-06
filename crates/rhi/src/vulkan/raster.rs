use super::{Device, Inner, error};
use crate::{
    Error, Memory, Result,
    resources::{BufferUsage, Draw, PipelineDesc, VertexFormat},
};
use ash::vk;
use std::{
    collections::BTreeMap,
    ffi::CString,
    sync::{Arc, Mutex},
};

pub(super) struct Image {
    pub(super) owner: Arc<Inner>,
    pub(super) handle: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
    allocated: u64,
}
impl Drop for Image {
    fn drop(&mut self) {
        unsafe {
            if self.view != vk::ImageView::null() {
                self.owner.raw.destroy_image_view(self.view, None);
            }
            self.owner.raw.destroy_image(self.handle, None);
            if self.memory != vk::DeviceMemory::null() {
                self.owner.raw.free_memory(self.memory, None);
            }
            self.owner
                .bytes
                .fetch_sub(self.allocated, std::sync::atomic::Ordering::Relaxed);
        }
    }
}
pub(crate) struct Target {
    pub(super) color: Image,
    _depth: Image,
    pub(super) width: u32,
    pub(super) height: u32,
    framebuffer: Mutex<Option<vk::Framebuffer>>,
}
impl Drop for Target {
    fn drop(&mut self) {
        if let Ok(framebuffer) = self.framebuffer.get_mut()
            && let Some(handle) = framebuffer.take()
        {
            unsafe {
                self.color.owner.raw.destroy_framebuffer(handle, None);
            }
        }
    }
}
pub(crate) struct Pipeline {
    owner: Arc<Inner>,
    handle: vk::Pipeline,
    layout: vk::PipelineLayout,
    pass: vk::RenderPass,
    constant_bytes: u32,
}
impl Drop for Pipeline {
    fn drop(&mut self) {
        unsafe {
            if self.handle != vk::Pipeline::null() {
                self.owner.raw.destroy_pipeline(self.handle, None);
            }
            if self.layout != vk::PipelineLayout::null() {
                self.owner.raw.destroy_pipeline_layout(self.layout, None);
            }
            self.owner.raw.destroy_render_pass(self.pass, None);
        }
    }
}
impl Device {
    fn image(&self, width: u32, height: u32, format: vk::Format, depth: bool) -> Result<Image> {
        let usage = if depth {
            vk::ImageUsageFlags::DEPTH_STENCIL_ATTACHMENT
        } else {
            vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_SRC
        };
        let handle = unsafe {
            self.inner.raw.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(format)
                    .extent(vk::Extent3D {
                        width,
                        height,
                        depth: 1,
                    })
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(usage)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )
        }
        .map_err(error)?;
        let mut image = Image {
            owner: self.inner.clone(),
            handle,
            memory: vk::DeviceMemory::null(),
            view: vk::ImageView::null(),
            allocated: 0,
        };
        let requirements = unsafe { self.inner.raw.get_image_memory_requirements(handle) };
        let memory_type = (0..self.inner.memory.memory_type_count)
            .find(|&i| {
                requirements.memory_type_bits & (1 << i) != 0
                    && self.inner.memory.memory_types[i as usize]
                        .property_flags
                        .contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
            })
            .ok_or_else(|| {
                Error::Unavailable("Memória local para framebuffer indisponível".into())
            })?;
        image.memory = unsafe {
            self.inner.raw.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(memory_type),
                None,
            )
        }
        .map_err(error)?;
        image.allocated = requirements.size;
        self.inner
            .bytes
            .fetch_add(requirements.size, std::sync::atomic::Ordering::Relaxed);
        unsafe { self.inner.raw.bind_image_memory(handle, image.memory, 0) }.map_err(error)?;
        let aspect = if depth {
            vk::ImageAspectFlags::DEPTH
        } else {
            vk::ImageAspectFlags::COLOR
        };
        image.view = unsafe {
            self.inner.raw.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(handle)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(
                        vk::ImageSubresourceRange::default()
                            .aspect_mask(aspect)
                            .level_count(1)
                            .layer_count(1),
                    ),
                None,
            )
        }
        .map_err(error)?;
        Ok(image)
    }
    pub fn create_target(&self, width: u32, height: u32) -> Result<Target> {
        if width == 0 || height == 0 || width > 4096 || height > 4096 {
            return Err(Error::Invalid(
                "framebuffer deve ter entre 1 e 4096 pixels por eixo",
            ));
        }
        let color = self.image(width, height, vk::Format::R8G8B8A8_UNORM, false)?;
        let depth = self.image(width, height, vk::Format::D32_SFLOAT, true)?;
        Ok(Target {
            color,
            _depth: depth,
            width,
            height,
            framebuffer: Mutex::new(None),
        })
    }
    pub fn create_pipeline(&self, desc: &PipelineDesc<'_>) -> Result<Pipeline> {
        if desc.vertex_spirv.first() != Some(&0x07230203)
            || desc.fragment_spirv.first() != Some(&0x07230203)
            || desc.push_constant_bytes > 128
            || !desc.push_constant_bytes.is_multiple_of(4)
            || desc.vertex_stride == 0
            || desc.attributes.is_empty()
        {
            return Err(Error::Invalid("descrição de pipeline inválida"));
        }
        for attribute in desc.attributes {
            let size = match attribute.format {
                VertexFormat::Float2 => 8,
                VertexFormat::Float3 => 12,
                VertexFormat::Float4 => 16,
            };
            if attribute
                .offset
                .checked_add(size)
                .is_none_or(|end| end > desc.vertex_stride)
            {
                return Err(Error::Invalid("atributo fora do vértice"));
            }
        }
        let attachments = [
            vk::AttachmentDescription::default()
                .format(vk::Format::R8G8B8A8_UNORM)
                .samples(vk::SampleCountFlags::TYPE_1)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::STORE)
                .initial_layout(vk::ImageLayout::UNDEFINED)
                .final_layout(vk::ImageLayout::TRANSFER_SRC_OPTIMAL),
            vk::AttachmentDescription::default()
                .format(vk::Format::D32_SFLOAT)
                .samples(vk::SampleCountFlags::TYPE_1)
                .load_op(vk::AttachmentLoadOp::CLEAR)
                .store_op(vk::AttachmentStoreOp::DONT_CARE)
                .initial_layout(vk::ImageLayout::UNDEFINED)
                .final_layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL),
        ];
        let color = [vk::AttachmentReference::default()
            .attachment(0)
            .layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)];
        let depth = vk::AttachmentReference::default()
            .attachment(1)
            .layout(vk::ImageLayout::DEPTH_STENCIL_ATTACHMENT_OPTIMAL);
        let subpass = [vk::SubpassDescription::default()
            .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
            .color_attachments(&color)
            .depth_stencil_attachment(&depth)];
        let dependencies = [
            vk::SubpassDependency::default()
                .src_subpass(vk::SUBPASS_EXTERNAL)
                .dst_subpass(0)
                .src_stage_mask(vk::PipelineStageFlags::ALL_COMMANDS)
                .dst_stage_mask(
                    vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT
                        | vk::PipelineStageFlags::EARLY_FRAGMENT_TESTS,
                )
                .src_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE)
                .dst_access_mask(
                    vk::AccessFlags::COLOR_ATTACHMENT_WRITE
                        | vk::AccessFlags::DEPTH_STENCIL_ATTACHMENT_WRITE,
                ),
            vk::SubpassDependency::default()
                .src_subpass(0)
                .dst_subpass(vk::SUBPASS_EXTERNAL)
                .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
                .dst_stage_mask(vk::PipelineStageFlags::TRANSFER)
                .src_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
                .dst_access_mask(vk::AccessFlags::TRANSFER_READ),
        ];
        let raw = &self.inner.raw;
        let pass = unsafe {
            raw.create_render_pass(
                &vk::RenderPassCreateInfo::default()
                    .attachments(&attachments)
                    .subpasses(&subpass)
                    .dependencies(&dependencies),
                None,
            )
        }
        .map_err(error)?;
        let mut pipeline = Pipeline {
            owner: self.inner.clone(),
            handle: vk::Pipeline::null(),
            layout: vk::PipelineLayout::null(),
            pass,
            constant_bytes: desc.push_constant_bytes,
        };
        let constants = [vk::PushConstantRange::default()
            .stage_flags(vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT)
            .offset(0)
            .size(desc.push_constant_bytes)];
        pipeline.layout = unsafe {
            raw.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default().push_constant_ranges(
                    if desc.push_constant_bytes > 0 {
                        &constants
                    } else {
                        &[]
                    },
                ),
                None,
            )
        }
        .map_err(error)?;
        let vertex = unsafe {
            raw.create_shader_module(
                &vk::ShaderModuleCreateInfo::default().code(desc.vertex_spirv),
                None,
            )
        }
        .map_err(error)?;
        let fragment = match unsafe {
            raw.create_shader_module(
                &vk::ShaderModuleCreateInfo::default().code(desc.fragment_spirv),
                None,
            )
        } {
            Ok(module) => module,
            Err(e) => {
                unsafe { raw.destroy_shader_module(vertex, None) };
                return Err(error(e));
            }
        };
        let entry = CString::new("main").unwrap();
        let stages = [
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::VERTEX)
                .module(vertex)
                .name(&entry),
            vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::FRAGMENT)
                .module(fragment)
                .name(&entry),
        ];
        let binding = [vk::VertexInputBindingDescription::default()
            .binding(0)
            .stride(desc.vertex_stride)
            .input_rate(vk::VertexInputRate::VERTEX)];
        let attributes = desc
            .attributes
            .iter()
            .map(|a| {
                vk::VertexInputAttributeDescription::default()
                    .binding(0)
                    .location(a.location)
                    .offset(a.offset)
                    .format(match a.format {
                        VertexFormat::Float2 => vk::Format::R32G32_SFLOAT,
                        VertexFormat::Float3 => vk::Format::R32G32B32_SFLOAT,
                        VertexFormat::Float4 => vk::Format::R32G32B32A32_SFLOAT,
                    })
            })
            .collect::<Vec<_>>();
        let input = vk::PipelineVertexInputStateCreateInfo::default()
            .vertex_binding_descriptions(&binding)
            .vertex_attribute_descriptions(&attributes);
        let assembly = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let viewport = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let raster = vk::PipelineRasterizationStateCreateInfo::default()
            .polygon_mode(vk::PolygonMode::FILL)
            .cull_mode(vk::CullModeFlags::NONE)
            .front_face(vk::FrontFace::COUNTER_CLOCKWISE)
            .line_width(1.);
        let samples = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let depth = vk::PipelineDepthStencilStateCreateInfo::default()
            .depth_test_enable(true)
            .depth_write_enable(true)
            .depth_compare_op(vk::CompareOp::LESS_OR_EQUAL);
        let colors = [vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA)];
        let blending = vk::PipelineColorBlendStateCreateInfo::default().attachments(&colors);
        let dynamics = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&dynamics);
        let info = [vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&input)
            .input_assembly_state(&assembly)
            .viewport_state(&viewport)
            .rasterization_state(&raster)
            .multisample_state(&samples)
            .depth_stencil_state(&depth)
            .color_blend_state(&blending)
            .dynamic_state(&dynamic)
            .layout(pipeline.layout)
            .render_pass(pass)
            .subpass(0)];
        let result =
            unsafe { raw.create_graphics_pipelines(vk::PipelineCache::null(), &info, None) };
        unsafe {
            raw.destroy_shader_module(vertex, None);
            raw.destroy_shader_module(fragment, None);
        }
        match result {
            Ok(handles) => pipeline.handle = handles[0],
            Err((partial, e)) => {
                for handle in partial {
                    unsafe {
                        raw.destroy_pipeline(handle, None);
                    }
                }
                return Err(error(e));
            }
        }
        Ok(pipeline)
    }
    pub fn render(
        &self,
        target: &Target,
        pipeline: &Pipeline,
        draws: &[Draw<'_>],
        clear: [f32; 4],
        read_pixels: bool,
    ) -> Result<Vec<u8>> {
        if !Arc::ptr_eq(&self.inner, &target.color.owner)
            || !Arc::ptr_eq(&self.inner, &pipeline.owner)
            || clear.iter().any(|v| !v.is_finite())
        {
            return Err(Error::Invalid("dispositivo ou clear inválido"));
        }
        let mut buffers = BTreeMap::new();
        for draw in draws {
            if draw.constants.len() != pipeline.constant_bytes as usize
                || u64::from(draw.index_count) * 4 > draw.indices.len()
                || !draw.index_count.is_multiple_of(3)
                || draw.vertices.0.0.usage & 1 == 0
                || draw.indices.0.0.usage & 2 == 0
            {
                return Err(Error::Invalid("draw inválido"));
            }
            for buffer in [&draw.vertices.0, &draw.indices.0] {
                if !Arc::ptr_eq(&self.inner, &buffer.0.owner) {
                    return Err(Error::Invalid("geometria de outro dispositivo"));
                }
                buffers.insert(Arc::as_ptr(&buffer.0) as usize, buffer);
            }
        }
        let readback = if read_pixels {
            Some(self.create_buffer(
                u64::from(target.width) * u64::from(target.height) * 4,
                BufferUsage::TRANSFER,
                Memory::Readback,
            )?)
        } else {
            None
        };
        let raw = &self.inner.raw;
        let views = [target.color.view, target._depth.view];
        // All RHI raster pipelines share compatible RGBA8/D32 attachments.
        // Retain the framebuffer until this target is resized/dropped.
        let mut cached = target
            .framebuffer
            .lock()
            .map_err(|_| Error::Invalid("framebuffer indisponível"))?;
        let framebuffer = if let Some(handle) = *cached {
            handle
        } else {
            let handle = unsafe {
                raw.create_framebuffer(
                    &vk::FramebufferCreateInfo::default()
                        .render_pass(pipeline.pass)
                        .attachments(&views)
                        .width(target.width)
                        .height(target.height)
                        .layers(1),
                    None,
                )
            }
            .map_err(error)?;
            *cached = Some(handle);
            handle
        };
        let _submit = self
            .inner
            .submit
            .lock()
            .map_err(|_| Error::Invalid("fila indisponível"))?;
        let _guards = buffers
            .values()
            .map(|buffer| {
                buffer
                    .0
                    .access
                    .lock()
                    .map_err(|_| Error::Invalid("buffer indisponível"))
            })
            .collect::<Result<Vec<_>>>()?;
        let result = self.execute_locked(|command| unsafe {
            let area = vk::Rect2D {
                offset: vk::Offset2D { x: 0, y: 0 },
                extent: vk::Extent2D {
                    width: target.width,
                    height: target.height,
                },
            };
            let clear = [
                vk::ClearValue {
                    color: vk::ClearColorValue { float32: clear },
                },
                vk::ClearValue {
                    depth_stencil: vk::ClearDepthStencilValue {
                        depth: 1.,
                        stencil: 0,
                    },
                },
            ];
            raw.cmd_begin_render_pass(
                command,
                &vk::RenderPassBeginInfo::default()
                    .render_pass(pipeline.pass)
                    .framebuffer(framebuffer)
                    .render_area(area)
                    .clear_values(&clear),
                vk::SubpassContents::INLINE,
            );
            raw.cmd_bind_pipeline(command, vk::PipelineBindPoint::GRAPHICS, pipeline.handle);
            raw.cmd_set_viewport(
                command,
                0,
                &[vk::Viewport {
                    x: 0.,
                    y: target.height as f32,
                    width: target.width as f32,
                    height: -(target.height as f32),
                    min_depth: 0.,
                    max_depth: 1.,
                }],
            );
            raw.cmd_set_scissor(command, 0, &[area]);
            for draw in draws {
                raw.cmd_bind_vertex_buffers(command, 0, &[draw.vertices.0.0.handle], &[0]);
                raw.cmd_bind_index_buffer(
                    command,
                    draw.indices.0.0.handle,
                    0,
                    vk::IndexType::UINT32,
                );
                if !draw.constants.is_empty() {
                    raw.cmd_push_constants(
                        command,
                        pipeline.layout,
                        vk::ShaderStageFlags::VERTEX | vk::ShaderStageFlags::FRAGMENT,
                        0,
                        draw.constants,
                    );
                }
                raw.cmd_draw_indexed(command, draw.index_count, 1, 0, 0, 0);
            }
            raw.cmd_end_render_pass(command);
            if let Some(readback) = &readback {
                let region = vk::BufferImageCopy::default()
                    .image_subresource(
                        vk::ImageSubresourceLayers::default()
                            .aspect_mask(vk::ImageAspectFlags::COLOR)
                            .layer_count(1),
                    )
                    .image_extent(vk::Extent3D {
                        width: target.width,
                        height: target.height,
                        depth: 1,
                    });
                raw.cmd_copy_image_to_buffer(
                    command,
                    target.color.handle,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    readback.0.handle,
                    &[region],
                );
                let barrier = vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::HOST_READ);
                raw.cmd_pipeline_barrier(
                    command,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::HOST,
                    vk::DependencyFlags::empty(),
                    &[barrier],
                    &[],
                    &[],
                );
            }
            Ok(())
        });
        result?;
        match readback {
            Some(buffer) => buffer.read(),
            None => Ok(Vec::new()),
        }
    }
    pub(super) fn execute_locked(
        &self,
        record: impl FnOnce(vk::CommandBuffer) -> Result<()>,
    ) -> Result<()> {
        let raw = &self.inner.raw;
        let commands = unsafe {
            raw.allocate_command_buffers(
                &vk::CommandBufferAllocateInfo::default()
                    .command_pool(self.inner.pool)
                    .level(vk::CommandBufferLevel::PRIMARY)
                    .command_buffer_count(1),
            )
        }
        .map_err(error)?;
        let fence = match unsafe { raw.create_fence(&vk::FenceCreateInfo::default(), None) } {
            Ok(fence) => fence,
            Err(e) => {
                unsafe { raw.free_command_buffers(self.inner.pool, &commands) };
                return Err(error(e));
            }
        };
        let result = (|| -> Result<()> {
            unsafe {
                raw.begin_command_buffer(
                    commands[0],
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                )
                .map_err(error)?;
                record(commands[0])?;
                raw.end_command_buffer(commands[0]).map_err(error)?;
                raw.queue_submit(
                    self.inner.queue,
                    &[vk::SubmitInfo::default().command_buffers(&commands)],
                    fence,
                )
                .map_err(error)?;
                raw.wait_for_fences(&[fence], true, u64::MAX)
                    .map_err(error)?;
                Ok(())
            }
        })();
        if result.is_err() {
            unsafe {
                let _ = raw.device_wait_idle();
            }
        }
        unsafe {
            raw.destroy_fence(fence, None);
            raw.free_command_buffers(self.inner.pool, &commands);
        }
        result
    }
}
