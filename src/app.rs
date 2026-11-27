use crate::model::{clamp, clean_text, Board, SaveFile, ViewData, PALETTE};
use crate::theme::{self, alpha, font, hex, mix, scale_alpha, Colors, Icon};
use eframe::egui::{
    self, Align2, Color32, Id, Key, Margin, Modifiers, Order, PointerButton, Pos2, Rect, Rounding,
    Sense, Stroke, TextEdit, TextureHandle, TextureOptions, Ui, Vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const H_GAP: f32 = 64.0;
const V_GAP: f32 = 22.0;
const BRANCH_GAP: f32 = 34.0;
const HEADER_H: f32 = 64.0;
const NEW_W: f32 = 190.0;
const NEW_H: f32 = 58.0;
const SEARCH_ID: &str = "mindle-search";

#[derive(Clone, Copy, Debug)]
struct View {
    pan: Vec2,
    zoom: f32,
}

#[derive(Clone, Debug)]
struct EditState {
    id: String,
    buffer: String,
    original: String,
    is_new: bool,
    focus_requested: bool,
}

#[derive(Clone, Debug)]
enum Drag {
    None,
    Pan { moved: bool },
    Node { id: String, moved: bool },
}

#[derive(Clone, Debug)]
enum ModalKind {
    Clear,
    Starter,
    Help,
}

#[derive(Clone, Debug)]
struct ModalState {
    kind: ModalKind,
}

#[derive(Clone, Debug)]
struct Toast {
    text: String,
    created: Instant,
    duration: Duration,
}

#[derive(Clone, Debug)]
struct ContextMenuState {
    id: String,
    pos: Pos2,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Settings {
    #[serde(default)]
    dark: Option<bool>,
    #[serde(default)]
    seen_hint: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: None,
            seen_hint: false,
        }
    }
}

#[derive(Clone, Debug)]
struct DockClick {
    child: bool,
    sibling: bool,
    rename: bool,
    color: bool,
    delete: bool,
}

impl Default for DockClick {
    fn default() -> Self {
        Self {
            child: false,
            sibling: false,
            rename: false,
            color: false,
            delete: false,
        }
    }
}

#[derive(Default)]
struct HitTest {
    body: Option<String>,
    checkbox: Option<String>,
    add: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct TopbarClick {
    undo: bool,
    redo: bool,
    tidy: bool,
    theme: bool,
    menu: bool,
}

pub struct MindleApp {
    board: Board,
    history: Vec<Board>,
    future: Vec<Board>,
    selected: Option<String>,
    editing: Option<EditState>,
    view: View,
    startup_view: Option<ViewData>,
    fit_pending: bool,
    needs_initial_layout: bool,
    sizes: HashMap<String, Vec2>,
    canvas_rect: Rect,
    hovered_node: Option<String>,
    search: String,
    search_focused: bool,
    focus_search: bool,
    surrender_search: bool,
    search_hits: Vec<String>,
    last_search: String,
    theme_dark: bool,
    theme_ready: bool,
    menu_open: bool,
    menu_btn_rect: Rect,
    menu_rect: Rect,
    color_open: bool,
    color_btn_rect: Rect,
    color_popup_rect: Rect,
    context_menu: Option<ContextMenuState>,
    context_menu_rect: Rect,
    dock_rect: Rect,
    zoom_rect: Rect,
    progress_rect: Rect,
    modal: Option<ModalState>,
    toast: Option<Toast>,
    drag: Drag,
    press_origin: Pos2,
    pointer_pressed_in_canvas: bool,
    brand: TextureHandle,
    seen_hint: bool,
    view_dirty: bool,
    view_saved_at: Instant,
    edit_rect: Rect,
    started: bool,
    reveal_id: Option<String>,
}

impl MindleApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        theme::setup_fonts(&cc.egui_ctx);
        let settings = load_settings();
        let dark = settings
            .dark
            .unwrap_or_else(|| cc.egui_ctx.style().visuals.dark_mode);
        let colors = if dark { Colors::dark() } else { Colors::light() };
        apply_visuals(&cc.egui_ctx, &colors, dark);

        let brand = load_brand_texture(&cc.egui_ctx);
        let loaded = load_board_from_disk();
        let mut toast = None;
        let mut startup_error = None;
        let mut board = Board::seed();
        let mut startup_view = None;
        let mut needs_initial_layout = true;

        match loaded {
            Ok(Some((saved, view, all_at_origin))) => {
                board = saved;
                startup_view = view;
                needs_initial_layout = all_at_origin;
            }
            Ok(None) => {}
            Err(err) => {
                startup_error = Some(err);
            }
        }

        let mut app = Self {
            board,
            history: Vec::new(),
            future: Vec::new(),
            selected: None,
            editing: None,
            view: View {
                pan: Vec2::ZERO,
                zoom: 1.0,
            },
            startup_view,
            fit_pending: true,
            needs_initial_layout,
            sizes: HashMap::new(),
            canvas_rect: Rect::NOTHING,
            hovered_node: None,
            search: String::new(),
            search_focused: false,
            focus_search: false,
            surrender_search: false,
            search_hits: Vec::new(),
            last_search: String::new(),
            theme_dark: dark,
            theme_ready: true,
            menu_open: false,
            menu_btn_rect: Rect::NOTHING,
            menu_rect: Rect::NOTHING,
            color_open: false,
            color_btn_rect: Rect::NOTHING,
            color_popup_rect: Rect::NOTHING,
            context_menu: None,
            context_menu_rect: Rect::NOTHING,
            dock_rect: Rect::NOTHING,
            zoom_rect: Rect::NOTHING,
            progress_rect: Rect::NOTHING,
            modal: None,
            toast: None,
            drag: Drag::None,
            press_origin: Pos2::ZERO,
            pointer_pressed_in_canvas: false,
            brand,
            seen_hint: settings.seen_hint,
            view_dirty: false,
            view_saved_at: Instant::now(),
            edit_rect: Rect::NOTHING,
            started: false,
            reveal_id: None,
        };

        if let Some(err) = startup_error {
            toast = Some(Toast {
                text: format!("Couldn't load the saved board: {err}"),
                created: Instant::now(),
                duration: Duration::from_secs(7),
            });
        } else if !app.seen_hint {
            toast = Some(Toast {
                text: "Right-click a card for actions. Tab adds a subtask. ? shows all shortcuts."
                    .into(),
                created: Instant::now(),
                duration: Duration::from_secs(8),
            });
            app.seen_hint = true;
            app.save_settings();
        }
        app.toast = toast;

