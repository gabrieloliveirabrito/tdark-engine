use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-env-changed=DXC_PATH");
    for file in [
        "src/pbr/common.hlsli",
        "src/pbr/vertex.hlsl",
        "src/pbr/fragment.hlsl",
    ] {
        println!("cargo:rerun-if-changed={file}");
    }
    if env::var_os("CARGO_FEATURE_VULKAN_RASTER").is_none() {
        return;
    }
    let cache = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap())
        .join("../../target/native-tools/dxc/v1.10.2611/bin/x64/dxc.exe");
    let compiler = env::var_os("DXC_PATH")
        .map(PathBuf::from)
        .or_else(|| cache.is_file().then_some(cache))
        .unwrap_or_else(|| PathBuf::from("dxc"));
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for (source, target, profile) in [
        ("vertex.hlsl", "pbr.vert.spv", "vs_6_0"),
        ("fragment.hlsl", "pbr.frag.spv", "ps_6_0"),
    ] {
        let result = Command::new(&compiler)
            .args([
                "-spirv",
                "-fspv-target-env=vulkan1.2",
                "-fvk-use-dx-layout",
                "-Zpc",
                "-E",
                "main",
                "-T",
                profile,
                "-Fo",
            ])
            .arg(output.join(target))
            .arg(PathBuf::from("src/pbr").join(source))
            .output()
            .unwrap_or_else(|error| {
                panic!("DXC necessário para vulkan-raster. Defina DXC_PATH: {error}")
            });
        assert!(
            result.status.success(),
            "DXC: {}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}
