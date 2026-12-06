//! Narrow, on-demand automation. Never serialize the complete scene every frame.
use crate::state::EditorState;
use bevy::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};
use tdark_services::automation::Bridge;

#[derive(Resource)]
struct Connection {
    bridge: Option<Bridge>,
    project: std::path::PathBuf,
    writable: bool,
}
pub fn install(app: &mut App) {
    if !std::env::args().any(|a| a == "--mcp") {
        return;
    }
    let state = app.world().resource::<EditorState>();
    if state.render_worker {
        return;
    }
    let writable = !state.standalone && std::env::args().any(|a| a == "--mcp-write");
    let project = state.project_dir.clone();
    match Bridge::listen(&state.project_dir, writable) {
        Ok(bridge) => {
            let pid = bridge.endpoint.pid;
            if std::env::args().any(|a| a == "--mcp-stdio") {
                let endpoint = bridge.endpoint.clone();
                std::thread::Builder::new()
                    .name("tdark-mcp-stdio".into())
                    .spawn(move || {
                        let stdin = std::io::stdin();
                        let stdout = std::io::stdout();
                        if let Err(error) = tdark_services::automation::serve(
                            &endpoint,
                            stdin.lock(),
                            stdout.lock(),
                        ) {
                            eprintln!("TDark MCP stdio: {error}");
                        }
                    })
                    .expect("thread MCP stdio");
            }
            app.insert_resource(Connection {
                bridge: Some(bridge),
                project,
                writable,
            })
            .add_systems(Update, process.after(crate::view::update));
            app.world_mut().resource_mut::<EditorState>().log(format!(
                "MCP local ativo · PID {pid} · {}",
                if writable {
                    "edição habilitada"
                } else {
                    "somente leitura"
                }
            ));
        }
        Err(error) => app
            .world_mut()
            .resource_mut::<EditorState>()
            .log(format!("MCP: {error}")),
    }
}
fn process(mut connection: ResMut<Connection>, mut state: ResMut<EditorState>) {
    if connection.project != state.project_dir {
        drop(connection.bridge.take());
        connection.project = state.project_dir.clone();
        match Bridge::listen(&connection.project, connection.writable) {
            Ok(bridge) => connection.bridge = Some(bridge),
            Err(error) => state.log(format!("MCP: {error}")),
        }
    }
    let Some(bridge) = &connection.bridge else {
        return;
    };
    for _ in 0..4 {
        let Some(request) = bridge.next() else {
            break;
        };
        let result = execute(
            &mut state,
            &request.tool,
            request.arguments.clone(),
            connection.writable,
        );
        request.respond(result);
    }
}
fn default_limit() -> usize {
    40
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    #[serde(default)]
    offset: usize,
    #[serde(default = "default_limit")]
    limit: usize,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntityQuery {
    id: u64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tail {
    #[serde(default = "default_limit")]
    limit: usize,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    id: u64,
    position: Option<[f32; 3]>,
    rotation: Option<[f32; 3]>,
    scale: Option<[f32; 3]>,
}
fn parse<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|e| e.to_string())
}
fn limit(value: usize) -> Result<usize, String> {
    if (1..=100).contains(&value) {
        Ok(value)
    } else {
        Err("Limite deve ser de 1 a 100".into())
    }
}
fn execute(
    state: &mut EditorState,
    tool: &str,
    arguments: Value,
    writable: bool,
) -> Result<Value, String> {
    match tool {
        "engine_status" => {
            if arguments != json!({}) {
                return Err("Esta ferramenta não recebe argumentos".into());
            }
            let scene = state.active_scene();
            Ok(
                json!({"pid":std::process::id(),"host":if state.standalone {"runtime"} else {"editor"},"renderer":"Bevy/wgpu","project":state.project_dir,"scene":scene.name,"entities":scene.entities.len(),"dirty":state.dirty,"play":if let Some(session)=&state.session { if session.paused {"paused"} else {"playing"} } else if state.standalone {"playing"} else {"stopped"},"graphics":{"backend":state.graphics_status.backend,"camera_active":state.graphics_status.scene_camera_active,"frame_interval_ms":state.graphics_status.frame_interval_ms,"recent_max_frame_interval_ms":state.graphics_status.recent_max_frame_interval_ms,"pipelines":state.graphics_status.pipeline_health},"simulation":state.live.as_ref().map(|s|&s.metrics),"model_issues":state.model_issues,"writable":writable}),
            )
        }
        "scene_entities" => {
            let page: Page = parse(arguments)?;
            let count = limit(page.limit)?;
            let scene = state.active_scene();
            let entities = scene.entities.iter().skip(page.offset).take(count).map(|e| json!({"id":e.id,"name":e.name,"parent":e.parent,"enabled":e.enabled,"render_visible":state.render_visible(e.id),"model":e.gltf_asset,"primitive":e.mesh.as_ref().map(|m|m.primitive),"body":e.body})).collect::<Vec<_>>();
            Ok(
                json!({"total":scene.entities.len(),"offset":page.offset,"next_offset":(page.offset.saturating_add(entities.len()) < scene.entities.len()).then_some(page.offset.saturating_add(entities.len())),"entities":entities}),
            )
        }
        "scene_entity" => {
            let query: EntityQuery = parse(arguments)?;
            let entity = state
                .active_scene()
                .entity(query.id)
                .ok_or("Entidade não encontrada")?;
            // Borrow components individually so collision/geometry buffers are
            // neither cloned nor serialized to inspect a single object.
            let mut result = json!({"id":entity.id,"name":entity.name,"parent":entity.parent,"enabled":entity.enabled,"transform":entity.transform,"body":entity.body,"rigid_body":entity.rigid_body,"velocity":entity.velocity,"mesh":entity.mesh,"gltf_asset":entity.gltf_asset,"collider":entity.collider,"living":entity.living,"navigation":entity.navigation,"character_controller":entity.character_controller,"destructible":entity.destructible,"lighting":entity.lighting,"camera":entity.camera,"animator":entity.animator,"class":entity.class});
            if let Some(surface) = &entity.surface_mesh {
                result["surface_mesh"] = json!({"vertices":surface.vertices.len(),"triangles":surface.triangles.len(),"render":surface.render,"convex_collision":surface.convex_collision});
            }
            if serde_json::to_vec(&result)
                .map_err(|e| e.to_string())?
                .len()
                > 65536
            {
                return Err("Componentes excedem o limite de consulta de 64 KiB".into());
            }
            Ok(json!({"entity":result}))
        }
        "console_tail" => {
            let tail: Tail = parse(arguments)?;
            let count = limit(tail.limit)?;
            Ok(
                json!({"messages":state.logs.iter().skip(state.logs.len().saturating_sub(count)).collect::<Vec<_>>()}),
            )
        }
        "play_control" if writable && !state.standalone => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Control {
                action: String,
            }
            let control: Control = parse(arguments)?;
            match control.action.as_str() {
                "start" => {
                    state.start();
                    if state.session.is_none() {
                        return Err(state.status.clone());
                    }
                }
                "stop" => state.stop(),
                "pause" | "resume" => {
                    state.session.as_mut().ok_or("Play não está ativo")?.paused =
                        control.action == "pause"
                }
                _ => return Err("Ação de Play inválida".into()),
            }
            Ok(json!({"action":control.action,"applied":true}))
        }
        "scene_transform" if writable && !state.standalone => {
            let edit: Edit = parse(arguments)?;
            let mut transform = state
                .active_scene()
                .entity(edit.id)
                .ok_or("Entidade não encontrada")?
                .transform
                .clone();
            if edit.position.is_none() && edit.rotation.is_none() && edit.scale.is_none() {
                return Err("Informe pelo menos um campo de transformação".into());
            }
            if let Some(value) = edit.position {
                transform.position = value.into();
            }
            if let Some(value) = edit.rotation {
                transform.rotation = value.into();
            }
            if let Some(value) = edit.scale {
                transform.scale = value.into();
            }
            if !transform.position.is_finite()
                || !transform.rotation.is_finite()
                || !transform.scale.is_finite()
                || transform.scale.min_element() <= 0.
            {
                return Err("Transformação inválida".into());
            }
            state.checkpoint();
            state
                .active_scene_mut()
                .entities
                .iter_mut()
                .find(|e| e.id == edit.id)
                .ok_or("Entidade não encontrada")?
                .transform = transform.clone();
            state.selected = Some(edit.id);
            state.send_edit();
            state.log(format!(
                "MCP: transformação da entidade {} editada; sem salvar",
                edit.id
            ));
            Ok(json!({"id":edit.id,"transform":transform,"saved":false}))
        }
        _ => Err("Ferramenta indisponível nesta sessão".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn automation_is_bounded_and_explicit_edits_preserve_undo() {
        let mut state = EditorState::new(false);
        let id = state.scene.entities[0].id;
        let before = state.scene.clone();
        assert!(execute(&mut state, "scene_entities", json!({"limit":101}), false).is_err());
        assert!(
            execute(
                &mut state,
                "scene_entities",
                json!({"limit":1,"unexpected":true}),
                false
            )
            .is_err()
        );
        assert!(
            execute(
                &mut state,
                "scene_transform",
                json!({"id":id,"position":[1,2,3]}),
                false
            )
            .is_err()
        );
        assert_eq!(state.scene, before);
        execute(
            &mut state,
            "scene_transform",
            json!({"id":id,"position":[1,2,3]}),
            true,
        )
        .unwrap();
        assert_eq!(
            state.scene.entity(id).unwrap().transform.position,
            Vec3::new(1., 2., 3.)
        );
        state.history.undo(&mut state.scene);
        assert_eq!(state.scene, before);
    }
}