        app
    }

    fn colors(&self) -> Colors {
        if self.theme_dark {
            Colors::dark()
        } else {
            Colors::light()
        }
    }

    fn ensure_theme(&mut self, ctx: &egui::Context, colors: &Colors) {
        if !self.theme_ready {
            apply_visuals(ctx, colors, self.theme_dark);
            self.theme_ready = true;
        }
    }

    fn view_data(&self) -> ViewData {
        ViewData {
            x: self.view.pan.x,
            y: self.view.pan.y,
            scale: self.view.zoom,
        }
    }

    fn save_board(&mut self) {
        let result = self.board.to_json(Some(self.view_data()));
        match result {
            Ok(json) => {
                let path = board_path();
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Err(err) = std::fs::write(&path, json) {
                    self.toast(format!("Could not save the board: {err}"));
                } else {
                    self.view_saved_at = Instant::now();
                    self.view_dirty = false;
                }
            }
            Err(err) => self.toast(format!("Could not serialize the board: {err}")),
        }
    }

    fn save_settings(&self) {
        let settings = Settings {
            dark: Some(self.theme_dark),
            seen_hint: self.seen_hint,
        };
        if let Ok(json) = serde_json::to_string_pretty(&settings) {
            let path = settings_path();
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, json);
        }
    }

    fn toast(&mut self, text: impl Into<String>) {
        self.toast_with_duration(text, Duration::from_secs(3));
    }

    fn toast_with_duration(&mut self, text: impl Into<String>, duration: Duration) {
        self.toast = Some(Toast {
            text: text.into(),
            created: Instant::now(),
            duration,
        });
    }

    fn record_history(&mut self) {
        self.history.push(self.board.clone());
        if self.history.len() > 80 {
            self.history.remove(0);
        }
        self.future.clear();
    }

    fn undo(&mut self) {
        if self.history.is_empty() {
            return;
        }
        self.commit_edit(false);
        let previous = self.history.pop().unwrap();
        self.future.push(self.board.clone());
        self.board = previous;
        if let Some(id) = &self.selected {
            if !self.board.nodes.contains_key(id) {
                self.selected = None;
            }
        }
        self.editing = None;
        self.save_board();
    }

    fn redo(&mut self) {
        if self.future.is_empty() {
            return;
        }
        self.commit_edit(false);
        let next = self.future.pop().unwrap();
        self.history.push(self.board.clone());
        self.board = next;
        if let Some(id) = &self.selected {
            if !self.board.nodes.contains_key(id) {
                self.selected = None;
            }
        }
        self.editing = None;
        self.save_board();
    }

    fn refresh_search(&mut self) {
        if self.search == self.last_search {
            return;
        }
        self.last_search = self.search.clone();
        let query = self.search.trim().to_lowercase();
        self.search_hits = if query.is_empty() {
            Vec::new()
        } else {
            let mut hits: Vec<String> = self
                .board
                .nodes
                .values()
                .filter(|node| node.text.to_lowercase().contains(&query))
                .map(|node| node.id.clone())
                .collect();
            hits.sort_by(|a, b| {
                let ta = self
                    .board
                    .node(a)
                    .map(|n| n.text.to_lowercase())
                    .unwrap_or_default();
                let tb = self
                    .board
                    .node(b)
                    .map(|n| n.text.to_lowercase())
                    .unwrap_or_default();
                ta.cmp(&tb)
            });
            hits
        };
    }

    fn is_hit(&self, id: &str) -> bool {
        !self.search.trim().is_empty() && self.search_hits.iter().any(|h| h == id)
    }

    fn jump_to_next_hit(&mut self) {
        if self.search_hits.is_empty() {
            return;
        }
        let current = self
            .selected
            .as_ref()
            .and_then(|id| self.search_hits.iter().position(|h| h == id));
        let next = current.map(|i| (i + 1) % self.search_hits.len()).unwrap_or(0);
        let id = self.search_hits[next].clone();
        self.selected = Some(id.clone());
        self.center_node(&id, None, None);
    }

    fn clear_search(&mut self, blur: bool, ctx: &egui::Context) {
        self.search.clear();
        self.search_hits.clear();
        self.search_focused = false;
        if blur {
            self.surrender_search = true;
            ctx.memory_mut(|m| m.surrender_focus(Id::new(SEARCH_ID)));
        }
    }

    fn find_root_color(&self) -> &'static str {
        let kids = self.board.children_ids(&self.board.root_id);
        let used: Vec<&str> = kids
            .iter()
            .filter_map(|id| self.board.node(id).and_then(|n| n.color.as_deref()))
            .collect();
        for swatch in PALETTE.iter() {
            if !used.contains(&swatch.hex) {
                return swatch.hex;
            }
        }
        PALETTE[kids.len() % PALETTE.len()].hex
    }

    fn add_node(&mut self, parent_id: &str, anchor: Option<&str>, at: Option<Pos2>) {
        if self.editing.is_some() {
            self.commit_edit(false);
        }
        let Some(parent) = self.board.node(parent_id) else {
            return;
        };
        let parent_pos = Pos2::new(parent.x, parent.y);
        let parent_size = self
            .sizes
            .get(parent_id)
            .copied()
            .unwrap_or(Vec2::new(NEW_W, NEW_H));
        let spot = if let Some(at) = at {
            Pos2::new(at.x - NEW_W * 0.5, at.y - NEW_H * 0.5)
        } else {
            self.find_spot(parent_id, anchor, parent_pos, parent_size)
        };
        let color = if parent_id == self.board.root_id {
            Some(self.find_root_color().to_string())
        } else {
            None
        };
        self.record_history();
        let Some(id) = self
            .board
            .create_node(parent_id, "New task", color.as_deref(), spot.x, spot.y)
        else {
            return;
        };
        self.selected = Some(id.clone());
        self.editing = Some(EditState {
            id: id.clone(),
            buffer: String::new(),
            original: "New task".into(),
            is_new: true,
            focus_requested: true,
        });
        self.focus_search = false;
        self.save_board();
        self.reveal_id = Some(id);
    }

    fn add_child_of_selected(&mut self) {
        let parent = self
            .selected
            .clone()
            .unwrap_or_else(|| self.board.root_id.clone());
        self.add_node(&parent, None, None);
    }

    fn add_sibling_of_selected(&mut self) {
        let selected = self.selected.clone();
        let Some(id) = selected else {
            self.add_child_of_selected();
            return;
        };
        if id == self.board.root_id {
            self.add_node(&id, None, None);
            return;
        }
        if let Some(parent) = self.board.node(&id).and_then(|n| n.parent_id.clone()) {
            self.add_node(&parent, Some(&id), None);
        } else {
            self.add_child_of_selected();
        }
    }

    fn delete_selected(&mut self) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        if id == self.board.root_id {
            return;
        }
        self.record_history();
        let parent = self.board.delete_subtree(&id);
        self.selected = parent;
        self.editing = None;
        self.save_board();
        self.toast("Task deleted");
    }

    fn toggle_selected_done(&mut self) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        if id == self.board.root_id {
            return;
        }
        let was_complete = self.board.is_complete();
        self.record_history();
        self.board.toggle_done(&id);
        let now_complete = self.board.is_complete();
        self.save_board();
        if !was_complete && now_complete {
            self.toast_with_duration(
                "Every task is done. Beautiful work.",
                Duration::from_secs(5),
            );
        }
    }

    fn start_edit(&mut self, id: &str) {
        let Some(existing_text) = self.board.node(id).map(|node| node.text.clone()) else {
            return;
        };
        if self.editing.as_ref().is_some_and(|e| e.id == id) {
            return;
        }
        if self.editing.is_some() {
            self.commit_edit(false);
        }
        self.selected = Some(id.to_string());
        if self.view.zoom < 0.55 {
            self.center_node(id, None, Some(0.85));
        }
        self.editing = Some(EditState {
            id: id.to_string(),
            buffer: existing_text.clone(),
            original: existing_text,
            is_new: false,
            focus_requested: true,
        });
        self.focus_search = false;
    }

    fn commit_edit(&mut self, add_child: bool) {
        let Some(edit) = self.editing.take() else {
            return;
        };
        let text = clean_text(&edit.buffer);
        let fallback = if edit.is_new {
            "New task".to_string()
        } else {
            edit.original.clone()
        };
        let text = if edit.buffer.trim().is_empty() {
            fallback
        } else {
            text
        };
        if text != edit.original {
            self.record_history();
            self.board.rename(&edit.id, &text);
            self.save_board();
        }
        self.selected = Some(edit.id.clone());
        if add_child {
            self.add_node(&edit.id, None, None);
        }
    }

    fn cancel_edit(&mut self) {
        self.editing = None;
    }

    fn handle_edit_keys(&mut self, ctx: &egui::Context) {
        if self.editing.is_none() {
            return;
        }
        let enter = ctx.input(|i| i.key_pressed(Key::Enter));
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        let tab = ctx.input(|i| i.key_pressed(Key::Tab) && !i.modifiers.shift);
        if enter {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            self.commit_edit(false);
        } else if escape {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            self.cancel_edit();
        } else if tab {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
            let id = self.editing.as_ref().map(|e| e.id.clone()).unwrap_or_default();
            self.commit_edit(false);
            if !id.is_empty() {
                self.add_node(&id, None, None);
            }
        }
    }

    fn handle_global_keys(&mut self, ctx: &egui::Context) {
        if self.modal.is_some() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                self.modal = None;
            }
            return;
        }

        if self.editing.is_some() {
            self.handle_edit_keys(ctx);
            return;
        }

        if self.search_focused {
            if ctx.input(|i| i.key_pressed(Key::Enter)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
                self.focus_search = true;
                self.jump_to_next_hit();
            }
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                self.clear_search(true, ctx);
            }
            return;
        }

        if ctx.wants_keyboard_input() {
            return;
        }

        let command = ctx.input(|i| i.modifiers.command);
        if command {
            let redo = ctx.input(|i| i.key_pressed(Key::Z) && i.modifiers.shift)
                || ctx.input(|i| i.key_pressed(Key::Y));
            if redo {
                ctx.input_mut(|i| {
                    i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
                    i.consume_key(Modifiers::COMMAND, Key::Y);
                });
                self.redo();
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::Z)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z));
                self.undo();
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::K)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K));
                self.focus_search = true;
                return;
            }
            return;
        }

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            if self.menu_open {
                self.menu_open = false;
            } else if self.color_open {
                self.color_open = false;
            } else if self.context_menu.is_some() {
                self.context_menu = None;
            } else if !self.search.is_empty() {
                self.clear_search(false, ctx);
            } else {
                self.selected = None;
            }
            return;
        }

        if ctx.input(|i| i.key_pressed(Key::Questionmark)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Questionmark));
            self.modal = Some(ModalState {
                kind: ModalKind::Help,
            });
            return;
        }

        if ctx.input(|i| i.key_pressed(Key::Tab) && !i.modifiers.shift) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
            self.add_child_of_selected();
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Enter)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            self.add_sibling_of_selected();
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)) {
            ctx.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::Delete);
                i.consume_key(Modifiers::NONE, Key::Backspace);
            });
            self.delete_selected();
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Space)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Space));
            self.toggle_selected_done();
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::F2)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F2));
            if let Some(id) = self.selected.clone() {
                self.start_edit(&id);
            }
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::L)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::L));
            self.tidy_board();
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::F)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F));
            self.fit_view();
            return;
        }
        for (key, dir) in [
            (Key::ArrowLeft, -1.0),
            (Key::ArrowRight, 1.0),
            (Key::ArrowUp, -2.0),
            (Key::ArrowDown, 2.0),
        ] {
            if ctx.input(|i| i.key_pressed(key)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
                self.navigate(dir);
                return;
            }
        }
    }

    fn navigate(&mut self, direction: f32) {
        let from_id = self
            .selected
            .clone()
            .unwrap_or_else(|| self.board.root_id.clone());
        let Some(from) = self.board.node(&from_id) else {
            return;
        };
        let from_size = self.size_of(&from_id);
        let fcx = from.x + from_size.x * 0.5;
        let fcy = from.y + from_size.y * 0.5;
        let mut best: Option<(String, f32)> = None;
        for (id, node) in &self.board.nodes {
            if id == &from_id {
                continue;
            }
            let size = self.size_of(id);
            let cx = node.x + size.x * 0.5;
            let cy = node.y + size.y * 0.5;
            let dx = cx - fcx;
            let dy = cy - fcy;
            let (primary, secondary) = if direction == 1.0 {
                (dx, dy.abs())
            } else if direction == -1.0 {
                (-dx, dy.abs())
            } else if direction == 2.0 {
                (dy, dx.abs())
            } else {
                (-dy, dx.abs())
            };
            if primary <= 8.0 {
                continue;
            }
            let score = primary + secondary * 2.1;
            if best.as_ref().map(|(_, s)| score < *s).unwrap_or(true) {
                best = Some((id.clone(), score));
            }
        }
        if let Some((id, _)) = best {
            self.selected = Some(id.clone());
            self.reveal_node(&id);
        }
    }

    fn popup_rects_contain(&self, pos: Pos2) -> bool {
        self.menu_rect.contains(pos)
            || self.color_popup_rect.contains(pos)
            || self.context_menu_rect.contains(pos)
            || self.dock_rect.contains(pos)
            || self.zoom_rect.contains(pos)
    }

    fn handle_canvas_input(&mut self, ctx: &egui::Context) {
        if self.modal.is_some() {
            return;
        }
        let pointer = ctx.input(|i| i.pointer.interact_pos());
        let Some(pointer) = pointer else {
            return;
        };
        let over_overlay = self.popup_rects_contain(pointer);
        let over_canvas = self.canvas_rect.contains(pointer) && !over_overlay;

        if over_canvas {
            ctx.set_cursor_icon(egui::CursorIcon::Grab);
        }

        let wheel = ctx.input(|i| i.raw_scroll_delta.y);
        let pinch = ctx.input(|i| i.zoom_delta());
        if over_overlay {
            return;
        }

        if over_canvas && wheel.abs() > 0.0 {
            let factor = (wheel * 0.0016).exp();
            self.zoom_around(pointer, factor);
        }
        if over_canvas && (pinch - 1.0).abs() > 0.001 {
            self.zoom_around(pointer, pinch);
        }

        let pressed = ctx.input(|i| i.pointer.primary_pressed());
        let released = ctx.input(|i| i.pointer.primary_released());
        let delta = ctx.input(|i| i.pointer.delta());

        if pressed && over_canvas {
            if self.search_focused {
                ctx.memory_mut(|m| m.surrender_focus(Id::new(SEARCH_ID)));
                self.search_focused = false;
            }
            if self.editing.is_some() {
                if self.edit_rect.contains(pointer) {
                    return;
                }
                self.commit_edit(false);
            }
            let double = ctx.input(|i| i.pointer.button_double_clicked(PointerButton::Primary));
            self.pointer_pressed_in_canvas = true;
            self.press_origin = pointer;
            let hit = self.hit_test(pointer);
            if double {
                if let Some(id) = hit.body.clone() {
                    self.start_edit(&id);
                    self.drag = Drag::None;
                    return;
                }
                if hit.body.is_none() && hit.checkbox.is_none() && hit.add.is_none() {
                    let world = self.screen_to_world(pointer);
                    self.add_node(&self.board.root_id.clone(), None, Some(world));
                    self.drag = Drag::None;
                    return;
                }
            }
            if let Some(id) = hit.checkbox {
                self.selected = Some(id.clone());
                self.toggle_done(&id);
                self.drag = Drag::None;
                return;
            }
            if let Some(id) = hit.add {
                self.selected = Some(id.clone());
                self.add_node(&id, None, None);
                self.drag = Drag::None;
                return;
            }
            if let Some(id) = hit.body.clone() {
                self.selected = Some(id.clone());
                if id != self.board.root_id {
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                    self.drag = Drag::Node { id, moved: false };
                } else {
                    self.drag = Drag::None;
                }
            } else {
                self.drag = Drag::Pan { moved: false };
            }
        }

        if ctx.input(|i| i.pointer.primary_down()) && !pressed {
            let drag_distance = ctx
                .input(|i| i.pointer.interact_pos())
                .map(|pos| (pos - self.press_origin).length())
                .unwrap_or(0.0);
            if drag_distance > 4.0 {
                match &mut self.drag {
                    Drag::Pan { moved } => {
                        *moved = true;
                        if delta.length() > 0.0 {
                            self.view.pan += delta;
                            self.mark_view_dirty();
                        }
                    }
                    Drag::Node { id, moved } => {
                        let id = id.clone();
                        if !*moved {
                            *moved = true;
                            self.record_history();
                        }
                        let dx = delta.x / self.view.zoom;
                        let dy = delta.y / self.view.zoom;
                        self.board.move_subtree(&id, dx, dy);
                        self.mark_view_dirty();
                    }
                    Drag::None => {}
                }
            }
        }

        if released {
            if let Drag::Node { id, moved } = self.drag.clone() {
                if moved {
                    self.save_board();
                } else {
                    self.selected = Some(id);
                }
            } else if let Drag::Pan { moved } = self.drag {
                if !moved && self.pointer_pressed_in_canvas {
                    let over_any = self.hit_test(pointer).body.is_some();
                    if !over_any {
                        self.selected = None;
                    }
                }
                if moved {
                    self.save_board();
                }
            }
            self.drag = Drag::None;
            self.pointer_pressed_in_canvas = false;
        }

        if over_canvas {
            match self.drag {
                Drag::Node { .. } => ctx.set_cursor_icon(egui::CursorIcon::Grabbing),
                Drag::Pan { .. } => ctx.set_cursor_icon(egui::CursorIcon::Grabbing),
                Drag::None => {}
            }
            if let Some(id) = self.hovered_node.clone() {
                if self.hit_add_rect(&id).contains(pointer) {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
        }
    }

    fn hit_test(&self, pointer: Pos2) -> HitTest {
        let mut hit = HitTest::default();
        let ids = self.draw_order();
        for id in ids.iter().rev() {
            let Some(rect) = self.screen_rect(id) else {
                continue;
            };
            if !rect.expand(2.0).contains(pointer) {
                continue;
            }
            if id != &self.board.root_id {
                let cb = self.checkbox_rect(id, rect);
                if cb.expand(6.0).contains(pointer) {
                    hit.checkbox = Some(id.clone());
                    hit.body = Some(id.clone());
                    return hit;
                }
            }
            if self.hovered_node.as_deref() == Some(id) || self.selected.as_deref() == Some(id) {
                let add = self.add_button_rect(id, rect);
                if add.contains(pointer) {
                    hit.add = Some(id.clone());
                    hit.body = Some(id.clone());
                    return hit;
                }
            }
            hit.body = Some(id.clone());
            return hit;
        }
        hit
    }

    fn toggle_done(&mut self, id: &str) {
        let was_complete = self.board.is_complete();
        self.record_history();
        self.board.toggle_done(id);
        let complete = self.board.is_complete();
        self.save_board();
        if !was_complete && complete {
            self.toast_with_duration(
                "Every task is done. Beautiful work.",
                Duration::from_secs(5),
            );
        }
    }

    fn mark_view_dirty(&mut self) {
        self.view_dirty = true;
        self.view_saved_at = Instant::now();
    }

    fn zoom_around(&mut self, screen: Pos2, factor: f32) {
        let Some(world) = self.screen_to_world_opt(screen) else {
            return;
        };
        let new_zoom = clamp(self.view.zoom * factor, 0.2, 2.6);
        if (new_zoom - self.view.zoom).abs() < 0.0001 {
            return;
        }
        self.view.zoom = new_zoom;
        self.view.pan = (screen - self.canvas_rect.min) - world.to_vec2() * new_zoom;
        self.mark_view_dirty();
    }

    fn screen_to_world(&self, screen: Pos2) -> Pos2 {
        let p = (screen - self.canvas_rect.min - self.view.pan) / self.view.zoom;
        Pos2::new(p.x, p.y)
    }

    fn screen_to_world_opt(&self, screen: Pos2) -> Option<Pos2> {
        if self.canvas_rect.is_negative() {
            None
        } else {
            Some(self.screen_to_world(screen))
        }
    }

    fn screen_rect_for(&self, node_pos: Pos2, size: Vec2) -> Rect {
        Rect::from_min_size(
            self.canvas_rect.min + self.view.pan + node_pos.to_vec2() * self.view.zoom,
            size * self.view.zoom,
        )
    }

    fn screen_rect(&self, id: &str) -> Option<Rect> {
        let node = self.board.node(id)?;
        let size = self.size_of(id);
        Some(self.screen_rect_for(Pos2::new(node.x, node.y), size))
    }

    fn size_of(&self, id: &str) -> Vec2 {
        self.sizes.get(id).copied().unwrap_or(Vec2::new(NEW_W, NEW_H))
    }

    fn draw_order(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.board.nodes.keys().cloned().collect();
        ids.sort_by_key(|id| {
            let depth = self.board.depth(id) as i64;
            let selected = if self.selected.as_deref() == Some(id) { 1 } else { 0 };
            (selected, depth, id.clone())
        });
        ids
    }

    fn checkbox_rect(&self, _id: &str, card: Rect) -> Rect {
        let zoom = self.view.zoom;
        let size = 18.0 * zoom;
        Rect::from_min_size(
            Pos2::new(card.left() + 14.0 * zoom, card.top() + 13.0 * zoom),
            Vec2::splat(size),
        )
    }

    fn add_button_rect(&self, _id: &str, card: Rect) -> Rect {
        let zoom = self.view.zoom;
        let size = 30.0 * zoom.max(0.5);
        Rect::from_center_size(
            Pos2::new(card.right() + 1.0, card.center().y),
            Vec2::splat(size),
        )
    }

    fn hit_add_rect(&self, id: &str) -> Rect {
        self.screen_rect(id)
            .map(|rect| self.add_button_rect(id, rect))
            .unwrap_or(Rect::NOTHING)
    }

    fn center_node(&mut self, id: &str, canvas: Option<Rect>, zoom: Option<f32>) {
        let canvas = canvas.unwrap_or(self.canvas_rect);
        if canvas.is_negative() {
            return;
        }
        let Some(node) = self.board.node(id) else {
            return;
        };
        let size = self.size_of(id);
        let z = zoom.map(|z| clamp(z, 0.2, 2.6)).unwrap_or(self.view.zoom);
        self.view.zoom = z;
        self.view.pan = canvas.size() * 0.5 - (Pos2::new(node.x, node.y) + size * 0.5).to_vec2() * z;
        self.mark_view_dirty();
    }

    fn reveal_node(&mut self, id: &str) {
        if self.canvas_rect.is_negative() {
            return;
        }
        let Some(rect) = self.screen_rect(id) else {
            return;
        };
        if !self.canvas_rect.contains_rect(rect) {
            self.center_node(id, None, None);
        }
    }

    fn fit_view(&mut self) {
        if self.canvas_rect.is_negative() || self.board.nodes.is_empty() {
            return;
        }
        let mut min = Pos2::new(f32::INFINITY, f32::INFINITY);
        let mut max = Pos2::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
        for (id, node) in &self.board.nodes {
            let size = self.size_of(id);
            let p = Pos2::new(node.x, node.y);
            min.x = min.x.min(p.x);
            min.y = min.y.min(p.y);
            max.x = max.x.max(p.x + size.x);
            max.y = max.y.max(p.y + size.y);
        }
        if !min.x.is_finite() || !min.y.is_finite() || max.x <= min.x || max.y <= min.y {
            return;
        }
        let bounds = Rect::from_min_max(min, max);
        let pad_x = 64.0f32.min(self.canvas_rect.width() * 0.08);
        let pad_top = 54.0;
        let pad_bottom = 112.0;
        let avail_w = (self.canvas_rect.width() - pad_x * 2.0).max(120.0);
        let avail_h = (self.canvas_rect.height() - pad_top - pad_bottom).max(120.0);
        let zoom = clamp(
            (avail_w / bounds.width()).min(avail_h / bounds.height()).min(1.08),
            0.18,
            1.08,
        );
        self.view.zoom = zoom;
        self.view.pan = Vec2::new(
            self.canvas_rect.width() * 0.5 - bounds.center().x * zoom,
            pad_top + avail_h * 0.5 - bounds.center().y * zoom,
        );
        self.mark_view_dirty();
    }

    fn ensure_root_visible(&mut self) {
        if self.canvas_rect.is_negative() {
            return;
        }
        let root_id = self.board.root_id.clone();
        let Some(rect) = self.screen_rect(&root_id) else {
            return;
        };
        if !self.canvas_rect.contains_rect(rect) {
            self.center_node(&root_id, None, Some(0.9));
        }
    }

    fn compute_sizes(&self, ctx: &egui::Context) -> HashMap<String, Vec2> {
        let mut sizes = HashMap::new();
        let stats = self.board.board_stats();
        let root_id = &self.board.root_id;
        for (id, node) in &self.board.nodes {
            let is_root = id == root_id;
            let is_done = node.done && !is_root;
            let kids = self.board.children_ids(id);
            if is_root {
                let title = layout_size(ctx, &node.text, 21.0, true, 245.0);
                let meta = self.meta_for(id, stats);
                let meta_size = layout_size(ctx, &meta, 10.5, false, 245.0);
                let width = (title.x.max(meta_size.x) + 38.0).clamp(238.0, 300.0);
                let height = 17.0 + 16.0 + 12.0 + 8.0 + title.y + 7.0 + meta_size.y + 9.0 + 3.0;
                sizes.insert(id.clone(), Vec2::new(width, height));
            } else {
                let text_color = if is_done { Color32::GRAY } else { Color32::WHITE };
                let text = layout_size(ctx, &node.text, 13.5, false, 196.0);
                let has_kids = !kids.is_empty();
                let meta = if has_kids {
                    layout_size(ctx, &self.meta_for(id, stats), 10.5, false, 196.0)
                } else {
                    Vec2::ZERO
                };
                let _ = text_color;
                let content_w = text.x.max(meta.x).clamp(56.0, 196.0);
                let height = 24.0
                    + text.y.max(18.0)
                    + if has_kids {
                        5.0 + meta.y + 7.0 + 3.0
                    } else {
                        0.0
                    };
                let width = (41.0 + content_w + 14.0).clamp(140.0, 252.0);
                sizes.insert(id.clone(), Vec2::new(width, height));
            }
        }
        sizes
    }

    fn meta_for(&self, id: &str, root_stats: (usize, usize)) -> String {
        let node = self.board.node(id);
        let kids = self.board.children_ids(id);
        if id == self.board.root_id {
            if kids.is_empty() {
                return "Empty board".into();
            }
            let branches = kids.len();
            let label = if branches == 1 {
                "1 branch".to_string()
            } else {
                format!("{branches} branches")
            };
            return format!(
                "{} \u{00B7} {}/{} done",
                label, root_stats.1, root_stats.0
            );
        }
        if kids.is_empty() {
            return String::new();
        }
        let (total, done) = self.board.leaf_stats(id);
        let _ = node;
        format!("{done}/{total} tasks done")
    }

    fn find_spot(&self, parent_id: &str, anchor: Option<&str>, parent_pos: Pos2, parent_size: Vec2) -> Pos2 {
        let root = self
            .board
            .node(&self.board.root_id)
            .map(|n| Pos2::new(n.x, n.y))
            .unwrap_or(Pos2::ZERO);
        let root_size = self.size_of(&self.board.root_id);
        let root_center = root.x + root_size.x * 0.5;
        let side = if parent_id == self.board.root_id {
            let kids = self.board.children_ids(parent_id);
            let mut right = 0;
            let mut left = 0;
            for kid in kids {
                if let Some(rect) = self.screen_rect(&kid) {
                    if rect.center().x >= self.canvas_rect.center().x {
                        right += 1;
                    } else {
                        left += 1;
                    }
                }
            }
            if right <= left { 1.0 } else { -1.0 }
        } else {
            let parent_center = parent_pos.x + parent_size.x * 0.5;
            if parent_center >= root_center { 1.0 } else { -1.0 }
        };

        let mut candidates: Vec<Pos2> = Vec::new();
        if let Some(anchor_id) = anchor {
            if let Some(anchor_node) = self.board.node(anchor_id) {
                let ar = Rect::from_min_size(
                    Pos2::new(anchor_node.x, anchor_node.y),
                    self.size_of(anchor_id),
                );
                candidates.push(Pos2::new(ar.left(), ar.bottom() + 18.0));
                candidates.push(Pos2::new(ar.left(), ar.top() - NEW_H - 18.0));
                candidates.push(Pos2::new(
                    if side > 0.0 { ar.right() + 40.0 } else { ar.left() - NEW_W - 40.0 },
                    ar.top(),
                ));
            }
        }
        let out_x = if side > 0.0 {
            parent_pos.x + parent_size.x + 68.0
        } else {
            parent_pos.x - NEW_W - 68.0
        };
        let opp_x = if side > 0.0 {
            parent_pos.x - NEW_W - 68.0
        } else {
            parent_pos.x + parent_size.x + 68.0
        };
        let mid_y = parent_pos.y + parent_size.y * 0.5 - NEW_H * 0.5;
        for offset in [0.0, 84.0, -84.0, 168.0, -168.0, 252.0, -252.0, 336.0, -336.0] {
            candidates.push(Pos2::new(out_x, mid_y + offset));
        }
        for offset in [0.0, 84.0, -84.0, 168.0, -168.0, 252.0, -252.0] {
            candidates.push(Pos2::new(opp_x, mid_y + offset));
        }
        candidates.push(Pos2::new(parent_pos.x, parent_pos.y + parent_size.y + 42.0));
        candidates.push(Pos2::new(parent_pos.x, parent_pos.y - NEW_H - 42.0));

        for pos in candidates {
            let candidate = Rect::from_min_size(pos, Vec2::new(NEW_W, NEW_H));
            let mut collides = false;
            for (id, node) in &self.board.nodes {
                let size = self.size_of(id);
                let existing = Rect::from_min_size(
                    Pos2::new(node.x, node.y),
                    Vec2::new(size.x + 32.0, size.y + 32.0),
                );
                if candidate.intersects(existing) {
                    collides = true;
                    break;
                }
            }
            if !collides {
                return pos;
            }
        }
        Pos2::new(parent_pos.x, parent_pos.y + parent_size.y + 80.0)
    }

    fn tidy_board(&mut self) {
        if self.editing.is_some() {
            self.commit_edit(false);
        }
        let positions = self.compute_tidy();
        if positions.is_empty() {
            self.fit_view();
            return;
        }
        self.record_history();
        for (id, pos) in positions {
            if let Some(node) = self.board.node_mut(&id) {
                node.x = pos.x;
                node.y = pos.y;
            }
        }
        self.save_board();
        self.fit_view();
    }

    fn compute_tidy(&self) -> HashMap<String, Pos2> {
        let root_id = self.board.root_id.clone();
        let root = match self.board.node(&root_id) {
            Some(r) => r,
            None => return HashMap::new(),
        };
        let root_size = self.size_of(&root_id);
        let root_center = Pos2::new(
            root.x + root_size.x * 0.5,
            root.y + root_size.y * 0.5,
        );
        let mut metrics: HashMap<String, (f32, f32, Vec<String>)> = HashMap::new();

        fn measure(
            board: &Board,
            sizes: &HashMap<String, Vec2>,
            id: &str,
            memo: &mut HashMap<String, (f32, f32, Vec<String>)>,
        ) -> f32 {
            if let Some((height, _, _)) = memo.get(id) {
                return *height;
            }
            let size = sizes.get(id).copied().unwrap_or(Vec2::new(NEW_W, NEW_H));
            let kids = board.children_ids(id);
            let mut child_total = 0.0;
            for kid in &kids {
                child_total += measure(board, sizes, kid, memo) + V_GAP;
            }
            if !kids.is_empty() {
                child_total -= V_GAP;
            }
            let height = size.y.max(child_total);
            memo.insert(id.to_string(), (height, size.y, kids));
            height
        }

        for child in self.board.children_ids(&root_id) {
            measure(&self.board, &self.sizes, &child, &mut metrics);
        }

        let mut out: HashMap<String, Pos2> = HashMap::new();
        fn place(
            board: &Board,
            metrics: &HashMap<String, (f32, f32, Vec<String>)>,
            sizes: &HashMap<String, Vec2>,
            out: &mut HashMap<String, Pos2>,
            id: &str,
            side: f32,
            edge_x: f32,
            center_y: f32,
        ) {
            let (_, own_h, kids) = metrics.get(id).cloned().unwrap_or((60.0, 60.0, Vec::new()));
            let size = sizes.get(id).copied().unwrap_or(Vec2::new(NEW_W, own_h));
            let x = if side > 0.0 {
                edge_x + H_GAP
            } else {
                edge_x - H_GAP - size.x
            };
            let y = center_y - size.y * 0.5;
            out.insert(id.to_string(), Pos2::new(x, y));
            if kids.is_empty() {
                return;
            }
            let mut total = 0.0;
            for kid in &kids {
                total += metrics.get(kid).map(|m| m.0).unwrap_or(own_h);
            }
            total += V_GAP * (kids.len().saturating_sub(1)) as f32;
            let mut cursor = center_y - total * 0.5;
            let child_edge = if side > 0.0 { x + size.x } else { x };
            for kid in &kids {
                let kh = metrics.get(kid).map(|m| m.0).unwrap_or(own_h);
                place(board, metrics, sizes, out, kid, side, child_edge, cursor + kh * 0.5);
                cursor += kh + V_GAP;
            }
        }

        let branches = self.board.children_ids(&root_id);
        let mut right: Vec<String> = Vec::new();
        let mut left: Vec<String> = Vec::new();
        for (i, branch) in branches.iter().enumerate() {
            if i % 2 == 0 {
                right.push(branch.clone());
            } else {
                left.push(branch.clone());
            }
        }
        for (side, list) in [(1.0f32, right), (-1.0f32, left)] {
            if list.is_empty() {
                continue;
            }
            let mut total = 0.0;
            for branch in &list {
                total += metrics.get(branch).map(|m| m.0).unwrap_or(60.0);
            }
            total += BRANCH_GAP * (list.len().saturating_sub(1)) as f32;
            let mut cursor = root_center.y - total * 0.5;
            let edge_x = if side > 0.0 {
                root.x + root_size.x
            } else {
                root.x
            };
            for branch in &list {
                let h = metrics.get(branch).map(|m| m.0).unwrap_or(60.0);
                place(
                    &self.board,
                    &metrics,
                    &self.sizes,
                    &mut out,
                    branch,
                    side,
                    edge_x,
                    cursor + h * 0.5,
                );
                cursor += h + BRANCH_GAP;
            }
        }
        out
    }

    fn open_modal(&mut self, kind: ModalKind, ctx: &egui::Context) {
        if self.editing.is_some() {
            self.commit_edit(false);
        }
        self.close_popups();
        self.focus_search = false;
        self.surrender_search = true;
        ctx.memory_mut(|m| m.surrender_focus(Id::new(SEARCH_ID)));
        self.modal = Some(ModalState { kind });
    }

    fn close_popups(&mut self) {
        self.menu_open = false;
        self.color_open = false;
        self.context_menu = None;
    }

    fn clear_board(&mut self) {
        self.record_history();
        self.board = Board::empty("My board");
        self.selected = None;
        self.editing = None;
        self.needs_initial_layout = true;
        self.fit_pending = true;
        self.save_board();
        self.toast("Board cleared");
    }

    fn load_starter(&mut self) {
        self.record_history();
        self.board = Board::seed();
        self.selected = None;
        self.editing = None;
        self.needs_initial_layout = true;
        self.fit_pending = true;
        self.save_board();
        self.toast("Starter board loaded");
    }

    fn export_board(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Mindle board", &["json"])
            .set_file_name("mindle-board.json")
            .save_file()
        else {
            return;
        };
        match self.board.to_json(Some(self.view_data())) {
            Ok(json) => match std::fs::write(&path, json) {
                Ok(()) => self.toast("Board exported"),
                Err(err) => self.toast(format!("Export failed: {err}")),
            },
            Err(err) => self.toast(format!("Export failed: {err}")),
        }
    }

    fn import_board(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Mindle board", &["json"])
            .pick_file()
        else {
            return;
        };
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                self.toast(format!("Could not read that file: {err}"));
                return;
            }
        };
        match Board::from_json(&text) {
            Ok(board) => {
                self.record_history();
                self.board = board;
                self.selected = None;
                self.editing = None;
                let all_zero = self.board.nodes.values().all(|n| n.x == 0.0 && n.y == 0.0);
                self.needs_initial_layout = all_zero;
                self.fit_pending = true;
                self.save_board();
                self.toast("Board imported");
            }
            Err(err) => self.toast(format!("That isn't a Mindle board: {err}")),
        }
    }

    fn show_topbar(&mut self, ctx: &egui::Context, c: &Colors) -> TopbarClick {
        let mut click = TopbarClick::default();
        let interactive = self.editing.is_none() && self.modal.is_none();
        egui::TopBottomPanel::top("topbar")
            .exact_height(HEADER_H)
            .frame(egui::Frame::none().fill(c.header))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter().clone();
                painter.rect_filled(rect, 0.0, c.header);
                painter.line_segment(
                    [
                        Pos2::new(rect.left(), rect.bottom() - 1.0),
                        Pos2::new(rect.right(), rect.bottom() - 1.0),
                    ],
                    Stroke::new(1.0_f32, c.line),
                );

                // Brand mark and wordmark.
                let icon_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 20.0, rect.top() + 15.0),
                    Vec2::splat(32.0),
                );
                painter.image(
                    self.brand.id(),
                    icon_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                let word = painter.text(
                    Pos2::new(icon_rect.right() + 10.0, rect.top() + 24.0),
                    Align2::LEFT_CENTER,
                    "mindle",
                    font(20.0, true),
                    c.ink,
                );
                painter.circle_filled(
                    Pos2::new(word.right() + 2.5, word.bottom() - 1.0),
                    2.2,
                    Color32::from_rgb(0xef, 0x6f, 0x5e),
                );
                painter.text(
                    Pos2::new(icon_rect.right() + 11.0, rect.top() + 41.0),
                    Align2::LEFT_CENTER,
                    "TO-DO MINDMAP",
                    font(8.5, true),
                    c.muted,
                );

                // Search field.
                let search_w = (rect.width() - 500.0).clamp(260.0, 420.0);
                let search_rect = Rect::from_center_size(
                    Pos2::new(rect.center().x, rect.top() + 32.0),
                    Vec2::new(search_w, 38.0),
                );
                let search_focus = self.search_focused && interactive;
                painter.rect_filled(search_rect, Rounding::same(12.0), c.card);
                painter.rect_stroke(
                    search_rect,
                    Rounding::same(12.0),
                    Stroke::new(
                        if search_focus { 1.4_f32 } else { 1.0_f32 },
                        if search_focus { c.accent } else { c.line },
                    ),
                );
                theme::draw_icon(
                    &painter,
                    Icon::Search,
                    Rect::from_center_size(
                        Pos2::new(search_rect.left() + 17.0, search_rect.center().y),
                        Vec2::splat(17.0),
                    ),
                    if search_focus { c.ink } else { c.muted },
                );

                let clear_w = if self.search.is_empty() { 0.0 } else { 26.0 };
                let right_badge_w = if !self.search.is_empty() {
                    52.0
                } else if interactive {
                    52.0
                } else {
                    16.0
                };
                let inner = Rect::from_min_max(
                    Pos2::new(search_rect.left() + 33.0, search_rect.top() + 9.0),
                    Pos2::new(
                        search_rect.right() - right_badge_w - clear_w,
                        search_rect.bottom() - 9.0,
                    ),
                );
                if interactive {
                    let response = ui.put(
                        inner,
                        TextEdit::singleline(&mut self.search)
                            .id(Id::new(SEARCH_ID))
                            .frame(false)
                            .font(font(13.0, false))
                            .text_color(c.ink)
                            .hint_text("Find a task...")
                            .margin(Vec2::new(0.0, 1.0)),
                    );
                    if self.focus_search {
                        response.request_focus();
                        self.focus_search = false;
                    }
                    if self.surrender_search {
                        ui.ctx()
                            .memory_mut(|m| m.surrender_focus(Id::new(SEARCH_ID)));
                        self.surrender_search = false;
                    }
                    self.search_focused = response.has_focus();
                } else {
                    let text = if self.search.is_empty() {
                        "Find a task...".to_string()
                    } else {
                        self.search.clone()
                    };
                    painter.text(
                        Pos2::new(inner.left(), inner.center().y),
                        Align2::LEFT_CENTER,
                        text,
                        font(13.0, false),
                        if self.search.is_empty() { c.muted } else { c.ink },
                    );
                }

                if !self.search.is_empty() {
                    let badge = Rect::from_center_size(
                        Pos2::new(search_rect.right() - 61.0, search_rect.center().y),
                        Vec2::new(24.0, 19.0),
                    );
                    let count = self.search_hits.len();
                    painter.rect_filled(
                        badge,
                        Rounding::same(6.0),
                        if count == 0 { c.danger_soft } else { c.accent_soft },
                    );
                    painter.text(
                        badge.center(),
                        Align2::CENTER_CENTER,
                        count.to_string(),
                        font(10.0, true),
                        if count == 0 { c.danger } else { c.accent },
                    );
                    if interactive {
                        let clear = Rect::from_center_size(
                            Pos2::new(search_rect.right() - 27.0, search_rect.center().y),
                            Vec2::splat(22.0),
                        );
                        let response = ui.interact(
                            clear,
                            Id::new("search-clear"),
                            Sense::click(),
                        );
                        if response.hovered() {
                            painter.rect_filled(clear, Rounding::same(6.0), c.hover);
                        }
                        theme::draw_icon(
                            &painter,
                            Icon::Close,
                            Rect::from_center_size(clear.center(), Vec2::splat(11.0)),
                            c.muted,
                        );
                        if response.clicked() {
                            self.clear_search(true, ctx);
                        }
                    }
                } else {
                    let kbd_rect = Rect::from_center_size(
                        Pos2::new(search_rect.right() - 32.0, search_rect.center().y),
                        Vec2::new(40.0, 18.0),
                    );
                    draw_kbd(&painter, kbd_rect, "Ctrl K", c);
                }

                // Right-side actions.
                let button = 34.0;
                let gap = 3.0;
                let top = rect.top() + 15.0;
                let menu_rect = Rect::from_min_size(
                    Pos2::new(rect.right() - 20.0 - button, top),
                    Vec2::splat(button),
                );
                let theme_rect = menu_rect.translate(Vec2::new(-gap - button, 0.0));
                let sep1 = theme_rect.left() - 9.0;
                let tidy_rect = Rect::from_min_size(
                    Pos2::new(sep1 - 3.0 - button, top),
                    Vec2::splat(button),
                );
                let sep2 = tidy_rect.left() - 9.0;
                let redo_rect = Rect::from_min_size(
                    Pos2::new(sep2 - 3.0 - button, top),
                    Vec2::splat(button),
                );
                let undo_rect = redo_rect.translate(Vec2::new(-gap - button, 0.0));
                self.menu_btn_rect = menu_rect;

                if interactive {
                    if top_action(ui, undo_rect, "undo-action", Icon::Undo, !self.history.is_empty(), c, "Undo (Ctrl Z)") {
                        click.undo = true;
                    }
                    if top_action(ui, redo_rect, "redo-action", Icon::Redo, !self.future.is_empty(), c, "Redo (Ctrl Shift Z)") {
                        click.redo = true;
                    }
                    painter.line_segment(
                        [
                            Pos2::new(sep2, top + 7.0),
                            Pos2::new(sep2, top + button - 7.0),
                        ],
                        Stroke::new(1.0_f32, c.line),
                    );
                    if top_action(ui, tidy_rect, "tidy-action", Icon::Layout, true, c, "Tidy layout (L)") {
                        click.tidy = true;
                    }
                    painter.line_segment(
                        [
                            Pos2::new(sep1, top + 7.0),
                            Pos2::new(sep1, top + button - 7.0),
                        ],
                        Stroke::new(1.0_f32, c.line),
                    );
                    if top_action(
                        ui,
                        theme_rect,
                        "theme-action",
                        if self.theme_dark { Icon::Sun } else { Icon::Moon },
                        true,
                        c,
                        if self.theme_dark { "Light theme" } else { "Dark theme" },
                    ) {
                        click.theme = true;
                    }
                    if top_action(
                        ui,
                        menu_rect,
                        "menu-action",
                        Icon::More,
                        true,
                        c,
                        "More options",
                    ) {
                        click.menu = true;
                    }
                } else {
                    draw_plain_icon_button(&painter, undo_rect, Icon::Undo, !self.history.is_empty(), false, c);
                    draw_plain_icon_button(&painter, redo_rect, Icon::Redo, !self.future.is_empty(), false, c);
                    draw_plain_icon_button(&painter, tidy_rect, Icon::Layout, true, false, c);
                    draw_plain_icon_button(&painter, theme_rect, if self.theme_dark { Icon::Sun } else { Icon::Moon }, true, false, c);
                    draw_plain_icon_button(&painter, menu_rect, Icon::More, true, false, c);
                }
                let _ = ui;
            });
        click
    }

    fn show_canvas(&mut self, ctx: &egui::Context, c: &Colors) {
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(c.bg))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                self.canvas_rect = rect;
                self.sizes = self.compute_sizes(ctx);

                if self.needs_initial_layout {
                    let positions = self.compute_tidy();
                    for (id, pos) in positions {
                        if let Some(node) = self.board.node_mut(&id) {
                            node.x = pos.x;
                            node.y = pos.y;
                        }
                    }
                    self.needs_initial_layout = false;
                    if self.startup_view.is_none() {
                        self.fit_pending = true;
                    }
                }
                if let Some(view) = self.startup_view.take() {
                    if view.scale.is_finite() && view.scale > 0.0 && view.x.is_finite() && view.y.is_finite() {
                        self.view = View {
                            pan: Vec2::new(view.x, view.y),
                            zoom: clamp(view.scale, 0.2, 2.6),
                        };
                        self.ensure_root_visible();
                    }
                    self.fit_pending = false;
                }
                if self.fit_pending {
                    self.fit_view();
                    self.fit_pending = false;
                }
                if !self.started {
                    self.started = true;
                    self.save_board();
                }
                if let Some(id) = self.reveal_id.take() {
                    self.reveal_node(&id);
                }

                self.handle_global_keys(ctx);
                self.close_popups_on_press(ctx);
                self.handle_context_menu_open(ctx);
                self.refresh_search();

                let painter = ui.painter().clone();
                painter.rect_filled(rect, 0.0, c.bg);
                self.paint_dots(&painter, rect, c);

                self.hovered_node = self.hit_test_hover(ctx, rect);
                if let Some(id) = self.hovered_node.clone() {
                    ctx.set_cursor_icon(egui::CursorIcon::Grab);
                    let _ = id;
                }

                self.handle_canvas_input(ctx);

                self.paint_edges(&painter, c);
                self.paint_nodes(&painter, ctx, c);

                if let Some(edit) = self.editing.clone() {
                    self.show_editor(ui, ctx, &edit, c);
                }

                let _ = ui.allocate_rect(rect, Sense::hover());
            });

        self.show_progress(ctx, c);
        self.show_dock(ctx, c);
        self.show_zoom(ctx, c);
        self.show_menu(ctx, c);
        self.show_color_popup(ctx, c);
        self.show_context_menu(ctx, c);
        self.show_toast(ctx, c);
        self.show_modal(ctx, c);
    }

    fn close_popups_on_press(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.pointer.any_pressed()) || self.modal.is_some() {
            return;
        }
        let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) else {
            return;
        };
        if self.menu_open
            && !self.menu_rect.contains(pos)
            && !self.menu_btn_rect.contains(pos)
        {
            self.menu_open = false;
        }
        if self.color_open
            && !self.color_popup_rect.contains(pos)
            && !self.color_btn_rect.contains(pos)
        {
            self.color_open = false;
        }
        if self.context_menu.is_some() && !self.context_menu_rect.contains(pos) {
            self.context_menu = None;
        }
    }

    fn handle_context_menu_open(&mut self, ctx: &egui::Context) {
        if self.modal.is_some() {
            return;
        }
        if !ctx.input(|i| i.pointer.secondary_clicked()) {
            return;
        }
        let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) else {
            return;
        };
        if !self.canvas_rect.contains(pos) || self.popup_rects_contain(pos) {
            return;
        }
        if let Some(id) = self.hit_test(pos).body {
            self.selected = Some(id.clone());
            self.context_menu = Some(ContextMenuState { id, pos });
            self.menu_open = false;
            self.color_open = false;
        } else {
            self.context_menu = None;
        }
    }

    fn hit_test_hover(&self, ctx: &egui::Context, _rect: Rect) -> Option<String> {
        let pos = ctx.input(|i| i.pointer.hover_pos())?;
        if !self.canvas_rect.contains(pos) || self.popup_rects_contain(pos) {
            return None;
        }
        let mut ids = self.draw_order();
        ids.reverse();
        for id in ids {
            if let Some(rect) = self.screen_rect(&id) {
                if rect.expand(2.0).contains(pos)
                    || self.add_button_rect(&id, rect).contains(pos)
                {
                    return Some(id);
                }
            }
        }
        None
    }

    fn paint_dots(&self, painter: &egui::Painter, rect: Rect, c: &Colors) {
        if self.view.zoom < 0.34 {
            return;
        }
        let spacing = 24.0 * self.view.zoom;
        if spacing < 6.0 {
            return;
        }
        let origin = rect.min + self.view.pan;
        let start_x = origin.x - ((origin.x - rect.left()) / spacing).floor() * spacing;
        let start_y = origin.y - ((origin.y - rect.top()) / spacing).floor() * spacing;
        let mut x = start_x;
        while x < rect.right() {
            if x >= rect.left() {
                let mut y = start_y;
                while y < rect.bottom() {
                    if y >= rect.top() {
                        painter.circle_filled(Pos2::new(x, y), 1.05, c.dot);
                    }
                    y += spacing;
                }
            }
            x += spacing;
        }
    }

    fn paint_edges(&self, painter: &egui::Painter, c: &Colors) {
        let searching = !self.search.trim().is_empty();
        for (id, node) in &self.board.nodes {
            if id == &self.board.root_id {
                continue;
            }
            let Some(parent_id) = node.parent_id.as_deref() else {
                continue;
            };
            let (Some(parent), Some(child_rect), Some(parent_rect)) = (
                self.board.node(parent_id),
                self.screen_rect(id),
                self.screen_rect(parent_id),
            ) else {
                continue;
            };
            let matched = searching && (self.is_hit(id) || self.is_hit(parent.id.as_str()));
            if searching && !matched {
                continue;
            }
            let color = hex(self.board.effective_color(id));
            let alpha_v = if node.done { 64 } else { 136 };
            let mut color = alpha(color, alpha_v);
            if searching {
                color = alpha(color, 200);
            }
            let _ = c;
            let points = edge_points(parent_rect, child_rect);
            if node.done {
                draw_dashed(painter, &points, Stroke::new(1.8_f32, color), 5.0, 6.0);
            } else {
                painter.add(egui::Shape::line(points, Stroke::new(1.9_f32, color)));
            }
            let _ = parent;
        }
    }

    fn paint_nodes(&self, painter: &egui::Painter, ctx: &egui::Context, c: &Colors) {
        let ids = self.draw_order();
        for id in ids {
            let Some(node) = self.board.node(&id) else {
                continue;
            };
            let Some(rect) = self.screen_rect(&id) else {
                continue;
            };
            let hovered = self.hovered_node.as_deref() == Some(id.as_str());
            let selected = self.selected.as_deref() == Some(id.as_str());
            let searching = !self.search.trim().is_empty();
            let hit = searching && self.is_hit(&id);
            self.paint_node(painter, ctx, &id, node, rect, c, hovered, selected, searching, hit);
        }
    }

    fn paint_node(
        &self,
        painter: &egui::Painter,
        ctx: &egui::Context,
        id: &str,
        node: &crate::model::Node,
        rect: Rect,
        c: &Colors,
        hovered: bool,
        selected: bool,
        searching: bool,
        search_hit: bool,
    ) {
        let is_root = id == self.board.root_id;
        let zoom = self.view.zoom;
        let dim = if searching && !search_hit { 0.28 } else { 1.0 };
        let rounding = Rounding::same((if is_root { 20.0 } else { 15.0 }) * zoom);
        let branch = if is_root {
            Color32::from_rgb(0xef, 0x6f, 0x5e)
        } else {
            hex(self.board.effective_color(id))
        };
        let card_radius = rounding;
        if zoom > 0.3 {
            for (i, spread) in [2.0f32, 5.0, 9.0].iter().enumerate() {
                let shadow = Rect::from_min_size(
                    rect.min + Vec2::new(0.0, (5.0 + i as f32 * 2.0) * zoom),
                    rect.size() + Vec2::splat(*spread * zoom),
                );
                painter.rect_filled(
                    shadow,
                    card_radius,
                    scale_alpha(c.shadow, dim * (0.8 - i as f32 * 0.18)),
                );
            }
        }
        let fill = if is_root {
            c.root_bg
        } else if node.done {
            mix(c.card, branch, 0.035)
        } else {
            mix(c.card, branch, 0.065)
        };
        let border = if is_root {
            c.root_line
        } else if selected {
            mix(c.card_line, branch, 0.58)
        } else if hovered {
            mix(c.card_line, branch, 0.38)
        } else {
            mix(c.card_line, branch, 0.18)
        };
        let fill = scale_alpha(fill, dim);
        let border = scale_alpha(border, dim);
        painter.rect_filled(rect, card_radius, fill);
        painter.rect_stroke(
            rect,
            card_radius,
            Stroke::new(
                if selected { 1.8_f32 } else { 1.0_f32 },
                if selected { mix(branch, c.ink, 0.18) } else { border },
            ),
        );
        if selected {
            painter.rect_stroke(
                rect.expand(2.0),
                Rounding::same(card_radius.nw + 2.0),
                Stroke::new(1.6_f32, scale_alpha(branch, dim)),
            );
        }
        if search_hit {
            painter.rect_stroke(
                rect.expand(2.5),
                Rounding::same(card_radius.nw + 2.5),
                Stroke::new(2.0_f32, scale_alpha(c.warning, 0.9)),
            );
        }

        let text_color = if is_root {
            match_alpha(c.root_ink, dim)
        } else if node.done {
            match_alpha(c.muted, dim)
        } else {
            match_alpha(c.ink, dim)
        };
        let muted = if is_root {
            match_alpha(c.root_muted, dim)
        } else {
            match_alpha(c.muted, dim)
        };
        let kids = self.board.children_ids(id);
        let has_kids = !kids.is_empty();

        if is_root {
            let content_x = rect.left() + 19.0 * zoom;
            let kicker_y = rect.top() + 17.0 * zoom;
            theme::draw_icon(
                painter,
                Icon::Branch,
                Rect::from_min_size(
                    Pos2::new(content_x, kicker_y),
                    Vec2::splat(12.0 * zoom),
                ),
                alpha(branch, (210.0 * dim) as u8),
            );
            painter.text(
                Pos2::new(content_x + 17.0 * zoom, kicker_y + 6.0 * zoom),
                Align2::LEFT_CENTER,
                "YOUR BOARD",
                font(9.0 * zoom, true),
                muted,
            );
            let title = layout_galley(
                ctx,
                &node.text,
                21.0 * zoom,
                true,
                text_color,
                245.0 * zoom,
                None,
            );
            let title_pos = Pos2::new(content_x, rect.top() + 38.0 * zoom);
            painter.galley(title_pos, title.clone(), text_color);
            let meta_text = self.meta_for(id, self.board.board_stats());
            let meta = layout_galley(
                ctx,
                &meta_text,
                10.5 * zoom,
                false,
                muted,
                245.0 * zoom,
                None,
            );
            let meta_pos = Pos2::new(
                content_x,
                title_pos.y + title.rect.height() + 7.0 * zoom,
            );
            painter.galley(meta_pos, meta, muted);
            let meter_y = meta_pos.y + 10.5 * zoom * 1.3 + 8.0 * zoom;
            draw_progress_bar(
                painter,
                Rect::from_min_size(
                    Pos2::new(content_x, meter_y),
                    Vec2::new(rect.width() - 38.0 * zoom, (3.0 * zoom).max(2.0)),
                ),
                self.board.leaf_stats(&self.board.root_id),
                branch,
                c.root_muted,
                true,
                dim,
            );
        } else {
            let cb = self.checkbox_rect(id, rect);
            let check_fill = if node.done {
                branch
            } else {
                mix(c.card, branch, 0.04)
            };
            painter.rect_filled(cb, Rounding::same(5.0 * zoom), scale_alpha(check_fill, dim));
            painter.rect_stroke(
                cb,
                Rounding::same(5.0 * zoom),
                Stroke::new(
                    (1.4 * zoom).max(0.9),
                    if node.done {
                        scale_alpha(branch, dim)
                    } else {
                        scale_alpha(mix(c.card_line, branch, 0.42), dim)
                    },
                ),
            );
            if node.done {
                theme::draw_icon(
                    painter,
                    Icon::Check,
                    Rect::from_center_size(cb.center(), Vec2::splat(11.0 * zoom)),
                    Color32::WHITE,
                );
            }
            let content_x = rect.left() + 41.0 * zoom;
            let content_top = rect.top() + 12.0 * zoom;
            let strike = if node.done {
                Some(Stroke::new((1.3 * zoom).max(0.7), match_alpha(c.muted, dim)))
            } else {
                None
            };
            let text = layout_galley(
                ctx,
                &node.text,
                13.5 * zoom,
                false,
                text_color,
                196.0 * zoom,
                strike,
            );
            painter.galley(
                Pos2::new(content_x, content_top),
                text.clone(),
                text_color,
            );
            if has_kids {
                let meta_text = self.meta_for(id, self.board.board_stats());
                let meta = layout_galley(
                    ctx,
                    &meta_text,
                    10.5 * zoom,
                    false,
                    muted,
                    196.0 * zoom,
                    None,
                );
                let meta_y = content_top + text.rect.height() + 5.0 * zoom;
                painter.galley(
                    Pos2::new(content_x, meta_y),
                    meta.clone(),
                    muted,
                );
                let meter_y = meta_y + meta.rect.height() + 7.0 * zoom;
                draw_progress_bar(
                    painter,
                    Rect::from_min_size(
                        Pos2::new(content_x, meter_y),
                        Vec2::new((rect.width() - 41.0 * zoom - 14.0 * zoom).max(40.0), (3.0 * zoom).max(2.0)),
                    ),
                    self.board.leaf_stats(id),
                    branch,
                    c.muted,
                    false,
                    dim,
                );
            }
        }

        if hovered || selected {
            let add = self.add_button_rect(id, rect);
            painter.circle_filled(
                add.center(),
                add.width() * 0.5,
                scale_alpha(if selected { c.card } else { c.card }, dim),
            );
            painter.circle_stroke(
                add.center(),
                add.width() * 0.5,
                Stroke::new(1.0_f32, scale_alpha(border, dim)),
            );
            theme::draw_icon(
                painter,
                Icon::Plus,
                Rect::from_center_size(add.center(), Vec2::splat(13.0 * zoom)),
                scale_alpha(if hovered { c.ink } else { c.muted }, dim),
            );
        }
    }

    fn show_editor(&mut self, ui: &mut Ui, ctx: &egui::Context, edit: &EditState, c: &Colors) {
        let Some(rect) = self.screen_rect(&edit.id) else {
            return;
        };
        let is_root = edit.id == self.board.root_id;
        let zoom = self.view.zoom.max(0.45);
        let (x, y, w) = if is_root {
            (
                rect.left() + 19.0 * zoom,
                rect.top() + 38.0 * zoom,
                rect.width() - 38.0 * zoom,
            )
        } else {
            (
                rect.left() + 41.0 * zoom,
                rect.top() + 12.0 * zoom,
                rect.width() - 55.0 * zoom,
            )
        };
        let edit_rect = Rect::from_min_size(
            Pos2::new(x, y),
            Vec2::new(w.max(90.0), (24.0 * zoom).max(22.0)),
        );
        self.edit_rect = edit_rect;
        ui.painter().rect_filled(
            edit_rect.expand(3.0),
            Rounding::same(4.0),
            mix(c.card, hex(self.board.effective_color(&edit.id)), 0.1),
        );
        ui.painter().rect_stroke(
            edit_rect.expand(3.0),
            Rounding::same(4.0),
            Stroke::new(1.0_f32, c.line),
        );
        let response = ui.put(
            edit_rect,
            TextEdit::singleline(&mut self.editing.as_mut().unwrap().buffer)
                .id(Id::new(("node-edit", edit.id.clone())))
                .frame(false)
                .font(font(13.5 * zoom, false))
                .text_color(c.ink)
                .hint_text(if edit.is_new { "Task name..." } else { "" })
                .margin(Vec2::new(0.0, 1.0)),
        );
        if let Some(state) = &mut self.editing {
            if state.focus_requested {
                response.request_focus();
                state.focus_requested = false;
            }
        }
        if response.lost_focus()
            && !ctx.input(|i| i.key_pressed(Key::Escape))
            && !ctx.input(|i| i.key_pressed(Key::Enter))
        {
            self.commit_edit(false);
        }
    }

    fn show_progress(&mut self, ctx: &egui::Context, c: &Colors) {
        if ctx.screen_rect().width() < 1120.0 {
            self.progress_rect = Rect::NOTHING;
            return;
        }
        let (total, done) = self.board.board_stats();
        let pct = if total > 0 { done as f32 / total as f32 } else { 0.0 };
        let title = if total > 0 {
            format!("{done} of {total} tasks done")
        } else {
            "No tasks yet".to_string()
        };
        let sub = if total == 0 {
            "Add a branch to begin."
        } else if pct >= 1.0 {
            "Everything is checked off. Lovely."
        } else if pct >= 0.75 {
            "The finish line is close."
        } else if pct >= 0.4 {
            "Good momentum. Keep going."
        } else if pct > 0.0 {
            "A little progress goes a long way."
        } else {
            "Pick one small thing to start."
        };
        let mut rect = Rect::NOTHING;
        egui::Area::new(Id::new("progress"))
            .anchor(Align2::LEFT_BOTTOM, Vec2::new(22.0, -22.0))
            .order(Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                let frame = egui::Frame::none()
                    .fill(c.dock_bg)
                    .stroke(Stroke::new(1.0_f32, c.line))
                    .rounding(Rounding::same(16.0))
                    .inner_margin(Margin::symmetric(11.0, 10.0))
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 8.0),
                        blur: 26.0,
                        spread: 0.0,
                        color: scale_alpha(c.shadow, 0.9),
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (ring_rect, _) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::hover());
                            draw_ring(ui.painter(), ring_rect, pct, c);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(
                                    egui::RichText::new("BOARD PROGRESS")
                                        .font(font(8.5, true))
                                        .color(c.muted),
                                );
                                ui.label(
                                    egui::RichText::new(title)
                                        .font(font(12.5, true))
                                        .color(c.ink),
                                );
                                ui.label(
                                    egui::RichText::new(sub)
                                        .font(font(10.5, false))
                                        .color(c.muted),
                                );
                            });
                        });
                    });
                rect = frame.response.rect;
            });
        self.progress_rect = rect;
    }

    fn show_zoom(&mut self, ctx: &egui::Context, c: &Colors) {
        if self.modal.is_some() {
            self.zoom_rect = Rect::NOTHING;
            return;
        }
        let mut click_out = false;
        let mut click_in = false;
        let mut click_fit = false;
        let mut click_reset = false;
        let mut rect = Rect::NOTHING;
        egui::Area::new(Id::new("zoom"))
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-22.0, -22.0))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                let frame = egui::Frame::none()
                    .fill(c.dock_bg)
                    .stroke(Stroke::new(1.0_f32, c.line))
                    .rounding(Rounding::same(13.0))
                    .inner_margin(Margin::symmetric(4.0, 4.0))
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 8.0),
                        blur: 22.0,
                        spread: 0.0,
                        color: scale_alpha(c.shadow, 0.8),
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 1.0;
                            if icon_button(ui, Icon::Minus, "", false, c, "Zoom out") {
                                click_out = true;
                            }
                            let label = format!("{}%", (self.view.zoom * 100.0).round() as i32);
                            if zoom_text_button(ui, &label, c) {
                                click_reset = true;
                            }
                            if icon_button(ui, Icon::Plus, "", false, c, "Zoom in") {
                                click_in = true;
                            }
                            let (sep, _) = ui.allocate_exact_size(Vec2::new(9.0, 24.0), Sense::hover());
                            ui.painter().line_segment(
                                [Pos2::new(sep.center().x, sep.top() + 4.0), Pos2::new(sep.center().x, sep.bottom() - 4.0)],
                                Stroke::new(1.0_f32, c.line),
                            );
                            if icon_button(ui, Icon::Fit, "", false, c, "Fit board (F)") {
                                click_fit = true;
                            }
                        });
                    });
                rect = frame.response.rect;
            });
        self.zoom_rect = rect;
        if click_out {
            self.zoom_around(self.canvas_rect.center(), 1.0 / 1.2);
        }
        if click_in {
            self.zoom_around(self.canvas_rect.center(), 1.2);
        }
        if click_fit {
            self.fit_view();
        }
        if click_reset {
            self.zoom_around(self.canvas_rect.center(), 1.0 / self.view.zoom);
        }
    }

    fn show_dock(&mut self, ctx: &egui::Context, c: &Colors) {
        if self.modal.is_some() {
            self.dock_rect = Rect::NOTHING;
            return;
        }
        let Some(selected) = self.selected.clone() else {
            self.dock_rect = Rect::NOTHING;
            self.color_open = false;
            return;
        };
        let Some(node) = self.board.node(&selected) else {
            self.dock_rect = Rect::NOTHING;
            return;
        };
        let is_root = selected == self.board.root_id;
        if is_root {
            self.color_open = false;
        }
        let name = node.text.clone();
        let dot = if is_root {
            Color32::from_rgb(0xef, 0x6f, 0x5e)
        } else {
            hex(self.board.effective_color(&selected))
        };
        let interactive = self.editing.is_none() && self.modal.is_none();
        let mut click = DockClick::default();
        let mut color_rect = Rect::NOTHING;
        let mut rect = Rect::NOTHING;
        egui::Area::new(Id::new("dock"))
            .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -18.0))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                let frame = egui::Frame::none()
                    .fill(c.dock_bg)
                    .stroke(Stroke::new(1.0_f32, c.line))
                    .rounding(Rounding::same(16.0))
                    .inner_margin(Margin::symmetric(7.0, 6.0))
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 10.0),
                        blur: 30.0,
                        spread: 0.0,
                        color: scale_alpha(c.shadow, 0.9),
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let (name_rect, _) = ui.allocate_exact_size(
                                Vec2::new(if is_root { 160.0 } else { 180.0 }, 32.0),
                                Sense::hover(),
                            );
                            ui.painter()
                                .circle_filled(Pos2::new(name_rect.left() + 5.0, name_rect.center().y), 4.0, dot);
                            let text_clip = Rect::from_min_max(
                                Pos2::new(name_rect.left() + 14.0, name_rect.top()),
                                Pos2::new(name_rect.right() - 6.0, name_rect.bottom()),
                            );
                            ui.painter().with_clip_rect(text_clip).text(
                                Pos2::new(text_clip.left(), name_rect.center().y),
                                Align2::LEFT_CENTER,
                                if name.is_empty() { "Untitled" } else { &name },
                                font(12.0, true),
                                c.ink,
                            );
                            let (_, clicked) = dock_button(
                                ui,
                                c,
                                interactive,
                                if is_root { "Task" } else { "Subtask" },
                                Icon::Plus,
                                if is_root { 70.0 } else { 76.0 },
                                false,
                                if is_root {
                                    "Add a task (Tab)"
                                } else {
                                    "Add a subtask (Tab)"
                                },
                            );
                            if clicked {
                                click.child = true;
                            }
                            if !is_root {
                                let (_, clicked) = dock_button(
                                    ui,
                                    c,
                                    interactive,
                                    "Task",
                                    Icon::Plus,
                                    58.0,
                                    false,
                                    "Add a task at the same level (Enter)",
                                );
                                if clicked {
                                    click.sibling = true;
                                }
                            }
                            let (_, clicked) = dock_button(
                                ui,
                                c,
                                interactive,
                                "",
                                Icon::Pencil,
                                34.0,
                                false,
                                "Rename card (F2)",
                            );
                            if clicked {
                                click.rename = true;
                            }
                            if !is_root {
                                let (color_r, clicked) = dock_button(
                                    ui,
                                    c,
                                    interactive,
                                    "",
                                    Icon::Palette,
                                    34.0,
                                    false,
                                    "Branch color",
                                );
                                color_rect = color_r;
                                if clicked {
                                    click.color = true;
                                }
                                let (_, clicked) = dock_button(
                                    ui,
                                    c,
                                    interactive,
                                    "",
                                    Icon::Trash,
                                    34.0,
                                    true,
                                    "Delete card (Delete)",
                                );
                                if clicked {
                                    click.delete = true;
                                }
                            }
                        });
                    });
                rect = frame.response.rect;
            });
        self.dock_rect = rect;
        self.color_btn_rect = color_rect;
        if !interactive {
            return;
        }
        if click.child {
            self.add_node(&selected, None, None);
            return;
        }
        if click.sibling {
            self.add_sibling_of_selected();
            return;
        }
        if click.rename {
            self.start_edit(&selected);
            return;
        }
        if click.color {
            self.menu_open = false;
            self.color_open = !self.color_open;
            return;
        }
        if click.delete {
            self.delete_selected();
        }
    }

    fn show_menu(&mut self, ctx: &egui::Context, c: &Colors) {
        if !self.menu_open || self.modal.is_some() {
            self.menu_rect = Rect::NOTHING;
            return;
        }
        let pos = Pos2::new(
            (ctx.screen_rect().right() - 20.0 - 242.0).max(12.0),
            self.menu_btn_rect.bottom() + 8.0,
        );
        let interactive = self.editing.is_none();
        let mut action: Option<&'static str> = None;
        let mut rect = Rect::NOTHING;
        egui::Area::new(Id::new("menu"))
            .fixed_pos(pos)
            .order(Order::Foreground)
            .show(ctx, |ui| {
                let frame = egui::Frame::none()
                    .fill(c.popover)
                    .stroke(Stroke::new(1.0_f32, c.line))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::symmetric(6.0, 6.0))
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 14.0),
                        blur: 34.0,
                        spread: 0.0,
                        color: scale_alpha(c.shadow, 1.1),
                    })
                    .show(ui, |ui| {
                        ui.set_width(230.0);
                        menu_item(ui, c, Icon::Layout, "Tidy layout", Some("L"), false, &mut action, "tidy");
                        menu_item(ui, c, Icon::Download, "Export board...", None, false, &mut action, "export");
                        menu_item(ui, c, Icon::Upload, "Import board...", None, false, &mut action, "import");
                        menu_separator(ui, c);
                        menu_item(ui, c, Icon::Keyboard, "Keyboard shortcuts", Some("?"), false, &mut action, "help");
                        menu_item(ui, c, Icon::Sparkle, "Load starter board", None, false, &mut action, "starter");
                        menu_item(ui, c, Icon::Trash, "Clear board", None, true, &mut action, "clear");
                        ui.add_space(2.0);
                        ui.painter().line_segment(
                            [Pos2::new(ui.min_rect().left() + 4.0, ui.cursor().top() + 2.0), Pos2::new(ui.min_rect().right() - 4.0, ui.cursor().top() + 2.0)],
                            Stroke::new(1.0_f32, c.line),
                        );
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_space(4.0);
                            ui.painter().circle_filled(ui.cursor().min + Vec2::new(3.0, 8.0), 2.5, Color32::from_rgb(0x57, 0xa7, 0x73));
                            ui.add_space(10.0);
                            ui.label(
                                egui::RichText::new(format!(
                                    "Mindle v{}  \u{00B7}  Saved locally on this PC",
                                    env!("CARGO_PKG_VERSION")
                                ))
                                .font(font(9.5, false))
                                .color(c.muted),
                            );
                        });
                    });
                rect = frame.response.rect;
            });
        self.menu_rect = rect;
        if !interactive {
            return;
        }
        if let Some(action) = action {
            self.menu_open = false;
            match action {
                "tidy" => self.tidy_board(),
                "export" => self.export_board(),
                "import" => self.import_board(),
                "help" => self.open_modal(ModalKind::Help, ctx),
                "starter" => self.open_modal(ModalKind::Starter, ctx),
                "clear" => self.open_modal(ModalKind::Clear, ctx),
                _ => {}
            }
        }
    }

    fn show_color_popup(&mut self, ctx: &egui::Context, c: &Colors) {
        if !self.color_open || self.color_btn_rect.is_negative() || self.modal.is_some() {
            self.color_popup_rect = Rect::NOTHING;
            return;
        }
        let width = 282.0;
        let pos = Pos2::new(
            (self.color_btn_rect.center().x - width * 0.5).clamp(12.0, ctx.screen_rect().right() - width - 12.0),
            self.color_btn_rect.top() - 56.0,
        );
        let mut selected_color: Option<Option<String>> = None;
        let mut rect = Rect::NOTHING;
        egui::Area::new(Id::new("color-popup"))
            .fixed_pos(pos)
            .order(Order::Foreground)
            .show(ctx, |ui| {
                let frame = egui::Frame::none()
                    .fill(c.popover)
                    .stroke(Stroke::new(1.0_f32, c.line))
                    .rounding(Rounding::same(13.0))
                    .inner_margin(Margin::symmetric(10.0, 10.0))
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 10.0),
                        blur: 28.0,
                        spread: 0.0,
                        color: scale_alpha(c.shadow, 0.9),
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let current = self
                                .selected
                                .as_deref()
                                .and_then(|id| self.board.node(id))
                                .and_then(|n| n.color.clone());
                            let inherit = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                            let hovered = inherit.1.hovered();
                            let painter = ui.painter();
                            painter.circle_filled(inherit.0.center(), 10.0, if hovered { mix(c.card, c.bg, 0.4) } else { c.card });
                            painter.circle_stroke(inherit.0.center(), 10.0, Stroke::new(1.0_f32, c.line));
                            painter.line_segment(
                                [inherit.0.center() + Vec2::new(-7.0, 7.0), inherit.0.center() + Vec2::new(7.0, -7.0)],
                                Stroke::new(1.5_f32, c.danger),
                            );
                            if inherit.1.clicked() {
                                selected_color = Some(None);
                            }
                            if current.is_none() {
                                painter.circle_stroke(inherit.0.center(), 13.0, Stroke::new(1.4_f32, c.ink));
                            }
                            for swatch in PALETTE.iter() {
                                let (r, resp) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                                let col = hex(swatch.hex);
                                ui.painter().circle_filled(r.center(), 10.0, col);
                                if current.as_deref() == Some(swatch.hex) {
                                    ui.painter().circle_stroke(r.center(), 13.0, Stroke::new(1.4_f32, c.ink));
                                }
                                if resp.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                let clicked = resp.clicked();
                                resp.on_hover_text(swatch.name);
                                if clicked {
                                    selected_color = Some(Some(swatch.hex.to_string()));
                                }
                            }
                        });
                    });
                rect = frame.response.rect;
            });
        self.color_popup_rect = rect;
        if let Some(color) = selected_color {
            self.color_open = false;
            if let Some(id) = self.selected.clone() {
                let current = self.board.node(&id).and_then(|n| n.color.clone());
                if current != color {
                    self.record_history();
                    self.board.set_color(&id, color.as_deref());
                    self.save_board();
                }
            }
        }
    }

    fn show_context_menu(&mut self, ctx: &egui::Context, c: &Colors) {
        let Some(state) = self.context_menu.clone() else {
            self.context_menu_rect = Rect::NOTHING;
            return;
        };
        if self.modal.is_some() {
            self.context_menu = None;
            self.context_menu_rect = Rect::NOTHING;
            return;
        }
        let width = 236.0;
        let height_est = 196.0;
        let screen = ctx.screen_rect();
        let mut pos = state.pos;
        pos.x = pos
            .x
            .clamp(screen.left() + 8.0, (screen.right() - width - 8.0).max(screen.left() + 8.0));
        if pos.y + height_est > screen.bottom() {
            pos.y -= height_est;
        }
        pos.y = pos
            .y
            .clamp(screen.top() + 8.0, (screen.bottom() - height_est - 8.0).max(screen.top() + 8.0));
        let is_root = state.id == self.board.root_id;
        let name = self
            .board
            .node(&state.id)
            .map(|n| n.text.clone())
            .unwrap_or_default();
        let mut action: Option<&'static str> = None;
        let mut rect = Rect::NOTHING;
        egui::Area::new(Id::new("card-context-menu"))
            .fixed_pos(pos)
            .order(Order::Foreground)
            .show(ctx, |ui| {
                let frame = egui::Frame::none()
                    .fill(c.popover)
                    .stroke(Stroke::new(1.0_f32, c.line))
                    .rounding(Rounding::same(13.0))
                    .inner_margin(Margin::symmetric(6.0, 6.0))
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 12.0),
                        blur: 30.0,
                        spread: 0.0,
                        color: scale_alpha(c.shadow, 1.0),
                    })
                    .show(ui, |ui| {
                        ui.set_width(224.0);
                        let (header, _) =
                            ui.allocate_exact_size(Vec2::new(224.0, 24.0), Sense::hover());
                        ui.painter().with_clip_rect(header).text(
                            Pos2::new(header.left() + 4.0, header.center().y),
                            Align2::LEFT_CENTER,
                            if name.is_empty() { "Selected card" } else { &name },
                            font(10.5, true),
                            c.muted,
                        );
                        menu_separator(ui, c);
                        menu_item(
                            ui,
                            c,
                            Icon::Plus,
                            if is_root { "Add task" } else { "Add subtask" },
                            Some("Tab"),
                            false,
                            &mut action,
                            "ctx-child",
                        );
                        if !is_root {
                            menu_item(
                                ui,
                                c,
                                Icon::Plus,
                                "Add task",
                                Some("Enter"),
                                false,
                                &mut action,
                                "ctx-task",
                            );
                        }
                        menu_item(
                            ui,
                            c,
                            Icon::Pencil,
                            "Rename",
                            Some("F2"),
                            false,
                            &mut action,
                            "ctx-rename",
                        );
                        if !is_root {
                            menu_separator(ui, c);
                            menu_item(
                                ui,
                                c,
                                Icon::Trash,
                                "Delete card",
                                Some("Del"),
                                true,
                                &mut action,
                                "ctx-delete",
                            );
                        }
                    });
                rect = frame.response.rect;
            });
        self.context_menu_rect = rect;
        if let Some(command) = action {
            self.context_menu = None;
            let id = state.id;
            match command {
                "ctx-child" => {
                    self.selected = Some(id.clone());
                    self.add_node(&id, None, None);
                }
                "ctx-task" => {
                    self.selected = Some(id);
                    self.add_sibling_of_selected();
                }
                "ctx-rename" => {
                    self.start_edit(&id);
                }
                "ctx-delete" => {
                    self.selected = Some(id);
                    self.delete_selected();
                }
                _ => {}
            }
        }
    }

    fn show_toast(&mut self, ctx: &egui::Context, c: &Colors) {
        let Some(toast) = self.toast.clone() else {
            return;
        };
        if toast.created.elapsed() > toast.duration {
            self.toast = None;
            return;
        }
        let width = ctx.screen_rect().width().min(620.0) - 32.0;
        egui::Area::new(Id::new("toast"))
            .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 78.0))
            .order(Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(c.toast_bg)
                    .stroke(Stroke::new(1.0_f32, c.toast_line))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(Margin::symmetric(14.0, 10.0))
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 10.0),
                        blur: 28.0,
                        spread: 0.0,
                        color: scale_alpha(c.shadow, 1.1),
                    })
                    .show(ui, |ui| {
                        ui.set_max_width(width);
                        ui.label(
                            egui::RichText::new(&toast.text)
                                .font(font(12.0, false))
                                .color(c.toast_ink),
                        );
                    });
            });
        ctx.request_repaint_after(Duration::from_millis(200));
    }

    fn show_modal(&mut self, ctx: &egui::Context, c: &Colors) {
        let Some(modal) = self.modal.clone() else {
            return;
        };
        let screen = ctx.screen_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(
            Order::Foreground,
            Id::new("modal-overlay"),
        ));
        painter.rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(8, 9, 12, 132));
        let (w, h) = match modal.kind {
            ModalKind::Help => (560.0, 614.0),
            _ => (460.0, 254.0),
        };
        let card = Rect::from_center_size(screen.center(), Vec2::new(w, h));
        for i in 0..3 {
            painter.rect_filled(
                card.translate(Vec2::new(0.0, 12.0 + i as f32 * 6.0)).expand(4.0),
                Rounding::same(18.0),
                Color32::from_rgba_unmultiplied(0, 0, 0, 20 - i * 4),
            );
        }
        painter.rect_filled(card, Rounding::same(18.0), c.card);
        painter.rect_stroke(card, Rounding::same(18.0), Stroke::new(1.0_f32, c.line));
        let pointer = ctx.input(|i| i.pointer.hover_pos());
        match modal.kind {
            ModalKind::Help => self.paint_help_modal(ctx, &painter, card, c),
            _ => self.paint_confirm_modal(ctx, &painter, card, c, &modal.kind),
        }

        let pressed = ctx.input(|i| i.pointer.primary_pressed());
        if pressed {
            if let Some(pos) = pointer {
                let (cancel, confirm) = modal_buttons(card);
                if confirm.contains(pos) {
                    match modal.kind {
                        ModalKind::Help => self.modal = None,
                        ModalKind::Clear => {
                            self.modal = None;
                            self.clear_board();
                        }
                        ModalKind::Starter => {
                            self.modal = None;
                            self.load_starter();
                        }
                    }
                } else if cancel.contains(pos) || !card.contains(pos) {
                    self.modal = None;
                }
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Enter)) {
            if !matches!(modal.kind, ModalKind::Help) {
                ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
                match modal.kind {
                    ModalKind::Clear => {
                        self.modal = None;
                        self.clear_board();
                    }
                    ModalKind::Starter => {
                        self.modal = None;
                        self.load_starter();
                    }
                    ModalKind::Help => {}
                }
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            self.modal = None;
        }
    }

    fn paint_confirm_modal(
        &self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        card: Rect,
        c: &Colors,
        kind: &ModalKind,
    ) {
        let (title, message, confirm_label, danger) = match kind {
            ModalKind::Clear => (
                "Clear this board?",
                "All cards and tasks will be removed. You can undo this right after.",
                "Clear board",
                true,
            ),
            ModalKind::Starter => (
                "Load the starter board?",
                "This replaces the cards on your current board. You can undo it afterwards.",
                "Load starter",
                false,
            ),
            _ => ("", "", "OK", false),
        };
        painter.text(
            Pos2::new(card.left() + 24.0, card.top() + 26.0),
            Align2::LEFT_CENTER,
            title,
            font(19.0, true),
            c.ink,
        );
        let body = layout_galley(
            ctx,
            message,
            12.5,
            false,
            c.muted,
            card.width() - 48.0,
            None,
        );
        painter.galley(
            Pos2::new(card.left() + 24.0, card.top() + 56.0),
            body,
            c.muted,
        );
        let (cancel, confirm) = modal_buttons(card);
        let hover = ctx.input(|i| i.pointer.hover_pos());
        draw_modal_button(
            painter,
            cancel,
            "Cancel",
            false,
            danger,
            hover.map(|p| cancel.contains(p)).unwrap_or(false),
            c,
        );
        draw_modal_button(
            painter,
            confirm,
            confirm_label,
            true,
            danger,
            hover.map(|p| confirm.contains(p)).unwrap_or(false),
            c,
        );
    }

    fn paint_help_modal(
        &self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        card: Rect,
        c: &Colors,
    ) {
        painter.text(
            Pos2::new(card.left() + 24.0, card.top() + 26.0),
            Align2::LEFT_CENTER,
            "Keyboard shortcuts",
            font(19.0, true),
            c.ink,
        );
        let sections: &[(&str, &[(&str, &str)])] = &[
            (
                "CARDS",
                &[
                    ("Rename selected card", "F2 / double-click"),
                    ("Open card actions", "Right-click"),
                    ("Add a subtask", "Tab"),
                    ("Add a task at the same level", "Enter"),
                    ("Check / uncheck a card", "Space"),
                    ("Delete selected card", "Delete / Backspace"),
                    ("Move selection", "Arrow keys"),
                ],
            ),
            (
                "BOARD & VIEW",
                &[
                    ("Pan the board", "Drag empty space"),
                    ("Zoom", "Scroll / pinch"),
                    ("Tidy the branches", "L"),
                    ("Fit board to screen", "F"),
                    ("Search cards", "Ctrl K"),
                    ("Undo / redo", "Ctrl Z / Ctrl Shift Z"),
                    ("Add a task anywhere", "Double-click canvas"),
                ],
            ),
        ];
        let mut y = card.top() + 66.0;
        for (section, rows) in sections {
            painter.text(
                Pos2::new(card.left() + 24.0, y),
                Align2::LEFT_CENTER,
                *section,
                font(9.0, true),
                c.muted,
            );
            y += 22.0;
            for (label, keys) in rows.iter() {
                painter.text(
                    Pos2::new(card.left() + 28.0, y),
                    Align2::LEFT_CENTER,
                    *label,
                    font(12.0, false),
                    c.ink_soft,
                );
                let key_rect = Rect::from_min_size(
                    Pos2::new(card.right() - 28.0 - 160.0, y - 11.0),
                    Vec2::new(160.0, 22.0),
                );
                painter.text(
                    Pos2::new(key_rect.right(), key_rect.center().y),
                    Align2::RIGHT_CENTER,
                    *keys,
                    font(10.5, false),
                    c.muted,
                );
                y += 29.0;
            }
            y += 6.0;
        }
        let (_, confirm) = modal_buttons(card);
        let hover = ctx.input(|i| i.pointer.hover_pos());
        draw_modal_button(
            painter,
            confirm,
            "Got it",
            true,
            false,
            hover.map(|p| confirm.contains(p)).unwrap_or(false),
            c,
        );
    }

    fn finish_frame(&mut self, ctx: &egui::Context) {
        self.refresh_search();
        if self.view_dirty && self.view_saved_at.elapsed() > Duration::from_millis(600) {
            self.save_board();
        }
        if self.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }
}

