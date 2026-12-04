use serde::{Serialize, de::DeserializeOwned};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
static WRITE_SEQUENCE: AtomicU64 = AtomicU64::new(0);
#[derive(Debug, thiserror::Error)]
pub enum DataError {
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("Formato de dados: {0}")]
    Format(String),
    #[error("Validação: {0}")]
    Validation(String),
}
pub fn read<T: DeserializeOwned>(path: &Path) -> Result<T, DataError> {
    let bytes = std::fs::read_to_string(path)?;
    match path.extension().and_then(|e| e.to_str()).unwrap_or("json") {
        "yaml" | "yml" => {
            serde_yaml::from_str(&bytes).map_err(|e| DataError::Format(e.to_string()))
        }
        "xml" => quick_xml::de::from_str(&bytes).map_err(|e| DataError::Format(e.to_string())),
        "toon" => {
            let value = toon_format::decode_default(&bytes)
                .map_err(|e| DataError::Format(e.to_string()))?;
            serde_json::from_value(value).map_err(|e| DataError::Format(e.to_string()))
        }
        _ => serde_json::from_str(&bytes).map_err(|e| DataError::Format(e.to_string())),
    }
}
/// Same-directory temporary, fsync and atomic replacement. Never truncate the live file.
pub fn atomic_write<T: Serialize>(path: &Path, value: &T) -> Result<(), DataError> {
    if let Some(p) = path.parent() {
        std::fs::create_dir_all(p)?;
    }
    let tmp = path.with_extension(format!(
        "{}.{}.tmp",
        std::process::id(),
        WRITE_SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| DataError::Format(e.to_string()))?;
    use std::io::Write;
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(&bytes)?;
    f.sync_all()?;
    drop(f);
    if let Err(error) = replace_file(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(error.into());
    }
    Ok(())
}
fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    // Windows indexers and readers without FILE_SHARE_DELETE may briefly deny
    // replacement. Keep the old complete file and retry, never delete it first.
    let deadline = std::time::Instant::now() + std::time::Duration::from_millis(100);
    loop {
        match std::fs::rename(from, to) {
            Err(error)
                if cfg!(windows)
                    && matches!(error.raw_os_error(), Some(5 | 32 | 33))
                    && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            result => return result,
        }
    }
}
pub fn load_scene(path: &Path) -> Result<crate::scene::Scene, DataError> {
    let scene: crate::scene::Scene = read(path)?;
    scene.validate().map_err(DataError::Validation)?;
    Ok(scene)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn atomic_roundtrip_and_bad_data() {
        let p = std::env::temp_dir().join(format!("tdark-scene-{}.json", std::process::id()));
        let s = crate::scene::Scene::new(&Default::default());
        atomic_write(&p, &s).unwrap();
        atomic_write(&p, &s).unwrap();
        assert_eq!(load_scene(&p).unwrap(), s);
        std::fs::write(&p, "broken").unwrap();
        assert!(load_scene(&p).is_err());
        std::fs::remove_file(p).unwrap();
    }
    #[test]
    fn typed_json_yaml_xml_toon() {
        #[derive(Debug, serde::Deserialize, PartialEq)]
        struct Config {
            title: String,
            count: u32,
        }
        let root = std::env::temp_dir().join(format!("tdark-formats-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        for (ext, text) in [
            ("json", r#"{"title":"demo","count":2}"#),
            ("yaml", "title: demo\ncount: 2\n"),
            (
                "xml",
                "<Config><title>demo</title><count>2</count></Config>",
            ),
            ("toon", "title: demo\ncount: 2"),
        ] {
            let p = root.join(format!("config.{ext}"));
            std::fs::write(&p, text).unwrap();
            assert_eq!(
                read::<Config>(&p).unwrap(),
                Config {
                    title: "demo".into(),
                    count: 2
                }
            );
            std::fs::remove_file(p).unwrap();
        }
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn concurrent_writers_never_share_a_temporary_or_publish_partial_json() {
        let path = std::env::temp_dir().join(format!(
            "tdark-atomic-concurrent-{}.json",
            std::process::id()
        ));
        atomic_write(&path, &vec![0_u64; 128]).unwrap();
        std::thread::scope(|scope| {
            for writer in 1..=2 {
                let path = &path;
                scope.spawn(move || {
                    for _ in 0..32 {
                        atomic_write(path, &vec![writer; 128]).unwrap();
                    }
                });
            }
            for _ in 0..128 {
                let value: Vec<u64> = read(&path).unwrap();
                assert_eq!(value.len(), 128);
                assert!(value.iter().all(|v| *v == value[0]));
            }
        });
        std::fs::remove_file(path).unwrap();
    }
}
