//! Shared math vocabulary; all lengths and query distances are metres.
pub use glam::camera;
pub use glam::{EulerRot, Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
pub fn normalize_safe(v: Vec3) -> Vec3 {
    if v.is_finite() {
        v.normalize_or_zero()
    } else {
        Vec3::ZERO
    }
}
pub fn project_on_plane(v: Vec3, normal: Vec3) -> Vec3 {
    let n = normalize_safe(normal);
    v - n * v.dot(n)
}
pub fn local_to_world(point: Vec3, transform: Mat4) -> Vec3 {
    transform.transform_point3(point)
}
pub fn world_to_local(point: Vec3, transform: Mat4) -> Option<Vec3> {
    let inverse = transform.inverse();
    inverse.is_finite().then(|| inverse.transform_point3(point))
}
#[derive(Clone, Copy, Debug)]
pub struct Sphere {
    pub center: Vec3,
    pub radius: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}
impl Aabb {
    pub fn contains(&self, p: Vec3) -> bool {
        p.cmpge(self.min).all() && p.cmple(self.max).all()
    }
}
