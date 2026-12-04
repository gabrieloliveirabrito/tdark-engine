# Local changes to Bevy Solari 0.20.1

The upstream MIT/Apache-2.0 licenses are preserved. This is a source patch,
not an upstream release or a claim of DirectX feature support.

Only the reference pathtracer was extended:

- Four independent paths per pixel per dispatch; accumulation counts every path.
- Optional three-pass à-trous display filter, guided by normal, path distance,
  material albedo and luminance. Perfect reflections propagate the guides to
  the first shaded surface to preserve reflected geometry and texture detail.
- Raw floating-point radiance accumulation remains unfiltered. The display
  filter can be disabled to inspect the reference output.
- Three temporary filter targets and one albedo target are reused through
  Bevy's texture cache. Filter textures are removed with the pathtracer.

The filter is spatial, with no motion reprojection. Moving scenes still need
fresh samples; pausing the scene and keeping the camera still allows convergence.
This is not DLSS Ray Reconstruction. Solari realtime and DLSS are unchanged.
