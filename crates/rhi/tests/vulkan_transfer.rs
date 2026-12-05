use tdark_rhi::{BufferUsage, Device, Memory, MemoryStats};
#[test]
#[ignore = "requires a real Vulkan 1.2 device"]
fn gpu_transfer_roundtrip_owns_resources_until_completion() {
    let device = Device::vulkan().unwrap();
    println!("Adapter: {:?}", device.adapter());
    let bytes = (0..65536_u32)
        .flat_map(|i| (i.wrapping_mul(7919)).to_le_bytes())
        .collect::<Vec<_>>();
    let buffer = device
        .upload(&bytes, BufferUsage::VERTEX | BufferUsage::STORAGE)
        .unwrap();
    assert_eq!(device.download(&buffer).unwrap(), bytes);
    assert!(buffer.write(0, &[1]).is_err());
    let mapped = device
        .create_buffer(16, BufferUsage::TRANSFER, Memory::Upload)
        .unwrap();
    assert!(mapped.write(15, &[1, 2]).is_err());
    assert!(device.copy(&mapped, &mapped, 1).is_err());
    drop(mapped);
    drop(buffer);
    assert_eq!(device.memory_stats(), MemoryStats::default());
}
