use crate::{state::EditorState, ui};
use bevy_egui::egui::{self, Color32};
use egui_dock::{DockArea, DockState, NodeIndex, Style, TabViewer};
fn layout() -> DockState<String> {
    let mut d = DockState::new(vec!["Scene".into(), "Game".into()]);
    let [center, _] =
        d.main_surface_mut()
            .split_left(NodeIndex::root(), 0.17, vec!["Hierarquia".into()]);
    let [center, _] = d
        .main_surface_mut()
        .split_right(center, 0.75, vec!["Inspetor".into()]);
    d.main_surface_mut().split_below(
        center,
        0.70,
        vec![
            "Biblioteca".into(),
            "Console".into(),
            "Assets abertos".into(),
        ],
    );
    d
}
pub fn show(state: &mut EditorState, root: &mut egui::Ui) {
    let mut dock = state.dock.take().unwrap_or_else(layout);
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(root, |ui| {
            DockArea::new(&mut dock)
                .style(Style::from_egui(ui.style()))
                .show_inside(ui, &mut Viewer(state));
        });
    // Floating dock surfaces are still inside the primary OS window. Convert
    // them to Bevy windows, each with its own Egui context.
    let floating = dock
        .iter_surfaces_indexed()
        .filter(|(_, surface)| matches!(surface, egui_dock::Surface::Window(..)))
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    for index in floating.into_iter().rev() {
        if let Some(surface) = dock.remove_surface(index) {
            state
                .detached_panels
                .extend(surface.iter_all_tabs().map(|(_, tab)| tab.clone()));
        }
    }
    for tab in &state.detached_panels {
        if let Some(path) = dock.find_tab(tab) {
            dock.remove_tab(path);
        }
    }
    state.dock = Some(dock);
}

pub(crate) fn select_view(state: &mut EditorState, tab: &str) {
    let dock = state.dock.get_or_insert_with(layout);
    if let Some(path) = dock.find_tab(&tab.to_owned()) {
        let _ = dock.set_active_tab(path);
    }
    state.game_view = tab == "Game";
}

pub(crate) fn panel_ui(state: &mut EditorState, ui: &mut egui::Ui, tab: &str) {
    Viewer(state).ui(ui, &mut tab.to_owned());
}
struct Viewer<'a>(&'a mut EditorState);
fn hierarchy_row(ui: &mut egui::Ui, id: u64, selected: bool, label: String) -> egui::Response {
    let response = ui
        .push_id(id, |ui| {
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), 28.),
                egui::Sense::click_and_drag(),
            );
            let visuals = ui.style().interact_selectable(&response, selected);
            if selected || response.hovered() {
                ui.painter().rect_filled(rect, 3., visuals.bg_fill);
            }
            ui.painter().with_clip_rect(rect.shrink(2.)).text(
                rect.left_center() + egui::vec2(25., 0.),
                egui::Align2::LEFT_CENTER,
                &label,
                egui::FontId::proportional(13.),
                visuals.text_color(),
            );
            response.on_hover_text(label)
        })
        .inner;
    let center = response.rect.left_center() + egui::vec2(12., 0.);
    let stroke = egui::Stroke::new(1.2, ui.visuals().text_color());
    let corners = [
        center + egui::vec2(0., -6.),
        center + egui::vec2(5., -3.),
        center + egui::vec2(5., 3.),
        center + egui::vec2(0., 6.),
        center + egui::vec2(-5., 3.),
        center + egui::vec2(-5., -3.),
    ];
    ui.painter()
        .add(egui::Shape::closed_line(corners.to_vec(), stroke));
    for corner in [corners[1], corners[3], corners[5]] {
        ui.painter().line_segment([center, corner], stroke);
    }
    response.dnd_set_drag_payload(id);
    response
}

struct HierarchyItem {
    id: u64,
    name: String,
    parent: Option<u64>,
}

