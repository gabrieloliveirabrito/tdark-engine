//! Explicit blocking synchronization for shutdown and offline preparation.
use crate::{Device, Result};
impl Device {
    pub fn wait_idle(&self) -> Result<()> {
        self.0.wait_idle()
    }
}
