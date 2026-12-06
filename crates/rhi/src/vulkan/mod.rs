use crate::{
    Error, Memory, Result,
    resources::{BufferUsage, MemoryStats},
};
use ash::{Entry, vk};
use std::{
    ffi::{CStr, CString},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
mod raster;
#[cfg(windows)]
mod surface;
pub(crate) use raster::{Pipeline, Target};
#[cfg(windows)]
pub(crate) use surface::Surface;

fn error(error: vk::Result) -> Error {
    Error::Vulkan(format!("{error:?}"))
}
#[derive(Clone, Debug)]
pub struct AdapterInfo {
    pub name: String,
    pub api_version: [u32; 3],
    pub device_id: u32,
    /// These are implemented RHI operations, not a renderer feature matrix.
    pub native_transfers: bool,
}
struct Instance {
    _entry: Entry,
    raw: ash::Instance,
    surface: vk::SurfaceKHR,
}
impl Drop for Instance {
    fn drop(&mut self) {
        unsafe {
            if self.surface != vk::SurfaceKHR::null() {
                ash::khr::surface::Instance::new(&self._entry, &self.raw)
                    .destroy_surface(self.surface, None);
            }
            self.raw.destroy_instance(None);
        }
    }
}
struct Inner {
    _instance: Instance,
    raw: ash::Device,
    memory: vk::PhysicalDeviceMemoryProperties,
    queue: vk::Queue,
    pool: vk::CommandPool,
    submit: Mutex<()>,
    buffers: AtomicU64,
    bytes: AtomicU64,
    physical: vk::PhysicalDevice,
}
impl Drop for Inner {
    fn drop(&mut self) {
        unsafe {
            let _ = self.raw.device_wait_idle();
            self.raw.destroy_command_pool(self.pool, None);
            self.raw.destroy_device(None);
        }
    }
}
#[derive(Clone)]
pub(crate) struct Device {
    inner: Arc<Inner>,
    pub info: AdapterInfo,
}
impl Device {
    pub fn wait_idle(&self) -> Result<()> {
        let _submit = self
            .inner
            .submit
            .lock()
            .map_err(|_| Error::Invalid("fila indisponível"))?;
        unsafe { self.inner.raw.device_wait_idle() }.map_err(error)
    }
    pub fn new() -> Result<Self> {
        Self::new_inner(None)
    }
    #[cfg(windows)]
    pub unsafe fn for_window(hwnd: isize, hinstance: isize) -> Result<(Self, Surface)> {
        let device = Self::new_inner(Some((hwnd, hinstance)))?;
        let surface = Surface::new(device.clone())?;
        Ok((device, surface))
    }
    fn new_inner(window: Option<(isize, isize)>) -> Result<Self> {
        let entry = unsafe { Entry::load() }.map_err(|e| Error::Unavailable(e.to_string()))?;
        let name = CString::new("TDark native RHI").unwrap();
        let application = vk::ApplicationInfo::default()
            .application_name(&name)
            .engine_name(&name)
            .api_version(vk::API_VERSION_1_2);
        let mut extensions = Vec::new();
        if window.is_some() {
            extensions.push(ash::khr::surface::NAME.as_ptr());
            #[cfg(windows)]
            extensions.push(ash::khr::win32_surface::NAME.as_ptr());
        }
        let raw = unsafe {
            entry.create_instance(
                &vk::InstanceCreateInfo::default()
                    .application_info(&application)
                    .enabled_extension_names(&extensions),
                None,
            )
        }
        .map_err(error)?;
        let mut instance = Instance {
            _entry: entry,
            raw,
            surface: vk::SurfaceKHR::null(),
        };
        #[cfg(windows)]
        if let Some((hwnd, hinstance)) = window {
            if hwnd == 0 || hinstance == 0 {
                return Err(Error::Invalid("janela Win32 inválida"));
            }
            instance.surface = unsafe {
                ash::khr::win32_surface::Instance::new(&instance._entry, &instance.raw)
                    .create_win32_surface(
                        &vk::Win32SurfaceCreateInfoKHR::default()
                            .hwnd(hwnd)
                            .hinstance(hinstance),
                        None,
                    )
            }
            .map_err(error)?;
        }
        let devices = unsafe { instance.raw.enumerate_physical_devices() }.map_err(error)?;
        let mut candidates = vec![];
        for physical in devices {
            let properties = unsafe { instance.raw.get_physical_device_properties(physical) };
            if properties.api_version < vk::API_VERSION_1_2 {
                continue;
            }
            let queues = unsafe {
                instance
                    .raw
                    .get_physical_device_queue_family_properties(physical)
            };
            if let Some((family, _)) = queues.iter().enumerate().find(|(family, queue)| {
                queue.queue_count > 0
                    && queue
                        .queue_flags
                        .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
                    && (instance.surface == vk::SurfaceKHR::null()
                        || unsafe {
                            ash::khr::surface::Instance::new(&instance._entry, &instance.raw)
                                .get_physical_device_surface_support(
                                    physical,
                                    *family as u32,
                                    instance.surface,
                                )
                                .unwrap_or(false)
                        })
            }) {
                let score = match properties.device_type {
                    vk::PhysicalDeviceType::DISCRETE_GPU => 3,
                    vk::PhysicalDeviceType::INTEGRATED_GPU => 2,
                    _ => 1,
                };
                candidates.push((score, physical, family as u32, properties));
            }
        }
        let (_, physical, family, properties) = candidates
            .into_iter()
            .max_by_key(|candidate| candidate.0)
            .ok_or_else(|| {
                Error::Unavailable("Vulkan 1.2 com fila gráfica/compute não encontrado".into())
            })?;
        let priority = [1.];
        let queues = [vk::DeviceQueueCreateInfo::default()
            .queue_family_index(family)
            .queue_priorities(&priority)];
        let raw = unsafe {
            let extensions = if window.is_some() {
                vec![ash::khr::swapchain::NAME.as_ptr()]
            } else {
                vec![]
            };
            instance.raw.create_device(
                physical,
                &vk::DeviceCreateInfo::default()
                    .queue_create_infos(&queues)
                    .enabled_extension_names(&extensions),
                None,
            )
        }
        .map_err(error)?;
        let pool = match unsafe {
            raw.create_command_pool(
                &vk::CommandPoolCreateInfo::default()
                    .queue_family_index(family)
                    .flags(vk::CommandPoolCreateFlags::TRANSIENT),
                None,
            )
        } {
            Ok(pool) => pool,
            Err(e) => {
                unsafe { raw.destroy_device(None) };
                return Err(error(e));
            }
        };
        let queue = unsafe { raw.get_device_queue(family, 0) };
        let memory = unsafe { instance.raw.get_physical_device_memory_properties(physical) };
        let info = AdapterInfo {
            name: unsafe { CStr::from_ptr(properties.device_name.as_ptr()) }
                .to_string_lossy()
                .into_owned(),
            api_version: [
                vk::api_version_major(properties.api_version),
                vk::api_version_minor(properties.api_version),
                vk::api_version_patch(properties.api_version),
            ],
            device_id: properties.device_id,
            native_transfers: true,
        };
        Ok(Self {
            inner: Arc::new(Inner {
                _instance: instance,
                raw,
                memory,
                queue,
                pool,
                submit: Mutex::new(()),
                buffers: AtomicU64::new(0),
                bytes: AtomicU64::new(0),
                physical,
            }),
            info,
        })
    }
    pub fn stats(&self) -> MemoryStats {
        MemoryStats {
            buffers: self.inner.buffers.load(Ordering::Relaxed),
            allocated_bytes: self.inner.bytes.load(Ordering::Relaxed),
        }
    }
    pub fn create_buffer(&self, size: u64, usage: BufferUsage, memory: Memory) -> Result<Buffer> {
        if size == 0 || usize::try_from(size).is_err() {
            return Err(Error::Invalid("tamanho de buffer inválido"));
        }
        let mut flags = vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST;
        for (mask, flag) in [
            (1, vk::BufferUsageFlags::VERTEX_BUFFER),
            (2, vk::BufferUsageFlags::INDEX_BUFFER),
            (4, vk::BufferUsageFlags::UNIFORM_BUFFER),
            (8, vk::BufferUsageFlags::STORAGE_BUFFER),
        ] {
            if usage.0 & mask != 0 {
                flags |= flag;
            }
        }
        let handle = unsafe {
            self.inner.raw.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(size)
                    .usage(flags)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )
        }
        .map_err(error)?;
        self.inner.buffers.fetch_add(1, Ordering::Relaxed);
        let mut allocation = Allocation {
            owner: self.inner.clone(),
            handle,
            memory: vk::DeviceMemory::null(),
            size,
            usage: usage.0,
            allocated: 0,
            mapped: memory != Memory::Device,
            access: Mutex::new(()),
        };
        let requirements = unsafe { self.inner.raw.get_buffer_memory_requirements(handle) };
        let required = if memory == Memory::Device {
            vk::MemoryPropertyFlags::DEVICE_LOCAL
        } else {
            vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT
        };
        let index = (0..self.inner.memory.memory_type_count)
            .find(|&i| {
                requirements.memory_type_bits & (1 << i) != 0
                    && self.inner.memory.memory_types[i as usize]
                        .property_flags
                        .contains(required)
            })
            .ok_or_else(|| {
                Error::Unavailable(format!("Tipo de memória {memory:?} não disponível"))
            })?;
        allocation.memory = unsafe {
            self.inner.raw.allocate_memory(
                &vk::MemoryAllocateInfo::default()
                    .allocation_size(requirements.size)
                    .memory_type_index(index),
                None,
            )
        }
        .map_err(error)?;
        allocation.allocated = requirements.size;
        self.inner
            .bytes
            .fetch_add(requirements.size, Ordering::Relaxed);
        unsafe {
            self.inner
                .raw
                .bind_buffer_memory(handle, allocation.memory, 0)
        }
        .map_err(error)?;
        Ok(Buffer(Arc::new(allocation)))
    }
    pub fn copy(&self, source: &Buffer, destination: &Buffer, size: u64) -> Result<()> {
        if !Arc::ptr_eq(&self.inner, &source.0.owner)
            || !Arc::ptr_eq(&self.inner, &destination.0.owner)
        {
            return Err(Error::Invalid("buffers pertencem a outro dispositivo"));
        }
        if Arc::ptr_eq(&source.0, &destination.0)
            || size == 0
            || size > source.len()
            || size > destination.len()
        {
            return Err(Error::Invalid("intervalo de cópia inválido"));
        }
        let _submit = self
            .inner
            .submit
            .lock()
            .map_err(|_| Error::Invalid("fila indisponível"))?;
        let _source = source
            .0
            .access
            .lock()
            .map_err(|_| Error::Invalid("buffer indisponível"))?;
        let _destination = destination
            .0
            .access
            .lock()
            .map_err(|_| Error::Invalid("buffer indisponível"))?;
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
        let command = commands[0];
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
                    command,
                    &vk::CommandBufferBeginInfo::default()
                        .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT),
                )
                .map_err(error)?;
                let before = vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::HOST_WRITE | vk::AccessFlags::MEMORY_WRITE)
                    .dst_access_mask(
                        vk::AccessFlags::TRANSFER_READ | vk::AccessFlags::TRANSFER_WRITE,
                    );
                raw.cmd_pipeline_barrier(
                    command,
                    vk::PipelineStageFlags::HOST | vk::PipelineStageFlags::ALL_COMMANDS,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::DependencyFlags::empty(),
                    &[before],
                    &[],
                    &[],
                );
                raw.cmd_copy_buffer(
                    command,
                    source.0.handle,
                    destination.0.handle,
                    &[vk::BufferCopy::default().size(size)],
                );
                let after = vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::HOST_READ | vk::AccessFlags::MEMORY_READ);
                raw.cmd_pipeline_barrier(
                    command,
                    vk::PipelineStageFlags::TRANSFER,
                    vk::PipelineStageFlags::HOST | vk::PipelineStageFlags::ALL_COMMANDS,
                    vk::DependencyFlags::empty(),
                    &[after],
                    &[],
                    &[],
                );
                raw.end_command_buffer(command).map_err(error)?;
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
struct Allocation {
    owner: Arc<Inner>,
    handle: vk::Buffer,
    memory: vk::DeviceMemory,
    size: u64,
    usage: u32,
    allocated: u64,
    mapped: bool,
    access: Mutex<()>,
}
impl Drop for Allocation {
    fn drop(&mut self) {
        unsafe {
            self.owner.raw.destroy_buffer(self.handle, None);
            if self.memory != vk::DeviceMemory::null() {
                self.owner.raw.free_memory(self.memory, None);
            }
            self.owner.buffers.fetch_sub(1, Ordering::Relaxed);
            self.owner
                .bytes
                .fetch_sub(self.allocated, Ordering::Relaxed);
        }
    }
}
#[derive(Clone)]
pub(crate) struct Buffer(Arc<Allocation>);
impl Buffer {
    pub fn len(&self) -> u64 {
        self.0.size
    }
    pub fn write(&self, offset: u64, bytes: &[u8]) -> Result<()> {
        if !self.0.mapped
            || offset
                .checked_add(bytes.len() as u64)
                .is_none_or(|end| end > self.len())
        {
            return Err(Error::Invalid("buffer não mapeável ou intervalo inválido"));
        }
        let _access = self
            .0
            .access
            .lock()
            .map_err(|_| Error::Invalid("buffer indisponível"))?;
        unsafe {
            let pointer = self
                .0
                .owner
                .raw
                .map_memory(
                    self.0.memory,
                    0,
                    vk::WHOLE_SIZE,
                    vk::MemoryMapFlags::empty(),
                )
                .map_err(error)?;
            std::ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                pointer.cast::<u8>().add(offset as usize),
                bytes.len(),
            );
            self.0.owner.raw.unmap_memory(self.0.memory);
        }
        Ok(())
    }
    pub fn read(&self) -> Result<Vec<u8>> {
        if !self.0.mapped {
            return Err(Error::Invalid("buffer não mapeável"));
        }
        let _access = self
            .0
            .access
            .lock()
            .map_err(|_| Error::Invalid("buffer indisponível"))?;
        let mut output = vec![0; self.len() as usize];
        unsafe {
            let pointer = self
                .0
                .owner
                .raw
                .map_memory(
                    self.0.memory,
                    0,
                    vk::WHOLE_SIZE,
                    vk::MemoryMapFlags::empty(),
                )
                .map_err(error)?;
            std::ptr::copy_nonoverlapping(pointer.cast::<u8>(), output.as_mut_ptr(), output.len());
            self.0.owner.raw.unmap_memory(self.0.memory);
        }
        Ok(output)
    }
}
