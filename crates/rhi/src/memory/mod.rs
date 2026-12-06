/// Placement intent; device memory is never exposed as a host pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Memory {
    Device,
    Upload,
    Readback,
}