impl eframe::App for MindleApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let colors = self.colors();
        self.ensure_theme(ctx, &colors);

        let top = self.show_topbar(ctx, &colors);
        if self.modal.is_none() && self.editing.is_none() {
            if top.undo {
                self.undo();
            }
            if top.redo {
                self.redo();
            }
            if top.tidy {
                self.tidy_board();
            }
            if top.theme {
                self.theme_dark = !self.theme_dark;
                self.theme_ready = false;
                self.save_settings();
            }
            if top.menu {
                self.menu_open = !self.menu_open;
                if self.menu_open {
                    self.color_open = false;
                }
            }
        }

        self.show_canvas(ctx, &colors);
        self.finish_frame(ctx);
    }
}

fn apply_visuals(ctx: &egui::Context, c: &Colors, dark: bool) {
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.dark_mode = dark;
    visuals.panel_fill = c.bg;
    visuals.window_fill = c.card;
    visuals.extreme_bg_color = c.card;
    visuals.faint_bg_color = c.hover;
    visuals.override_text_color = Some(c.ink);
    visuals.selection.bg_fill = alpha(c.accent, 70);
    visuals.selection.stroke = Stroke::new(1.0_f32, c.accent);
    visuals.widgets.noninteractive.bg_fill = c.card;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, c.ink);
    visuals.widgets.inactive.bg_fill = c.card;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, c.ink_soft);
    visuals.widgets.hovered.bg_fill = c.hover;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, c.ink);
    visuals.widgets.active.bg_fill = c.accent_soft;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, c.ink);
    visuals.window_stroke = Stroke::new(1.0_f32, c.line);
    visuals.window_rounding = Rounding::same(14.0);
    visuals.menu_rounding = Rounding::same(13.0);
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.text_styles.insert(egui::TextStyle::Body, font(13.5, false));
        style.text_styles.insert(egui::TextStyle::Button, font(13.0, true));
        style.text_styles.insert(egui::TextStyle::Small, font(10.5, false));
        style.text_styles.insert(egui::TextStyle::Heading, font(20.0, true));
        style.text_styles.insert(egui::TextStyle::Monospace, font(12.0, false));
    });
}

