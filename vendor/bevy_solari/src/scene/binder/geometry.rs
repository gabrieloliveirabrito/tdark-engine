//! Portable geometry storage for devices without buffer binding arrays.
//! Slab slots retain their existing ids. A small header maps each slot to its
//! offset in the packed data, so instances need no per-frame metadata rewrite.
use super::allocator::RetainedBindingArray;
use bevy_platform::collections::HashSet;
use bevy_render::{
    render_resource::{Buffer, BufferDescriptor, BufferId, BufferUsages},
    renderer::{RenderDevice, RenderQueue},
};

const SLOTS: usize = 500;
const HEADER_BYTES: u64 = SLOTS as u64 * 4;

#[derive(Clone, Debug, PartialEq)]
struct Region {
    slot: usize,
    id: BufferId,
    size: u64,
    offset: u64,
}

fn offsets(
    sizes: impl IntoIterator<Item = Option<u64>>,
    stride: u64,
    limit: u64,
) -> Result<(Vec<(usize, u64)>, u64), String> {
    let mut end = 0_u64;
    let mut regions = Vec::new();
    for (slot, size) in sizes.into_iter().enumerate() {
        if slot >= SLOTS {
            return Err("Packed geometry exceeds 500 mesh slabs".into());
        }
        if let Some(size) = size {
            regions.push((slot, end));
            let aligned = size
                .div_ceil(stride)
                .checked_mul(stride)
                .ok_or("Packed geometry size overflow")?;
            end = end
                .checked_add(aligned)
                .ok_or("Packed geometry size overflow")?;
        }
    }
    let size = HEADER_BYTES
        .checked_add(end.max(stride))
        .ok_or("Packed geometry size overflow")?;
    if size > limit {
        return Err(format!(
            "Packed geometry requires {size} bytes, storage binding limit is {limit}"
        ));
    }
    Ok((regions, size))
}

pub(super) struct GeometryArena {
    pub buffer: Option<Buffer>,
    layout: Vec<Region>,
    stride: u64,
    label: &'static str,
}

impl GeometryArena {
    pub fn new(stride: u64, label: &'static str) -> Self {
        Self {
            buffer: None,
            layout: Vec::new(),
            stride,
            label,
        }
    }

    pub fn update(
        &mut self,
        sources: &RetainedBindingArray<BufferId, Buffer>,
        changed: &HashSet<BufferId>,
        device: &RenderDevice,
        queue: &RenderQueue,
    ) -> Result<bool, String> {
        let buffers = sources.iter().collect::<Vec<_>>();
        let limit = u64::from(device.limits().max_storage_buffer_binding_size)
            .min(device.limits().max_buffer_size);
        let (positions, required) = offsets(
            buffers.iter().map(|buffer| buffer.map(|buffer| buffer.size())),
            self.stride,
            limit,
        )?;
        let layout = positions
            .iter()
            .map(|&(slot, offset)| {
                let source = buffers[slot].unwrap();
                Region {
                    slot,
                    id: source.id(),
                    size: source.size(),
                    offset,
                }
            })
            .collect::<Vec<_>>();
        let rearranged = layout != self.layout;
        let replaced = self
            .buffer
            .as_ref()
            .is_none_or(|buffer| buffer.size() < required);
        if replaced {
            let capacity = required.next_power_of_two().min(limit);
            self.buffer = Some(device.create_buffer(&BufferDescriptor {
                label: Some(self.label),
                size: capacity,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }));
        }
        let target = self.buffer.as_ref().unwrap();
        if rearranged || replaced {
            let mut header = [0_u32; SLOTS];
            for region in &layout {
                header[region.slot] = (region.offset / self.stride) as u32;
            }
            queue.write_buffer(target, 0, bytemuck::cast_slice(&header));
        }
        let mut encoder = device.create_command_encoder(
            &bevy_render::render_resource::CommandEncoderDescriptor {
                label: Some(self.label),
            },
        );
        let mut copied = false;
        for region in &layout {
            if rearranged || replaced || changed.contains(&region.id) {
                encoder.copy_buffer_to_buffer(
                    buffers[region.slot].unwrap(),
                    0,
                    target,
                    HEADER_BYTES + region.offset,
                    region.size,
                );
                copied = true;
            }
        }
        if copied {
            queue.submit([encoder.finish()]);
        }
        self.layout = layout;
        Ok(replaced)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_geometry_offsets_preserve_holes_and_vertex_alignment() {
        let (regions, size) = offsets([Some(52), None, Some(48)], 48, 4096).unwrap();
        assert_eq!(regions, [(0, 0), (2, 96)]);
        assert_eq!(size, HEADER_BYTES + 144);
    }

    #[test]
    fn packed_geometry_rejects_capacity_instead_of_dropping_meshes() {
        assert!(offsets([Some(4096)], 48, 4096).is_err());
        assert!(offsets(std::iter::repeat_n(Some(4), SLOTS + 1), 4, 16384).is_err());
        assert!(offsets([Some(u64::MAX - 48)], 48, u64::MAX).is_err());
    }

    #[test]
    fn packed_geometry_reuses_empty_slots_and_accounts_for_header() {
        assert_eq!(
            offsets([None, Some(8)], 4, HEADER_BYTES + 8).unwrap().0,
            [(1, 0)]
        );
        assert!(offsets([Some(8)], 4, HEADER_BYTES + 7).is_err());
    }
}
