//! Source-data failures are editorial diagnostics, never gameplay components.
use crate::{asset_browser, importer, state::EditorState};
use bevy::prelude::*;
use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant, SystemTime},
};

type Stamp = Option<(SystemTime, u64)>;
type Inspection = (
    PathBuf,
    String,
    Stamp,
    Vec<(PathBuf, Stamp)>,
    Result<(), String>,
);

#[derive(Resource, Default)]
struct Checks {
    project: Option<PathBuf>,
    stamps: BTreeMap<(PathBuf, String), Stamp>,
    dependencies: BTreeMap<(PathBuf, String), Vec<(PathBuf, Stamp)>>,
    pending: Option<std::sync::Mutex<Receiver<Inspection>>>,
    next_scan: Option<Instant>,
}

pub fn install(app: &mut App) {
    app.init_resource::<Checks>().add_systems(Update, update);
}

fn update(mut state: ResMut<EditorState>, mut checks: ResMut<Checks>) {
    if state.standalone || state.launcher {
        return;
    }
    if checks.project.as_ref() != Some(&state.project_dir) {
        checks.project = Some(state.project_dir.clone());
        checks.next_scan = None;
        state.model_issues.clear();
    }
    if let Some(receiver) = &checks.pending {
        let reply = receiver.lock().ok().map(|receiver| receiver.try_recv());
        if matches!(reply, Some(Err(mpsc::TryRecvError::Disconnected))) {
            checks.pending = None;
        } else if let Some(Ok((project, asset, stamp, dependencies, result))) = reply {
            checks.pending = None;
            checks
                .stamps
                .insert((project.clone(), asset.clone()), stamp);
            checks
                .dependencies
                .insert((project.clone(), asset.clone()), dependencies);
            if project == state.project_dir {
                match result {
                    Ok(()) => {
                        state.model_issues.remove(&asset);
                    }
                    Err(error) => {
                        state.model_issues.insert(asset, error);
                    }
                }
            }
        }
    }
    if let Some(asset) = state.model_recheck.take() {
        checks.stamps.remove(&(state.project_dir.clone(), asset));
        checks.next_scan = None;
    }
    if checks.pending.is_some() || checks.next_scan.is_some_and(|time| time > Instant::now()) {
        return;
    }
    checks.next_scan = Some(Instant::now() + Duration::from_secs(1));
    let project = state.project_dir.clone();
    let root = asset_browser::root(&project);
    let assets = state
        .active_scene()
        .entities
        .iter()
        .filter_map(|entity| entity.gltf_asset.clone())
        .collect::<std::collections::BTreeSet<_>>();
    state.model_issues.retain(|asset, _| assets.contains(asset));
    checks
        .stamps
        .retain(|(directory, asset), _| directory == &project && assets.contains(asset));
    checks
        .dependencies
        .retain(|(directory, asset), _| directory == &project && assets.contains(asset));
    for asset in assets {
        let path = root.join(&asset);
        let stamp = file_stamp(&path);
        let key = (project.clone(), asset.clone());
        let dependency_changed = checks
            .dependencies
            .get(&key)
            .is_some_and(|files| files.iter().any(|(path, stamp)| file_stamp(path) != *stamp));
        if checks.stamps.get(&key) == Some(&stamp) && !dependency_changed {
            continue;
        }
        let (send, receive) = mpsc::channel();
        checks.pending = Some(std::sync::Mutex::new(receive));
        std::thread::spawn(move || {
            let result = importer::validate_geometry(&path);
            let dependencies = dependencies(&path)
                .into_iter()
                .map(|path| {
                    let stamp = file_stamp(&path);
                    (path, stamp)
                })
                .collect();
            let _ = send.send((project, asset, stamp, dependencies, result));
        });
        break;
    }
}

fn file_stamp(path: &std::path::Path) -> Stamp {
    std::fs::metadata(path)
        .ok()
        .and_then(|metadata| Some((metadata.modified().ok()?, metadata.len())))
}
fn dependencies(path: &std::path::Path) -> Vec<PathBuf> {
    let Ok(gltf) = gltf::Gltf::open(path) else {
        return vec![];
    };
    let Some(base) = path.parent() else {
        return vec![];
    };
    gltf.buffers()
        .filter_map(|buffer| match buffer.source() {
            gltf::buffer::Source::Uri(uri) => Some(uri),
            _ => None,
        })
        .chain(gltf.images().filter_map(|image| match image.source() {
            gltf::image::Source::Uri { uri, .. } => Some(uri),
            _ => None,
        }))
        .filter(|uri| !uri.starts_with("data:"))
        .filter_map(|uri| {
            let relative = percent_encoding::percent_decode_str(uri)
                .decode_utf8()
                .ok()?;
            if std::path::Path::new(relative.as_ref()).is_absolute()
                || relative.contains(':')
                || relative.split(['/', '\\']).any(|part| part == "..")
            {
                return None;
            }
            Some(base.join(relative.as_ref()))
        })
        .collect()
}