fn load_brand_texture(ctx: &egui::Context) -> TextureHandle {
    let bytes = include_bytes!("../assets/mindle_icon.png");
    if let Ok(image) = image::load_from_memory(bytes) {
        let rgba = image.to_rgba8();
        let (w, h) = rgba.dimensions();
        let color_image = egui::ColorImage::from_rgba_unmultiplied(
            [w as usize, h as usize],
            rgba.as_raw(),
        );
        return ctx.load_texture("brand", color_image, TextureOptions::LINEAR);
    }
    ctx.load_texture(
        "brand",
        egui::ColorImage::example(),
        TextureOptions::LINEAR,
    )
}

fn app_dir() -> PathBuf {
    if let Some(base) = std::env::var_os("APPDATA") {
        PathBuf::from(base).join("Mindle")
    } else {
        PathBuf::from(".mindle")
    }
}

fn board_path() -> PathBuf {
    app_dir().join("board.json")
}

fn settings_path() -> PathBuf {
    app_dir().join("settings.json")
}

fn load_settings() -> Settings {
    let path = settings_path();
    if let Ok(text) = std::fs::read_to_string(path) {
        if let Ok(settings) = serde_json::from_str::<Settings>(&text) {
            return settings;
        }
    }
    Settings::default()
}

fn load_board_from_disk() -> Result<Option<(Board, Option<ViewData>, bool)>, String> {
    let path = board_path();
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let file: SaveFile = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let view = file.view;
    let all_at_origin = file.nodes.values().all(|n| n.x == 0.0 && n.y == 0.0);
    let board = Board::from_save_file(file)?;
    Ok(Some((board, view, all_at_origin)))
}

