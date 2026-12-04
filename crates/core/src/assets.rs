//! Reference-counted CPU assets with a hard budget and explicit scene release.
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct AssetIndex {
    pub schema: u32,
    pub updated: String,
    pub entries: Vec<AssetListing>,
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct AssetListing {
    pub name: String,
    pub source: String,
    pub license: String,
    pub license_url: String,
    pub account_required: bool,
    pub bundled: bool,
}
#[derive(Debug, thiserror::Error)]
pub enum AssetError {
    #[error("Asset fora da raiz do projeto")]
    OutsideRoot,
    #[error("Asset de {requested} bytes excede o orçamento disponível de {available} bytes")]
    Budget { requested: u64, available: u64 },
    #[error("Asset I/O: {0}")]
    Io(#[from] std::io::Error),
}
pub struct AssetStore {
    root: PathBuf,
    budget: u64,
    used: u64,
    entries: HashMap<PathBuf, Arc<Vec<u8>>>,
}
impl AssetStore {
    pub fn new(root: &Path, budget: u64) -> Result<Self, AssetError> {
        Ok(Self {
            root: root.canonicalize()?,
            budget,
            used: 0,
            entries: HashMap::new(),
        })
    }
    pub fn load(&mut self, relative: &Path) -> Result<Arc<Vec<u8>>, AssetError> {
        let path = self.root.join(relative).canonicalize()?;
        if !path.starts_with(&self.root) {
            return Err(AssetError::OutsideRoot);
        }
        if let Some(data) = self.entries.get(&path) {
            return Ok(data.clone());
        }
        let size = std::fs::metadata(&path)?.len();
        let available = self.budget.saturating_sub(self.used);
        if size > available {
            return Err(AssetError::Budget {
                requested: size,
                available,
            });
        }
        let data = Arc::new(std::fs::read(&path)?);
        let size = data.len() as u64;
        if size > available {
            return Err(AssetError::Budget {
                requested: size,
                available,
            });
        }
        self.used += size;
        self.entries.insert(path, data.clone());
        Ok(data)
    }
    /// Drop only unreferenced assets; in-use data is never invalidated to satisfy a budget.
    pub fn release_unused(&mut self) {
        self.entries.retain(|_, data| {
            if Arc::strong_count(data) == 1 {
                self.used -= data.len() as u64;
                false
            } else {
                true
            }
        });
    }
    pub fn used_bytes(&self) -> u64 {
        self.used
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budgets_sharing_and_scene_release() {
        let root = std::env::temp_dir().join(format!("tdark-assets-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.bin"), [1; 16]).unwrap();
        std::fs::write(root.join("b.bin"), [2; 16]).unwrap();
        let mut store = AssetStore::new(&root, 20).unwrap();
        let a = store.load(Path::new("a.bin")).unwrap();
        assert!(Arc::ptr_eq(&a, &store.load(Path::new("a.bin")).unwrap()));
        assert!(matches!(
            store.load(Path::new("b.bin")),
            Err(AssetError::Budget { .. })
        ));
        store.release_unused();
        assert_eq!(store.used_bytes(), 16);
        drop(a);
        store.release_unused();
        assert_eq!(store.used_bytes(), 0);
        assert!(store.load(Path::new("b.bin")).is_ok());
        std::fs::remove_file(root.join("a.bin")).unwrap();
        std::fs::remove_file(root.join("b.bin")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