fn hierarchy_branch(
    ui: &mut egui::Ui,
    items: &[HierarchyItem],
    children: &std::collections::BTreeMap<Option<u64>, Vec<usize>>,
    selected: Option<u64>,
) -> Option<u64> {
    let selection_id = ui.make_persistent_id("hierarchy-selection");
    let previous = ui
        .ctx()
        .data(|data| data.get_temp::<Option<u64>>(selection_id))
        .flatten();
    if previous != selected {
        let parents = items
            .iter()
            .map(|item| (item.id, item.parent))
            .collect::<std::collections::BTreeMap<_, _>>();
        let mut ancestor = selected.and_then(|id| parents.get(&id).copied().flatten());
        let mut seen = std::collections::BTreeSet::new();
        while let Some(id) = ancestor {
            if !seen.insert(id) {
                break;
            }
            let open_id = ui.make_persistent_id(("hierarchy-open", id));
            ui.ctx()
                .data_mut(|data| data.insert_persisted(open_id, true));
            ancestor = parents.get(&id).copied().flatten();
        }
        ui.ctx()
            .data_mut(|data| data.insert_temp(selection_id, selected));
    }
    let mut stack = children
        .get(&None)
        .into_iter()
        .flatten()
        .rev()
        .map(|&index| (index, 0_usize))
        .collect::<Vec<_>>();
    let mut visited = std::collections::BTreeSet::new();
    let mut clicked = None;
    while let Some((index, depth)) = stack.pop() {
        let item = &items[index];
        if !visited.insert(item.id) {
            continue;
        }
        let has_children = children.contains_key(&Some(item.id));
        let open_id = ui.make_persistent_id(("hierarchy-open", item.id));
        let mut open = ui
            .ctx()
            .data_mut(|data| data.get_persisted::<bool>(open_id))
            .unwrap_or(true);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            // Limit visual indentation only; deeply nested objects remain accessible.
            ui.add_space((depth.min(10) * 12) as f32);
            let (rect, toggle) = ui.allocate_exact_size(egui::vec2(16., 28.), egui::Sense::click());
            if has_children {
                let center = rect.center();
                let points = if open {
                    [
                        egui::vec2(-4., -2.),
                        egui::vec2(4., -2.),
                        egui::vec2(0., 3.),
                    ]
                } else {
                    [
                        egui::vec2(-2., -4.),
                        egui::vec2(-2., 4.),
                        egui::vec2(3., 0.),
                    ]
                };
                ui.painter().add(egui::Shape::convex_polygon(
                    points.map(|point| center + point).to_vec(),
                    ui.visuals().text_color(),
                    egui::Stroke::NONE,
                ));
                if toggle.clicked() {
                    open = !open;
                    ui.ctx()
                        .data_mut(|data| data.insert_persisted(open_id, open));
                }
            }
            if hierarchy_row(ui, item.id, selected == Some(item.id), item.name.clone()).clicked() {
                clicked = Some(item.id);
            }
        });
        if open && let Some(indices) = children.get(&Some(item.id)) {
            stack.extend(indices.iter().rev().map(|&index| (index, depth + 1)));
        }
    }
    clicked
}
impl TabViewer for Viewer<'_> {
    type Tab = String;
    fn id(&mut self, tab: &mut String) -> egui::Id {
        egui::Id::new(tab.as_str())
    }
    fn title(&mut self, tab: &mut String) -> egui::WidgetText {
        tab.as_str().into()
    }
    fn context_menu(&mut self, ui: &mut egui::Ui, tab: &mut String, _: egui_dock::NodePath) {
        if self.allowed_in_windows(tab) {
            if ui.button("Abrir em janela separada").clicked() {
                self.0.detached_panels.push(tab.clone());
                ui.close();
            }
        } else {
            ui.weak("Scene e Game permanecem na área de renderização principal.");
        }
    }
    fn is_closeable(&self, _: &String) -> bool {
        false
    }
    fn allowed_in_windows(&self, tab: &mut String) -> bool {
        tab != "Scene" && tab != "Game"
    }
    fn clear_background(&self, tab: &String) -> bool {
        tab != "Scene" && tab != "Game"
    }
    fn scroll_bars(&self, _: &String) -> [bool; 2] {
        [false, false]
    }
    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut String) {
        let state = &mut *self.0;
        match tab.as_str() {
            "Scene" | "Game" => {
                state.game_view = tab == "Game";
                let rect = ui.available_rect_before_wrap();
                state.viewport = rect;
                state.viewport_layer = ui.layer_id();
                if !state.game_view
                    && ui.input(|input| input.pointer.any_released())
                    && let Some(cursor) = ui.ctx().pointer_interact_pos()
                    && rect.contains(cursor)
                    && let Some(asset) =
                        egui::DragAndDrop::take_payload::<crate::asset_browser::AssetDrop>(ui.ctx())
                {
                    state.pending_asset_drop = Some((
                        asset.0.clone(),
                        bevy::prelude::Vec2::new(cursor.x, cursor.y),
                    ));
                }
                let p = ui.painter();
                let texture = if state.game_view && state.preview.is_some() {
                    state.game_texture
                } else {
                    state.viewport_texture
                };
                if let Some(texture) = texture {
                    p.image(
                        texture,
                        rect,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                        Color32::WHITE,
                    );
                }
                if state.game_view
                    && let Some(preview) = &state.preview
                {
                    p.text(
                        rect.left_top() + egui::vec2(15., 38.),
                        egui::Align2::LEFT_TOP,
                        preview.error.clone().unwrap_or_else(|| {
                            format!(
                                "Game {:?} · {} quadros recebidos · editor {}",
                                preview.backend, preview.delivered, state.editor_backend
                            )
                        }),
                        egui::FontId::proportional(12.),
                        Color32::WHITE,
                    );
                }
                if !state.game_view
                    && let Some(texture) = state.viewport_overlay_texture
                {
                    p.image(
                        texture,
                        rect,
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                        Color32::from_white_alpha(76),
                    );
                }
                p.text(
                    rect.left_top() + egui::vec2(15., 15.),
                    egui::Align2::LEFT_TOP,
                    if state.game_view {
                        "JOGO / CÂMERA ATIVA"
                    } else {
                        "CENA / PERSPECTIVA"
                    },
                    egui::FontId::proportional(11.),
                    Color32::WHITE,
                );
                let hint = if state.terrain_tool {
                    "ESCULTURA · clique no terreno · Shift para rebaixar"
                } else if state.game_view {
                    "WASD mover · Espaço pular · V câmera · E interagir"
                } else {
                    "Botão direito: orbitar · Roda: zoom · F: focar"
                };
                p.text(
                    rect.left_bottom() + egui::vec2(15., -12.),
                    egui::Align2::LEFT_BOTTOM,
                    hint,
                    egui::FontId::proportional(11.),
                    Color32::WHITE,
                );
            }
            "Hierarquia" => {
                ui.horizontal(|ui| {
                    ui.strong("Cena");
                    ui.menu_button("+ Criar", |ui| {
                        ui.weak("Para NPCs, prefira uma base Living ou um prefab.");
                        if ui.button("Living / NPC").clicked() {
                            state.checkpoint();
                            let object = tdark_core::scene::SceneEntity::living();
                            state.selected = Some(object.id);
                            state.active_scene_mut().entities.push(object);
                            state.inspector_tab = 0;
                            state.sequence += 1;
                            state.send_edit();
                            ui.close();
                        }
                        ui.menu_button("Primitiva", |ui| {
                            for k in tdark_core::scene::Primitive::ALL {
                                if ui.button(k.label()).clicked() {
                                    ui::add_primitive(state, k);
                                    ui.close();
                                }
                            }
                        });
                    });
                });
                ui.separator();
                if ui
                    .selectable_label(state.inspector_tab == 1, "Terrain")
                    .clicked()
                {
                    state.inspector_tab = 1;
                    state.selected = None;
                }
                if ui
                    .selectable_label(state.inspector_tab == 2, "Environment")
                    .clicked()
                {
                    state.inspector_tab = 2;
                    state.selected = None;
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    // Copy only row metadata, not every component and class property each frame.
                    let items = state
                        .active_scene()
                        .entities
                        .iter()
                        .map(|entity| HierarchyItem {
                            id: entity.id,
                            name: entity.name.clone(),
                            parent: entity.parent,
                        })
                        .collect::<Vec<_>>();
                    let ids = items
                        .iter()
                        .map(|item| item.id)
                        .collect::<std::collections::BTreeSet<_>>();
                    let mut children = std::collections::BTreeMap::<Option<u64>, Vec<usize>>::new();
                    for (index, item) in items.iter().enumerate() {
                        let parent = item.parent.filter(|parent| ids.contains(parent));
                        children.entry(parent).or_default().push(index);
                    }
                    let clicked = hierarchy_branch(ui, &items, &children, state.selected);
                    if let Some(id) = clicked {
                        state.selected = Some(id);
                        state.inspector_tab = 0;
                    }
                });
                ui.separator();
                ui.weak("Arraste abas para reorganizar painéis");
            }
            "Inspetor" => {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if state.inspector_tab == 1 {
                        ui::terrain_inspector(state, ui);
                    } else if state.inspector_tab == 2 {
                        ui::environment_controls(state, ui);
                    } else {
                        ui::entity_inspector(state, ui);
                    }
                });
            }
            "Biblioteca" => crate::asset_browser::show(state, ui),
            "Console" => {
                egui::ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for log in &state.logs {
                            ui.monospace(format!("› {log}"));
                        }
                    });
            }
            _ => {
                ui.label("Índice local · origem e licença verificáveis");
                if ui.button("Recarregar índice local").clicked() {
                    match tdark_core::io::read(&state.project_dir.join("assets-index.json")) {
                        Ok(index) => state.asset_index = index,
                        Err(e) => state.log(e.to_string()),
                    }
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for entry in &state.asset_index.entries {
                        ui.horizontal(|ui| {
                            ui.hyperlink_to(&entry.name, &entry.source);
                            ui.hyperlink_to(&entry.license, &entry.license_url);
                            ui.weak(if entry.bundled {
                                "Incluído"
                            } else {
                                "Externo"
                            });
                        });
                    }
                });
                ui.weak("Confira a licença da edição gratuita antes de importar.");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hierarchy_click_remains_selectable_while_drag_payload_is_supported() {
        let context = egui::Context::default();
        let mut clicked = false;
        let mut center = egui::Pos2::ZERO;
        let mut frame = |events| {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(400., 300.),
                )),
                events,
                ..Default::default()
            };
            let mut output = context.run_ui(input, |ui| {
                let response = hierarchy_row(ui, 42, false, "Object 42".into());
                center = response.rect.center();
                clicked |= response.clicked();
            });
            // Input-only harness: no painter consumes these texture updates.
            output.textures_delta.clear();
            center
        };
        let point = frame(vec![]);
        frame(vec![
            egui::Event::PointerMoved(point),
            egui::Event::PointerButton {
                pos: point,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
        ]);
        frame(vec![egui::Event::PointerButton {
            pos: point,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        }]);
        assert!(clicked, "a hierarchy click was swallowed by drag handling");
    }
}