fn layout_galley(
    ctx: &egui::Context,
    text: &str,
    size: f32,
    semibold: bool,
    color: Color32,
    wrap: f32,
    strike: Option<Stroke>,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = wrap;
    job.append(
        text,
        0.0,
        egui::TextFormat {
            font_id: font(size, semibold),
            color,
            strikethrough: strike.unwrap_or(Stroke::NONE),
            ..Default::default()
        },
    );
    ctx.fonts(|fonts| fonts.layout_job(job))
}

fn layout_size(ctx: &egui::Context, text: &str, size: f32, semibold: bool, wrap: f32) -> Vec2 {
    layout_galley(ctx, text, size, semibold, Color32::WHITE, wrap, None)
        .rect
        .size()
}

fn match_alpha(color: Color32, dim: f32) -> Color32 {
    scale_alpha(color, dim)
}

fn edge_points(parent: Rect, child: Rect) -> Vec<Pos2> {
    let pcx = parent.center().x;
    let pcy = parent.center().y;
    let ccx = child.center().x;
    let ccy = child.center().y;
    let dx = ccx - pcx;
    let dy = ccy - pcy;
    let (start, end) = if dx.abs() >= dy.abs() * 0.92 {
        let dir = if dx >= 0.0 { 1.0 } else { -1.0 };
        (
            Pos2::new(if dir > 0.0 { parent.right() } else { parent.left() }, pcy),
            Pos2::new(if dir > 0.0 { child.left() } else { child.right() }, ccy),
        )
    } else {
        let dir = if dy >= 0.0 { 1.0 } else { -1.0 };
        (
            Pos2::new(pcx, if dir > 0.0 { parent.bottom() } else { parent.top() }),
            Pos2::new(ccx, if dir > 0.0 { child.top() } else { child.bottom() }),
        )
    };
    let mut points = Vec::with_capacity(25);
    if (end.x - start.x).abs() >= (end.y - start.y).abs() {
        let mid = (start.x + end.x) * 0.5;
        for i in 0..=24 {
            let t = i as f32 / 24.0;
            let mt = 1.0 - t;
            let x = mt * mt * mt * start.x
                + 3.0 * mt * mt * t * mid
                + 3.0 * mt * t * t * mid
                + t * t * t * end.x;
            let y = mt * mt * mt * start.y
                + 3.0 * mt * mt * t * start.y
                + 3.0 * mt * t * t * end.y
                + t * t * t * end.y;
            points.push(Pos2::new(x, y));
        }
    } else {
        let mid = (start.y + end.y) * 0.5;
        for i in 0..=24 {
            let t = i as f32 / 24.0;
            let mt = 1.0 - t;
            let x = mt * mt * mt * start.x
                + 3.0 * mt * mt * t * start.x
                + 3.0 * mt * t * t * end.x
                + t * t * t * end.x;
            let y = mt * mt * mt * start.y
                + 3.0 * mt * mt * t * mid
                + 3.0 * mt * t * t * mid
                + t * t * t * end.y;
            points.push(Pos2::new(x, y));
        }
    }
    points
}

