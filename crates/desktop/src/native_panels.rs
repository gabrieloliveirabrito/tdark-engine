use crate::{dock, state::EditorState, ui};
use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    ecs::schedule::ScheduleLabel,
    prelude::*,
    window::{WindowCloseRequested, WindowRef},
};
use bevy_egui::{EguiContexts, EguiSchedule, egui};

const PANELS: [&str; 5] = [
    "Hierarquia",
    "Inspetor",
    "Biblioteca",
    "Console",
    "Assets abertos",
];

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct PanelPass(&'static str);

#[derive(Component)]
struct DetachedPanel {
    tab: &'static str,
    window: Entity,
}

pub(crate) fn install(app: &mut App) {
    app.add_systems(Update, sync);
    for tab in PANELS {
        app.add_systems(
            PanelPass(tab),
            move |mut contexts: EguiContexts,
                  panels: Query<(Entity, &DetachedPanel)>,
                  mut state: ResMut<EditorState>| {
                let Some((camera, _)) = panels.iter().find(|(_, panel)| panel.tab == tab) else {
                    return;
                };
                let Ok(ctx) = contexts.ctx_for_entity_mut(camera) else {
                    return;
                };
                ui::theme(ctx);
                let mut root = ui::root_ui(ctx);
                egui::Panel::top("panel-toolbar").show(&mut root, |ui| {
                    ui.horizontal(|ui| {
                        ui.strong(tab);
                        if ui.button("Encaixar no editor").clicked() {
                            state.detached_panels.retain(|name| name != tab);
                        }
                    });
                });
                egui::CentralPanel::default().show(&mut root, |ui| {
                    dock::panel_ui(&mut state, ui, tab);
                });
                ui::fps_corner(&state, ctx);
            },
        );
    }
}

fn sync(
    mut commands: Commands,
    mut state: ResMut<EditorState>,
    panels: Query<(Entity, &DetachedPanel)>,
    windows: Query<&Window>,
    mut closing: MessageReader<WindowCloseRequested>,
) {
    if state.standalone || state.launcher {
        return;
    }
    let closing = closing.read().map(|event| event.window).collect::<Vec<_>>();
    for (camera, panel) in &panels {
        if !state.detached_panels.iter().any(|tab| tab == panel.tab)
            || windows.get(panel.window).is_err()
            || closing.contains(&panel.window)
        {
            state.detached_panels.retain(|tab| tab != panel.tab);
            if let Some(dock) = &mut state.dock {
                let tab = panel.tab.to_owned();
                if dock.find_tab(&tab).is_none() {
                    dock.main_surface_mut().push_to_focused_leaf(tab);
                }
            }
            commands.entity(camera).despawn();
            if windows.get(panel.window).is_ok() {
                commands.entity(panel.window).try_despawn();
            }
        }
    }
    for tab in PANELS {
        if state.detached_panels.iter().any(|name| name == tab)
            && !panels.iter().any(|(_, panel)| panel.tab == tab)
        {
            let window = commands
                .spawn(Window {
                    title: format!("TDark · {tab}"),
                    resolution: (640, 720).into(),
                    ..default()
                })
                .id();
            commands.spawn((
                Camera2d,
                Camera::default(),
                RenderTarget::Window(WindowRef::Entity(window)),
                RenderLayers::none(),
                EguiSchedule::new(PanelPass(tab)),
                DetachedPanel { tab, window },
            ));
        }
    }
}