fn draw_dashed(painter: &egui::Painter, points: &[Pos2], stroke: Stroke, dash: f32, gap: f32) {
    let mut draw = true;
    let mut remaining = dash;
    for pair in points.windows(2) {
        let mut start = pair[0];
        let end = pair[1];
        let mut length = (end - start).length();
        while length > 0.0 {
            let step = remaining.min(length);
            let dir = (end - start).normalized();
            let next = start + dir * step;
            if draw {
                painter.line_segment([start, next], stroke);
            }
            start = next;
            length -= step;
            remaining -= step;
            if remaining <= 0.0001 {
                draw = !draw;
                remaining = if draw { dash } else { gap };
            }
        }
    }
}

fn draw_progress_bar(
    painter: &egui::Painter,
    rect: Rect,
    stats: (usize, usize),
    color: Color32,
    _muted: Color32,
    gradient: bool,
    dim: f32,
) {
    painter.rect_filled(rect, Rounding::same(rect.height() * 0.5), Color32::from_rgba_unmultiplied(128, 128, 128, 42));
    let (total, done) = (stats.0.max(1), stats.1);
    let pct = (done as f32 / total as f32).clamp(0.0, 1.0);
    if pct <= 0.0 {
        return;
    }
    let fill = Rect::from_min_size(rect.min, Vec2::new(rect.width() * pct, rect.height()));
    if gradient {
        let colors = [
            Color32::from_rgb(0xef, 0x6f, 0x5e),
            Color32::from_rgb(0xe2, 0xa0, 0x3f),
            Color32::from_rgb(0x57, 0xa7, 0x73),
        ];
        let segments = 30;
        for i in 0..segments {
            let a = i as f32 / segments as f32;
            let b = (i + 1) as f32 / segments as f32;
            let col = if a < 0.5 {
                mix(colors[0], colors[1], a * 2.0)
            } else {
                mix(colors[1], colors[2], (a - 0.5) * 2.0)
            };
            painter.rect_filled(
                Rect::from_min_max(
                    Pos2::new(fill.left() + fill.width() * a, fill.top()),
                    Pos2::new(fill.left() + fill.width() * b, fill.bottom()),
                ),
                Rounding::same(fill.height() * 0.5),
                scale_alpha(col, dim),
            );
        }
    } else {
        painter.rect_filled(fill, Rounding::same(fill.height() * 0.5), scale_alpha(color, dim * 0.85));
    }
}

fn draw_ring(painter: &egui::Painter, rect: Rect, pct: f32, c: &Colors) {
    let center = rect.center();
    let radius = rect.width() * 0.42;
    painter.circle_stroke(center, radius, Stroke::new(4.0_f32, c.ring_bg));
    if pct <= 0.0 {
        return;
    }
    let steps = 64;
    let start = -std::f32::consts::FRAC_PI_2;
    let sweep = std::f32::consts::TAU * pct.clamp(0.0, 1.0);
    let colors = [
        Color32::from_rgb(0xef, 0x6f, 0x5e),
        Color32::from_rgb(0xe2, 0xa0, 0x3f),
        Color32::from_rgb(0x57, 0xa7, 0x73),
    ];
    for i in 0..steps {
        let a0 = start + sweep * (i as f32 / steps as f32);
        let a1 = start + sweep * ((i + 1) as f32 / steps as f32);
        let t = i as f32 / steps as f32;
        let col = if t < 0.5 {
            mix(colors[0], colors[1], t * 2.0)
        } else {
            mix(colors[1], colors[2], (t - 0.5) * 2.0)
        };
        painter.line_segment(
            [
                center + Vec2::new(a0.cos(), a0.sin()) * radius,
                center + Vec2::new(a1.cos(), a1.sin()) * radius,
            ],
            Stroke::new(4.0_f32, col),
        );
    }
}

fn draw_kbd(painter: &egui::Painter, rect: Rect, text: &str, c: &Colors) {
    painter.rect_filled(rect, Rounding::same(5.0), c.bg);
    painter.rect_stroke(rect, Rounding::same(5.0), Stroke::new(1.0_f32, c.line));
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font(9.0, true),
        c.muted,
    );
}

fn top_action(
    ui: &mut Ui,
    rect: Rect,
    id: &str,
    icon: Icon,
    enabled: bool,
    c: &Colors,
    tooltip: &str,
) -> bool {
    let response = ui.interact(rect, Id::new(id), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && response.hovered();
    if hovered {
        ui.painter().rect_filled(rect, Rounding::same(9.0), c.hover);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    theme::draw_icon(
        ui.painter(),
        icon,
        Rect::from_center_size(rect.center(), Vec2::splat(17.0)),
        if enabled {
            if hovered { c.ink } else { c.muted }
        } else {
            scale_alpha(c.muted, 0.35)
        },
    );
    let clicked = enabled && response.clicked();
    response.on_hover_text(tooltip);
    clicked
}

fn draw_plain_icon_button(
    painter: &egui::Painter,
    rect: Rect,
    icon: Icon,
    enabled: bool,
    hovered: bool,
    c: &Colors,
) {
    if hovered {
        painter.rect_filled(rect, Rounding::same(9.0), c.hover);
    }
    theme::draw_icon(
        painter,
        icon,
        Rect::from_center_size(rect.center(), Vec2::splat(17.0)),
        if enabled {
            if hovered { c.ink } else { c.muted }
        } else {
            scale_alpha(c.muted, 0.35)
        },
    );
}

fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    danger: bool,
    c: &Colors,
    tooltip: &str,
) -> bool {
    let width = if label.is_empty() { 30.0 } else { 46.0 };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    let hovered = response.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect, Rounding::same(8.0), if danger { c.danger_soft } else { c.hover });
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    theme::draw_icon(
        ui.painter(),
        icon,
        Rect::from_center_size(rect.center(), Vec2::splat(14.0)),
        if danger { c.danger } else if hovered { c.ink } else { c.ink_soft },
    );
    let clicked = response.clicked();
    response.on_hover_text(tooltip);
    clicked
}

fn dock_button(
    ui: &mut Ui,
    c: &Colors,
    interactive: bool,
    label: &str,
    icon: Icon,
    width: f32,
    danger: bool,
    tip: &str,
) -> (Rect, bool) {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::new(width, 32.0),
        if interactive { Sense::click() } else { Sense::hover() },
    );
    let hovered = interactive && response.hovered();
    if hovered {
        ui.painter().rect_filled(
            rect,
            Rounding::same(9.0),
            if danger { c.danger_soft } else { c.hover },
        );
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    theme::draw_icon(
        ui.painter(),
        icon,
        Rect::from_center_size(
            if label.is_empty() {
                rect.center()
            } else {
                Pos2::new(rect.left() + 15.0, rect.center().y)
            },
            Vec2::splat(14.0),
        ),
        if danger {
            c.danger
        } else if hovered {
            c.ink
        } else {
            c.ink_soft
        },
    );
    if !label.is_empty() {
        ui.painter().text(
            Pos2::new(rect.left() + 26.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font(11.5, true),
            if danger { c.danger } else { c.ink_soft },
        );
    }
    let clicked = interactive && response.clicked();
    if !tip.is_empty() {
        response.on_hover_text(tip);
    }
    (rect, clicked)
}

fn zoom_text_button(ui: &mut Ui, text: &str, c: &Colors) -> bool {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(49.0, 30.0), Sense::click());
    if response.hovered() {
        ui.painter().rect_filled(rect, Rounding::same(8.0), c.hover);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        font(10.5, true),
        if response.hovered() { c.ink } else { c.muted },
    );
    response.clicked()
}

fn menu_item(
    ui: &mut Ui,
    c: &Colors,
    icon: Icon,
    label: &str,
    shortcut: Option<&str>,
    danger: bool,
    action: &mut Option<&'static str>,
    id: &'static str,
) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 32.0), Sense::click());
    let hovered = response.hovered();
    if hovered {
        ui.painter()
            .rect_filled(rect, Rounding::same(9.0), if danger { c.danger_soft } else { c.hover });
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    theme::draw_icon(
        ui.painter(),
        icon,
        Rect::from_center_size(Pos2::new(rect.left() + 16.0, rect.center().y), Vec2::splat(15.0)),
        if danger { c.danger } else if hovered { c.ink } else { c.muted },
    );
    ui.painter().text(
        Pos2::new(rect.left() + 29.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font(12.5, true),
        if danger { c.danger } else { c.ink_soft },
    );
    if let Some(shortcut) = shortcut {
        ui.painter().text(
            Pos2::new(rect.right() - 9.0, rect.center().y),
            Align2::RIGHT_CENTER,
            shortcut,
            font(9.5, false),
            c.muted,
        );
    }
    if response.clicked() {
        *action = Some(id);
    }
}

fn menu_separator(ui: &mut Ui, c: &Colors) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 9.0), Sense::hover());
    ui.painter().line_segment(
        [Pos2::new(rect.left() + 7.0, rect.center().y), Pos2::new(rect.right() - 7.0, rect.center().y)],
        Stroke::new(1.0_f32, c.line),
    );
}

fn modal_buttons(card: Rect) -> (Rect, Rect) {
    let button_w = 116.0;
    let gap = 8.0;
    let y = card.bottom() - 54.0;
    let confirm = Rect::from_min_size(
        Pos2::new(card.right() - 24.0 - button_w, y),
        Vec2::new(button_w, 34.0),
    );
    let cancel = confirm.translate(Vec2::new(-gap - button_w, 0.0));
    (cancel, confirm)
}

fn draw_modal_button(
    painter: &egui::Painter,
    rect: Rect,
    label: &str,
    primary: bool,
    danger: bool,
    hovered: bool,
    c: &Colors,
) {
    let fill = if primary {
        if danger {
            if hovered { mix(c.danger, Color32::WHITE, 0.08) } else { c.danger }
        } else {
            if hovered { mix(c.ink, Color32::WHITE, 0.08) } else { c.ink }
        }
    } else if hovered {
        c.hover
    } else {
        c.card
    };
    painter.rect_filled(rect, Rounding::same(9.0), fill);
    if !primary {
        painter.rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.0_f32, c.line_strong));
    }
    let text = if primary {
        if danger {
            Color32::WHITE
        } else {
            c.bg
        }
    } else {
        c.ink
    };
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font(12.0, true),
        text,
    );
}
