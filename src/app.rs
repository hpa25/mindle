use crate::bridge;
use crate::ideas::{IdeaBoard, IdeaSaveFile, IDEA_BASE_HEIGHT, IDEA_WIDTH};
use crate::model::{clamp, clean_text, is_hex, Board, SaveFile, ViewData, PALETTE};
use crate::notes::{self, NotesBoard};
use crate::theme::{self, alpha, font, hex, mix, scale_alpha, Colors, Icon};
use crate::versioning::{self, VersionEntry, VersionStatus};
use eframe::egui::{
    self, Align2, Color32, Id, Key, Margin, Modifiers, Order, PointerButton, Pos2, Rect, Rounding,
    Sense, Stroke, TextEdit, TextureHandle, TextureOptions, Ui, Vec2,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const H_GAP: f32 = 64.0;
const V_GAP: f32 = 22.0;
const BRANCH_GAP: f32 = 34.0;
const HEADER_H: f32 = 64.0;
const NEW_W: f32 = 190.0;
const NEW_H: f32 = 58.0;
const SEARCH_ID: &str = "mindle-search";
const IDEA_INSPECTOR_W: f32 = 286.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Workspace {
    Tasks,
    Ideas,
    Notes,
}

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
    link: bool,
    rename: bool,
    color: bool,
    delete: bool,
}

impl Default for DockClick {
    fn default() -> Self {
        Self {
            child: false,
            sibling: false,
            link: false,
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

#[derive(Default)]
struct IdeaHitTest {
    body: Option<String>,
    link: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct TopbarClick {
    undo: bool,
    redo: bool,
    tidy: bool,
    theme: bool,
    menu: bool,
    workspace: Option<Workspace>,
}

#[derive(Clone, Debug)]
enum HistoryAction {
    Commit,
    Refresh,
    OpenFolder,
    Restore(VersionEntry),
}

#[derive(Clone, Debug, Deserialize)]
struct AgentPlanInput {
    #[serde(default)]
    project: Option<String>,
    #[serde(default)]
    tasks: Vec<AgentTaskInput>,
    #[serde(default)]
    ideas: Vec<AgentIdeaInput>,
    #[serde(default)]
    notes: Option<Vec<AgentNoteInput>>,
}

#[derive(Clone, Debug, Deserialize)]
struct AgentTaskInput {
    #[serde(default)]
    id: Option<String>,
    title: String,
    #[serde(default)]
    done: bool,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    children: Vec<AgentTaskInput>,
}

#[derive(Clone, Debug, Deserialize)]
struct AgentIdeaInput {
    #[serde(default)]
    id: Option<String>,
    title: String,
    #[serde(default)]
    note: String,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    links: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct AgentNoteInput {
    #[serde(default)]
    #[allow(dead_code)]
    id: Option<String>,
    title: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    color: Option<String>,
    #[serde(default)]
    pinned: bool,
}

pub struct MindleApp {
    board: Board,
    history: Vec<Board>,
    future: Vec<Board>,
    idea_board: IdeaBoard,
    idea_history: Vec<IdeaBoard>,
    idea_future: Vec<IdeaBoard>,
    notes_board: NotesBoard,
    notes_history: Vec<NotesBoard>,
    notes_future: Vec<NotesBoard>,
    notes_focus_title: bool,
    workspace: Workspace,
    task_view: View,
    idea_view: View,
    startup_idea_view: Option<ViewData>,
    ideas_need_layout: bool,
    idea_sizes: HashMap<String, Vec2>,
    idea_hovered: Option<String>,
    idea_editing: Option<EditState>,
    idea_edit_rect: Rect,
    link_source: Option<String>,
    history_open: bool,
    history_status: Option<VersionStatus>,
    bridge: Option<bridge::BridgeHandle>,
    bridge_last_publish: Instant,
    bridge_last_snapshot: String,
    agents_open: bool,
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
        let loaded_ideas = load_ideas_from_disk();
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

        let mut idea_board = IdeaBoard::seed();
        let mut startup_idea_view = None;
        let mut ideas_need_layout = true;
        match loaded_ideas {
            Ok(Some((saved, view, all_at_origin))) => {
                idea_board = saved;
                startup_idea_view = view;
                ideas_need_layout = all_at_origin;
            }
            Ok(None) => {}
            Err(err) => {
                let message = match startup_error {
                    Some(existing) => format!("{existing} {err}"),
                    None => err,
                };
                startup_error = Some(message);
            }
        }

        let bridge = bridge::start(&app_dir().join("bridge.json")).ok();

        let loaded_notes = load_notes_from_disk();
        let mut notes_board = NotesBoard::seed();
        match loaded_notes {
            Ok(Some(saved)) => notes_board = saved,
            Ok(None) => {}
            Err(err) => {
                let message = match startup_error {
                    Some(existing) => format!("{existing} {err}"),
                    None => err,
                };
                startup_error = Some(message);
            }
        }

        let mut app = Self {
            board,
            history: Vec::new(),
            future: Vec::new(),
            idea_board,
            idea_history: Vec::new(),
            idea_future: Vec::new(),
            notes_board,
            notes_history: Vec::new(),
            notes_future: Vec::new(),
            notes_focus_title: false,
            workspace: Workspace::Tasks,
            task_view: View {
                pan: Vec2::ZERO,
                zoom: 1.0,
            },
            idea_view: View {
                pan: Vec2::ZERO,
                zoom: 1.0,
            },
            startup_idea_view,
            ideas_need_layout,
            idea_sizes: HashMap::new(),
            idea_hovered: None,
            idea_editing: None,
            idea_edit_rect: Rect::NOTHING,
            link_source: None,
            history_open: false,
            history_status: None,
            bridge,
            bridge_last_publish: Instant::now(),
            bridge_last_snapshot: String::new(),
            agents_open: false,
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
                text: "Use the top-bar switcher for Tasks, Ideas and Notes. ? shows all shortcuts."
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
        let view = if self.workspace == Workspace::Tasks {
            self.view
        } else {
            self.task_view
        };
        ViewData {
            x: view.pan.x,
            y: view.pan.y,
            scale: view.zoom,
        }
    }

    fn idea_view_data(&self) -> ViewData {
        let view = if self.workspace == Workspace::Ideas {
            self.view
        } else {
            self.idea_view
        };
        ViewData {
            x: view.pan.x,
            y: view.pan.y,
            scale: view.zoom,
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

    fn save_ideas(&mut self) {
        match self.idea_board.to_json(Some(self.idea_view_data())) {
            Ok(json) => {
                let path = ideas_path();
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Err(err) = std::fs::write(&path, json) {
                    self.toast(format!("Could not save ideas: {err}"));
                } else {
                    self.view_saved_at = Instant::now();
                    self.view_dirty = false;
                }
            }
            Err(err) => self.toast(format!("Could not serialize ideas: {err}")),
        }
    }

    fn save_notes(&mut self) {
        match self.notes_board.to_json() {
            Ok(json) => {
                let path = notes_path();
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Err(err) = std::fs::write(&path, json) {
                    self.toast(format!("Could not save notes: {err}"));
                }
            }
            Err(err) => self.toast(format!("Could not serialize notes: {err}")),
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

    fn record_task_history(&mut self) {
        self.history.push(self.board.clone());
        if self.history.len() > 80 {
            self.history.remove(0);
        }
        self.future.clear();
    }

    fn record_idea_history(&mut self) {
        self.idea_history.push(self.idea_board.clone());
        if self.idea_history.len() > 80 {
            self.idea_history.remove(0);
        }
        self.idea_future.clear();
    }

    fn record_notes_history(&mut self) {
        self.notes_history.push(self.notes_board.clone());
        if self.notes_history.len() > 80 {
            self.notes_history.remove(0);
        }
        self.notes_future.clear();
    }

    fn record_history(&mut self) {
        match self.workspace {
            Workspace::Tasks => self.record_task_history(),
            Workspace::Ideas => self.record_idea_history(),
            Workspace::Notes => self.record_notes_history(),
        }
    }

    fn undo(&mut self) {
        match self.workspace {
            Workspace::Tasks => {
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
            Workspace::Ideas => {
                if self.idea_history.is_empty() {
                    return;
                }
                self.commit_idea_edit(false);
                let previous = self.idea_history.pop().unwrap();
                self.idea_future.push(self.idea_board.clone());
                self.idea_board = previous;
                if let Some(id) = &self.selected {
                    if !self.idea_board.nodes.contains_key(id) {
                        self.selected = None;
                    }
                }
                self.idea_editing = None;
                self.link_source = None;
                self.save_ideas();
            }
            Workspace::Notes => {
                if self.notes_history.is_empty() {
                    return;
                }
                let previous = self.notes_history.pop().unwrap();
                self.notes_future.push(self.notes_board.clone());
                self.notes_board = previous;
                self.save_notes();
            }
        }
    }

    fn redo(&mut self) {
        match self.workspace {
            Workspace::Tasks => {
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
            Workspace::Ideas => {
                if self.idea_future.is_empty() {
                    return;
                }
                self.commit_idea_edit(false);
                let next = self.idea_future.pop().unwrap();
                self.idea_history.push(self.idea_board.clone());
                self.idea_board = next;
                if let Some(id) = &self.selected {
                    if !self.idea_board.nodes.contains_key(id) {
                        self.selected = None;
                    }
                }
                self.idea_editing = None;
                self.link_source = None;
                self.save_ideas();
            }
            Workspace::Notes => {
                if self.notes_future.is_empty() {
                    return;
                }
                let next = self.notes_future.pop().unwrap();
                self.notes_history.push(self.notes_board.clone());
                self.notes_board = next;
                self.save_notes();
            }
        }
    }

    fn refresh_search(&mut self) {
        let marker = match self.workspace {
            Workspace::Tasks => "tasks:",
            Workspace::Ideas => "ideas:",
            Workspace::Notes => "notes:",
        };
        let cache_key = format!("{marker}{}", self.search);
        if cache_key == self.last_search {
            return;
        }
        self.last_search = cache_key;
        let query = self.search.trim().to_lowercase();
        self.search_hits = if query.is_empty() {
            Vec::new()
        } else {
            match self.workspace {
                Workspace::Tasks => {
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
                }
                Workspace::Ideas => {
                    let mut hits: Vec<String> = self
                        .idea_board
                        .nodes
                        .values()
                        .filter(|node| {
                            node.text.to_lowercase().contains(&query)
                                || node.note.to_lowercase().contains(&query)
                        })
                        .map(|node| node.id.clone())
                        .collect();
                    hits.sort_by(|a, b| {
                        let ta = self
                            .idea_board
                            .node(a)
                            .map(|n| n.text.to_lowercase())
                            .unwrap_or_default();
                        let tb = self
                            .idea_board
                            .node(b)
                            .map(|n| n.text.to_lowercase())
                            .unwrap_or_default();
                        ta.cmp(&tb)
                    });
                    hits
                }
                Workspace::Notes => {
                    let mut hits: Vec<String> = self
                        .notes_board
                        .notes
                        .values()
                        .filter(|note| {
                            note.title.to_lowercase().contains(&query)
                                || note.body.to_lowercase().contains(&query)
                        })
                        .map(|note| note.id.clone())
                        .collect();
                    hits.sort_by(|a, b| {
                        let ta = self
                            .notes_board
                            .note(a)
                            .map(|n| n.title.to_lowercase())
                            .unwrap_or_default();
                        let tb = self
                            .notes_board
                            .note(b)
                            .map(|n| n.title.to_lowercase())
                            .unwrap_or_default();
                        ta.cmp(&tb)
                    });
                    hits
                }
            }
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
        match self.workspace {
            Workspace::Tasks => self.selected = Some(id.clone()),
            Workspace::Ideas => self.selected = Some(id.clone()),
            Workspace::Notes => self.notes_board.select(&id),
        }
        match self.workspace {
            Workspace::Tasks => self.center_node(&id, None, None),
            Workspace::Ideas => self.center_idea(&id, None, None),
            Workspace::Notes => {}
        }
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
        if self.history_open {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                self.history_open = false;
            }
            return;
        }
        if self.agents_open {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                self.agents_open = false;
            }
            return;
        }

        if self.editing.is_some() {
            self.handle_edit_keys(ctx);
            return;
        }
        if self.idea_editing.is_some() {
            self.handle_idea_edit_keys(ctx);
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

        if self.workspace == Workspace::Ideas {
            self.handle_idea_shortcuts(ctx);
            return;
        }
        if self.workspace == Workspace::Notes {
            self.handle_notes_shortcuts(ctx);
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
            if ctx.input(|i| i.key_pressed(Key::Num1)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num1));
                self.switch_workspace(Workspace::Tasks);
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::Num2)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num2));
                self.switch_workspace(Workspace::Ideas);
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::Num3)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num3));
                self.switch_workspace(Workspace::Notes);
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
        if self.modal.is_some() || self.history_open || self.agents_open {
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
                    if self.workspace == Workspace::Ideas {
                        "IDEA MINDMAP"
                    } else if self.workspace == Workspace::Notes {
                        "PROJECT NOTES"
                    } else {
                        "TO-DO MINDMAP"
                    },
                    font(8.5, true),
                    c.muted,
                );

                // Workspace switcher.
                let switch_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 174.0, rect.top() + 15.0),
                    Vec2::new(204.0, 34.0),
                );
                painter.rect_filled(switch_rect, Rounding::same(10.0), c.card);
                painter.rect_stroke(
                    switch_rect,
                    Rounding::same(10.0),
                    Stroke::new(1.0_f32, c.line),
                );
                let third = switch_rect.width() / 3.0;
                for (index, (label, workspace)) in [
                    ("Tasks", Workspace::Tasks),
                    ("Ideas", Workspace::Ideas),
                    ("Notes", Workspace::Notes),
                ]
                .iter()
                .enumerate()
                {
                    let tab_rect = Rect::from_min_size(
                        Pos2::new(switch_rect.left() + third * index as f32, switch_rect.top()),
                        Vec2::new(third, switch_rect.height()),
                    );
                    let selected = self.workspace == *workspace;
                    let response = if interactive {
                        ui.interact(
                            tab_rect,
                            Id::new(("workspace-tab", index)),
                            Sense::click(),
                        )
                    } else {
                        ui.interact(
                            tab_rect,
                            Id::new(("workspace-tab-disabled", index)),
                            Sense::hover(),
                        )
                    };
                    if selected {
                        painter.rect_filled(
                            tab_rect.shrink(3.0),
                            Rounding::same(8.0),
                            c.ink,
                        );
                    } else if response.hovered() {
                        painter.rect_filled(
                            tab_rect.shrink(3.0),
                            Rounding::same(8.0),
                            c.hover,
                        );
                    }
                    painter.text(
                        tab_rect.center(),
                        Align2::CENTER_CENTER,
                        *label,
                        font(11.0, selected),
                        if selected { c.bg } else { c.muted },
                    );
                    if response.clicked() && !selected {
                        click.workspace = Some(*workspace);
                    }
                }

                // Search field.
                let search_w = (rect.width() - 780.0).clamp(200.0, 360.0);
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
                            .hint_text(match self.workspace {
                                Workspace::Tasks => "Find a task...",
                                Workspace::Ideas => "Find an idea...",
                                Workspace::Notes => "Find a note...",
                            })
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
                        match self.workspace {
                            Workspace::Tasks => "Find a task...".to_string(),
                            Workspace::Ideas => "Find an idea...".to_string(),
                            Workspace::Notes => "Find a note...".to_string(),
                        }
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
                    if top_action(ui, undo_rect, "undo-action", Icon::Undo, self.can_undo(), c, "Undo (Ctrl Z)") {
                        click.undo = true;
                    }
                    if top_action(ui, redo_rect, "redo-action", Icon::Redo, self.can_redo(), c, "Redo (Ctrl Shift Z)") {
                        click.redo = true;
                    }
                    painter.line_segment(
                        [
                            Pos2::new(sep2, top + 7.0),
                            Pos2::new(sep2, top + button - 7.0),
                        ],
                        Stroke::new(1.0_f32, c.line),
                    );
                    if top_action(ui, tidy_rect, "tidy-action", Icon::Layout, self.workspace != Workspace::Notes, c, "Tidy layout (L)") {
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
                    draw_plain_icon_button(&painter, tidy_rect, Icon::Layout, self.workspace != Workspace::Notes, false, c);
                    draw_plain_icon_button(&painter, theme_rect, if self.theme_dark { Icon::Sun } else { Icon::Moon }, true, false, c);
                    draw_plain_icon_button(&painter, menu_rect, Icon::More, true, false, c);
                }
                let _ = ui;
            });
        click
    }

    fn show_canvas(&mut self, ctx: &egui::Context, c: &Colors) {
        if self.workspace == Workspace::Notes {
            self.show_notes_canvas(ctx, c);
            return;
        }
        if self.workspace == Workspace::Ideas {
            self.show_idea_canvas(ctx, c);
            return;
        }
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
        if !ctx.input(|i| i.pointer.any_pressed()) || self.modal.is_some() || self.history_open || self.agents_open {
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
        if self.modal.is_some() || self.history_open || self.agents_open {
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
        let hit = match self.workspace {
            Workspace::Tasks => self.hit_test(pos).body,
            Workspace::Ideas => self.idea_hit_test(pos).body,
            Workspace::Notes => None,
        };
        if let Some(id) = hit {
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
        if self.modal.is_some() || self.workspace == Workspace::Notes {
            self.zoom_rect = Rect::NOTHING;
            return;
        }
        let mut click_out = false;
        let mut click_in = false;
        let mut click_fit = false;
        let mut click_reset = false;
        let mut rect = Rect::NOTHING;
        let anchor = if self.workspace == Workspace::Ideas {
            Vec2::new(-(IDEA_INSPECTOR_W + 14.0), -22.0)
        } else {
            Vec2::new(-22.0, -22.0)
        };
        egui::Area::new(Id::new("zoom"))
            .anchor(Align2::RIGHT_BOTTOM, anchor)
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
            match self.workspace {
                Workspace::Tasks => self.fit_view(),
                Workspace::Ideas => self.fit_idea_view(),
                Workspace::Notes => {}
            }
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
                        if self.workspace == Workspace::Notes {
                            menu_item(ui, c, Icon::Plus, "New note", Some("Ctrl N"), false, &mut action, "note-new");
                        } else {
                            menu_item(
                                ui,
                                c,
                                Icon::Layout,
                                if self.workspace == Workspace::Ideas { "Tidy ideas" } else { "Tidy layout" },
                                Some("L"),
                                false,
                                &mut action,
                                "tidy",
                            );
                        }
                        menu_item(ui, c, Icon::Branch, "Version history...", None, false, &mut action, "history");
                        menu_item(ui, c, Icon::Sparkle, "Connect agents...", None, false, &mut action, "agents");
                        menu_separator(ui, c);
                        if self.workspace == Workspace::Notes {
                            menu_item(ui, c, Icon::Download, "Export notes...", None, false, &mut action, "export-notes");
                            menu_item(ui, c, Icon::Upload, "Import notes...", None, false, &mut action, "import-notes");
                        } else if self.workspace == Workspace::Ideas {
                            menu_item(ui, c, Icon::Download, "Export ideas...", None, false, &mut action, "export-ideas");
                            menu_item(ui, c, Icon::Upload, "Import ideas...", None, false, &mut action, "import-ideas");
                        } else {
                            menu_item(ui, c, Icon::Download, "Export board...", None, false, &mut action, "export");
                            menu_item(ui, c, Icon::Upload, "Import board...", None, false, &mut action, "import");
                        }
                        menu_separator(ui, c);
                        menu_item(ui, c, Icon::Keyboard, "Keyboard shortcuts", Some("?"), false, &mut action, "help");
                        if self.workspace == Workspace::Notes {
                            menu_item(ui, c, Icon::Sparkle, "Load starter notes", None, false, &mut action, "starter-notes");
                        } else if self.workspace == Workspace::Ideas {
                            menu_item(ui, c, Icon::Sparkle, "Load starter ideas", None, false, &mut action, "starter-ideas");
                            menu_item(ui, c, Icon::Trash, "Clear ideas", None, true, &mut action, "clear-ideas");
                        } else {
                            menu_item(ui, c, Icon::Sparkle, "Load starter board", None, false, &mut action, "starter");
                            menu_item(ui, c, Icon::Trash, "Clear board", None, true, &mut action, "clear");
                        }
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
                "tidy" => match self.workspace {
                    Workspace::Tasks => self.tidy_board(),
                    Workspace::Ideas => self.tidy_ideas(),
                    Workspace::Notes => {}
                },
                "history" => self.open_history(),
                "agents" => {
                    self.agents_open = true;
                    self.history_open = false;
                }
                "note-new" => self.add_note(),
                "export-notes" => self.export_notes(),
                "import-notes" => self.import_notes(),
                "starter-notes" => self.load_starter_notes(),
                "export" => self.export_board(),
                "import" => self.import_board(),
                "export-ideas" => self.export_ideas(),
                "import-ideas" => self.import_ideas(),
                "help" => self.open_modal(ModalKind::Help, ctx),
                "starter" => self.open_modal(ModalKind::Starter, ctx),
                "starter-ideas" => self.load_starter_ideas(),
                "clear" => self.open_modal(ModalKind::Clear, ctx),
                "clear-ideas" => self.clear_ideas(),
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
                            let current = match self.workspace {
                                Workspace::Tasks => self
                                    .selected
                                    .as_deref()
                                    .and_then(|id| self.board.node(id))
                                    .and_then(|n| n.color.clone()),
                                Workspace::Ideas => self
                                    .selected
                                    .as_deref()
                                    .and_then(|id| self.idea_board.node(id))
                                    .and_then(|n| n.color.clone()),
                                Workspace::Notes => self
                                    .notes_board
                                    .selected_note()
                                    .and_then(|n| n.color.clone()),
                            };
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
                match self.workspace {
                    Workspace::Tasks => {
                        let current = self.board.node(&id).and_then(|n| n.color.clone());
                        if current != color {
                            self.record_history();
                            self.board.set_color(&id, color.as_deref());
                            self.save_board();
                        }
                    }
                    Workspace::Ideas => {
                        let current = self.idea_board.node(&id).and_then(|n| n.color.clone());
                        if current != color {
                            self.record_history();
                            self.idea_board.set_color(&id, color.as_deref());
                            self.save_ideas();
                        }
                    }
                    Workspace::Notes => {
                        if let Some(note) = self.notes_board.selected_note() {
                            if note.color != color {
                                self.record_notes_history();
                                self.notes_board.set_color(&id, color.as_deref());
                                self.save_notes();
                            }
                        }
                    }
                }
            }
        }
    }

    fn show_context_menu(&mut self, ctx: &egui::Context, c: &Colors) {
        if self.workspace == Workspace::Ideas {
            self.show_idea_context_menu(ctx, c);
            return;
        }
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
            ModalKind::Help => (560.0, 640.0),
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
                "TASKS & IDEAS",
                &[
                    ("Rename selected", "F2 / double-click"),
                    ("Add subtask / connected idea", "Tab"),
                    ("Add task / free idea", "Enter"),
                    ("New note", "Ctrl N"),
                    ("Check / uncheck a task", "Space"),
                    ("Connect two ideas", "Link button"),
                    ("Delete selected", "Delete / Backspace"),
                    ("Move selection", "Arrow keys"),
                ],
            ),
            (
                "BOARD & VIEW",
                &[
                    ("Pan the canvas", "Drag empty space"),
                    ("Zoom", "Scroll / pinch"),
                    ("Tidy the canvas", "L"),
                    ("Fit canvas to screen", "F"),
                    ("Search cards or ideas", "Ctrl K"),
                    ("Undo / redo", "Ctrl Z / Ctrl Shift Z"),
                    ("Switch Tasks / Ideas / Notes", "Ctrl 1 / 2 / 3"),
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
            match self.workspace {
                Workspace::Tasks => self.save_board(),
                Workspace::Ideas => self.save_ideas(),
                Workspace::Notes => self.save_notes(),
            }
        }
        if self.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if self.bridge.is_some() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }
}

impl MindleApp {
    fn switch_workspace(&mut self, workspace: Workspace) {
        if self.workspace == workspace {
            return;
        }
        match self.workspace {
            Workspace::Tasks => self.task_view = self.view,
            Workspace::Ideas => self.idea_view = self.view,
            Workspace::Notes => {}
        }
        self.workspace = workspace;
        self.view = match workspace {
            Workspace::Tasks => self.task_view,
            Workspace::Ideas => self.idea_view,
            Workspace::Notes => self.view,
        };
        self.selected = None;
        self.hovered_node = None;
        self.idea_hovered = None;
        self.editing = None;
        self.idea_editing = None;
        self.link_source = None;
        self.notes_focus_title = false;
        self.context_menu = None;
        self.color_open = false;
        self.menu_open = false;
        self.search_hits.clear();
        self.last_search.clear();
        self.refresh_search();
        if workspace == Workspace::Ideas
            && self.startup_idea_view.is_none()
            && self.ideas_need_layout
        {
            self.fit_pending = true;
        }
        self.save_board();
        self.save_ideas();
        self.save_notes();
    }

    fn can_undo(&self) -> bool {
        match self.workspace {
            Workspace::Tasks => !self.history.is_empty(),
            Workspace::Ideas => !self.idea_history.is_empty(),
            Workspace::Notes => !self.notes_history.is_empty(),
        }
    }

    fn can_redo(&self) -> bool {
        match self.workspace {
            Workspace::Tasks => !self.future.is_empty(),
            Workspace::Ideas => !self.idea_future.is_empty(),
            Workspace::Notes => !self.notes_future.is_empty(),
        }
    }

    fn add_idea(&mut self, linked_to: Option<&str>, at: Option<Pos2>) {
        self.commit_idea_edit(false);
        let world = at.unwrap_or_else(|| {
            if let Some(parent) = linked_to {
                if let Some(node) = self.idea_board.node(parent) {
                    return Pos2::new(node.x + IDEA_WIDTH + 92.0, node.y + 8.0);
                }
            }
            if let Some(selected) = self.selected.as_deref() {
                if let Some(node) = self.idea_board.node(selected) {
                    return Pos2::new(node.x, node.y + 156.0);
                }
            }
            self.screen_to_world(self.canvas_rect.center())
        });
        self.record_history();
        let id = self.idea_board.create_node("New idea", world.x, world.y);
        if let Some(parent) = linked_to {
            self.idea_board.add_link(parent, &id);
        }
        self.selected = Some(id.clone());
        self.idea_editing = Some(EditState {
            id: id.clone(),
            buffer: "New idea".into(),
            original: "New idea".into(),
            is_new: true,
            focus_requested: true,
        });
        self.save_ideas();
        self.reveal_idea(&id);
    }

    fn delete_selected_idea(&mut self) {
        let Some(id) = self.selected.clone() else {
            return;
        };
        if !self.idea_board.nodes.contains_key(&id) {
            self.selected = None;
            return;
        }
        self.record_history();
        self.idea_board.delete_node(&id);
        self.selected = None;
        self.idea_editing = None;
        self.link_source = None;
        self.save_ideas();
        self.toast("Idea deleted");
    }

    fn start_idea_edit(&mut self, id: &str) {
        let Some(node) = self.idea_board.node(id) else {
            return;
        };
        let text = node.text.clone();
        if self.view.zoom < 0.55 {
            self.center_idea(id, None, Some(0.85));
        }
        self.idea_editing = Some(EditState {
            id: id.to_string(),
            buffer: text.clone(),
            original: text,
            is_new: false,
            focus_requested: true,
        });
    }

    fn commit_idea_edit(&mut self, add_child: bool) {
        let Some(edit) = self.idea_editing.take() else {
            return;
        };
        let text = clean_text(&edit.buffer);
        if text != edit.original {
            self.idea_board.rename(&edit.id, &text);
            self.save_ideas();
        }
        if add_child {
            self.add_idea(Some(&edit.id), None);
        }
    }

    fn cancel_idea_edit(&mut self) {
        self.idea_editing = None;
    }

    fn handle_idea_edit_keys(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            self.cancel_idea_edit();
            return;
        }
        let tab = ctx.input(|i| i.key_pressed(Key::Tab) && !i.modifiers.shift);
        let enter = ctx.input(|i| i.key_pressed(Key::Enter));
        if tab {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
            self.commit_idea_edit(true);
        } else if enter {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            self.commit_idea_edit(false);
        }
    }

    fn handle_idea_shortcuts(&mut self, ctx: &egui::Context) {
        if self.history_open {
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
            if ctx.input(|i| i.key_pressed(Key::Num1)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num1));
                self.switch_workspace(Workspace::Tasks);
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::Num2)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num2));
                self.switch_workspace(Workspace::Ideas);
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::Num3)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num3));
                self.switch_workspace(Workspace::Notes);
                return;
            }
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            if self.link_source.is_some() {
                self.link_source = None;
            } else if self.menu_open {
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
            if let Some(id) = self.selected.clone() {
                self.add_idea(Some(&id), None);
            }
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Enter)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
            self.add_idea(None, None);
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)) {
            ctx.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::Delete);
                i.consume_key(Modifiers::NONE, Key::Backspace);
            });
            self.delete_selected_idea();
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::F2)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F2));
            if let Some(id) = self.selected.clone() {
                self.start_idea_edit(&id);
            }
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::L)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::L));
            self.tidy_ideas();
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::F)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F));
            self.fit_idea_view();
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
                self.navigate_idea(dir);
                return;
            }
        }
    }

    fn navigate_idea(&mut self, direction: f32) {
        let Some(from_id) = self.selected.clone() else {
            return;
        };
        let Some(from) = self.idea_board.node(&from_id) else {
            return;
        };
        let from_size = self.idea_size(&from_id);
        let fcx = from.x + from_size.x * 0.5;
        let fcy = from.y + from_size.y * 0.5;
        let mut best: Option<(String, f32)> = None;
        for (id, node) in &self.idea_board.nodes {
            if id == &from_id {
                continue;
            }
            let size = self.idea_size(id);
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
            self.reveal_idea(&id);
        }
    }

    fn compute_idea_sizes(&self, ctx: &egui::Context) -> HashMap<String, Vec2> {
        let mut sizes = HashMap::new();
        for (id, node) in &self.idea_board.nodes {
            let title_h = layout_size(ctx, &node.text, 14.0, true, IDEA_WIDTH - 44.0)
                .y
                .max(18.0);
            let note_h = if node.note.trim().is_empty() {
                0.0
            } else {
                layout_size(ctx, &node.note, 10.5, false, IDEA_WIDTH - 40.0)
                    .y
                    .min(56.0)
                    + 7.0
            };
            let height = (IDEA_BASE_HEIGHT + note_h + (title_h - 18.0).max(0.0)).min(176.0);
            sizes.insert(id.clone(), Vec2::new(IDEA_WIDTH, height));
        }
        sizes
    }

    fn idea_size(&self, id: &str) -> Vec2 {
        self.idea_sizes
            .get(id)
            .copied()
            .unwrap_or(Vec2::new(IDEA_WIDTH, IDEA_BASE_HEIGHT))
    }

    fn idea_screen_rect(&self, id: &str) -> Option<Rect> {
        let node = self.idea_board.node(id)?;
        let size = self.idea_size(id);
        Some(self.screen_rect_for(Pos2::new(node.x, node.y), size))
    }

    fn idea_link_rect(&self, card: Rect) -> Rect {
        Rect::from_center_size(
            Pos2::new(card.right() - 17.0 * self.view.zoom, card.center().y),
            Vec2::splat(22.0 * self.view.zoom),
        )
    }

    fn idea_draw_order(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.idea_board.nodes.keys().cloned().collect();
        ids.sort_by(|a, b| {
            let na = self.idea_board.node(a);
            let nb = self.idea_board.node(b);
            let ya = na.map(|n| n.y).unwrap_or(0.0);
            let yb = nb.map(|n| n.y).unwrap_or(0.0);
            let xa = na.map(|n| n.x).unwrap_or(0.0);
            let xb = nb.map(|n| n.x).unwrap_or(0.0);
            ya.total_cmp(&yb)
                .then_with(|| xa.total_cmp(&xb))
                .then_with(|| a.cmp(b))
        });
        if let Some(selected) = self.selected.as_deref() {
            if let Some(pos) = ids.iter().position(|id| id == selected) {
                let id = ids.remove(pos);
                ids.push(id);
            }
        }
        ids
    }

    fn idea_hit_test(&self, pointer: Pos2) -> IdeaHitTest {
        let mut hit = IdeaHitTest::default();
        for id in self.idea_draw_order().iter().rev() {
            let Some(rect) = self.idea_screen_rect(id) else {
                continue;
            };
            if self.idea_link_rect(rect).expand(4.0).contains(pointer) {
                hit.link = Some(id.clone());
                hit.body = Some(id.clone());
                return hit;
            }
            if rect.expand(2.0).contains(pointer) {
                hit.body = Some(id.clone());
                return hit;
            }
        }
        hit
    }

    fn idea_hit_test_hover(&self, ctx: &egui::Context) -> Option<String> {
        let pos = ctx.input(|i| i.pointer.hover_pos())?;
        if !self.canvas_rect.contains(pos) || self.popup_rects_contain(pos) || self.history_open {
            return None;
        }
        self.idea_hit_test(pos).body
    }

    fn handle_idea_canvas_input(&mut self, ctx: &egui::Context) {
        if self.modal.is_some() || self.history_open || self.agents_open {
            return;
        }
        let Some(pointer) = ctx.input(|i| i.pointer.interact_pos()) else {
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
            if self.idea_editing.is_some() {
                if self.idea_edit_rect.contains(pointer) {
                    return;
                }
                self.commit_idea_edit(false);
            }
            self.pointer_pressed_in_canvas = true;
            self.press_origin = pointer;
            let double = ctx.input(|i| i.pointer.button_double_clicked(PointerButton::Primary));
            let hit = self.idea_hit_test(pointer);
            if double {
                if let Some(id) = hit.body.clone() {
                    if hit.link.is_none() {
                        self.start_idea_edit(&id);
                        self.drag = Drag::None;
                        return;
                    }
                } else {
                    let world = self.screen_to_world(pointer);
                    self.add_idea(None, Some(world));
                    self.drag = Drag::None;
                    return;
                }
            }
            if let Some(source) = self.link_source.clone() {
                if let Some(target) = hit.body.clone() {
                    if target != source {
                        self.record_history();
                        if self.idea_board.add_link(&source, &target) {
                            self.save_ideas();
                            self.toast("Ideas connected");
                        }
                    }
                    self.selected = Some(target);
                    self.link_source = None;
                    self.drag = Drag::None;
                    return;
                }
                self.link_source = None;
                self.drag = Drag::None;
                return;
            }
            if let Some(id) = hit.link.clone() {
                self.selected = Some(id.clone());
                self.link_source = Some(id);
                self.toast("Click another idea to connect");
                self.drag = Drag::None;
                return;
            }
            if let Some(id) = hit.body.clone() {
                self.selected = Some(id.clone());
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                self.drag = Drag::Node {
                    id,
                    moved: false,
                };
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
                        self.idea_board.move_node(&id, dx, dy);
                        self.mark_view_dirty();
                    }
                    Drag::None => {}
                }
            }
        }

        if released {
            if let Drag::Node { moved, .. } = self.drag {
                if moved {
                    self.save_ideas();
                }
            } else if let Drag::Pan { moved } = self.drag {
                if !moved && self.pointer_pressed_in_canvas {
                    if self.idea_hit_test(pointer).body.is_none() {
                        self.selected = None;
                    }
                }
                if moved {
                    self.save_ideas();
                }
            }
            self.drag = Drag::None;
            self.pointer_pressed_in_canvas = false;
        }

        if over_canvas {
            match self.drag {
                Drag::Node { .. } | Drag::Pan { .. } => {
                    ctx.set_cursor_icon(egui::CursorIcon::Grabbing)
                }
                Drag::None => {}
            }
            if let Some(id) = self.idea_hovered.clone() {
                if let Some(rect) = self.idea_screen_rect(&id) {
                    if self.idea_link_rect(rect).contains(pointer) {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                }
            }
        }
    }

    fn paint_idea_edges(&self, painter: &egui::Painter, c: &Colors) {
        let searching = !self.search.trim().is_empty();
        for (id, node) in &self.idea_board.nodes {
            for link in &node.links {
                if id.as_str() >= link.as_str() {
                    continue;
                }
                let (Some(a), Some(b)) = (self.idea_screen_rect(id), self.idea_screen_rect(link))
                else {
                    continue;
                };
                let matched = searching && (self.is_hit(id) || self.is_hit(link));
                if searching && !matched {
                    continue;
                }
                let base = node
                    .color
                    .as_deref()
                    .map(hex)
                    .unwrap_or(c.accent);
                let highlighted = self.link_source.as_deref() == Some(id)
                    || self.link_source.as_deref() == Some(link.as_str())
                    || self.selected.as_deref() == Some(id.as_str())
                    || self.selected.as_deref() == Some(link.as_str());
                let stroke = if highlighted {
                    Stroke::new(2.4_f32, alpha(base, 220))
                } else {
                    Stroke::new(1.7_f32, alpha(base, if searching { 170 } else { 105 }))
                };
                let points = edge_points(a, b);
                painter.add(egui::Shape::line(points.clone(), stroke));
                if let Some(mid) = points.get(points.len() / 2) {
                    painter.circle_filled(*mid, 2.3, alpha(base, 160));
                }
            }
        }
    }

    fn paint_idea_nodes(&self, painter: &egui::Painter, ctx: &egui::Context, c: &Colors) {
        let searching = !self.search.trim().is_empty();
        for id in self.idea_draw_order() {
            let Some(node) = self.idea_board.node(&id) else {
                continue;
            };
            let Some(rect) = self.idea_screen_rect(&id) else {
                continue;
            };
            let selected = self.selected.as_deref() == Some(id.as_str());
            let hovered = self.idea_hovered.as_deref() == Some(id.as_str());
            let z = self.view.zoom.max(0.35);
            let hit = !searching || self.is_hit(&id);
            let color = node.color.as_deref().map(hex).unwrap_or(c.accent);
            let dim = searching && !hit;
            let fill = if dim {
                mix(c.bg, c.card, 0.52)
            } else if selected {
                mix(c.card, color, 0.07)
            } else if hovered {
                mix(c.card, c.hover, 0.55)
            } else {
                c.card
            };
            let title_color = if dim { alpha(c.ink, 70) } else { c.ink };
            let note_color = if dim { alpha(c.muted, 70) } else { c.muted };
            painter.rect_filled(
                rect.translate(Vec2::new(0.0, 3.0 * z)).expand(1.0 * z),
                Rounding::same(16.0 * z),
                Color32::from_rgba_unmultiplied(0, 0, 0, 18),
            );
            painter.rect_filled(rect, Rounding::same(15.0 * z), fill);
            let stroke = if selected {
                Stroke::new(1.9_f32 * z, color)
            } else if hovered {
                Stroke::new(1.3_f32 * z, c.line_strong)
            } else {
                Stroke::new(1.0_f32 * z, c.card_line)
            };
            painter.rect_stroke(rect, Rounding::same(15.0 * z), stroke);
            painter.circle_filled(
                Pos2::new(rect.left() + 17.0 * z, rect.top() + 18.0 * z),
                4.2 * z,
                if dim { alpha(color, 80) } else { color },
            );
            let title_rect = Rect::from_min_max(
                Pos2::new(rect.left() + 30.0 * z, rect.top() + 12.0 * z),
                Pos2::new(rect.right() - 34.0 * z, rect.top() + 40.0 * z),
            );
            let title = layout_galley(
                ctx,
                &node.text,
                14.0 * z,
                true,
                title_color,
                title_rect.width().max(40.0),
                None,
            );
            let title_h = title.rect.height().max(18.0 * z);
            painter.galley(title_rect.min, title, title_color);
            if !node.note.trim().is_empty() {
                let note_rect = Rect::from_min_max(
                    Pos2::new(rect.left() + 18.0 * z, rect.top() + 18.0 * z + title_h),
                    Pos2::new(rect.right() - 36.0 * z, rect.bottom() - 18.0 * z),
                );
                if note_rect.height() > 4.0 {
                    let note = layout_galley(
                        ctx,
                        &node.note,
                        10.5 * z,
                        false,
                        note_color,
                        note_rect.width().max(40.0),
                        None,
                    );
                    painter.with_clip_rect(note_rect).galley(
                        note_rect.min,
                        note,
                        note_color,
                    );
                }
            }
            if !node.links.is_empty() {
                painter.text(
                    Pos2::new(rect.left() + 18.0 * z, rect.bottom() - 12.0 * z),
                    Align2::LEFT_CENTER,
                    format!("{} link{}", node.links.len(), if node.links.len() == 1 { "" } else { "s" }),
                    font(9.0 * z, false),
                    if dim { alpha(c.muted, 80) } else { c.muted },
                );
            }
            let link_rect = self.idea_link_rect(rect);
            let is_source = self.link_source.as_deref() == Some(id.as_str());
            painter.circle_filled(
                link_rect.center(),
                10.0 * z,
                if is_source {
                    color
                } else if link_rect.contains(ctx.input(|i| i.pointer.hover_pos()).unwrap_or(Pos2::ZERO))
                {
                    color
                } else {
                    mix(c.card, c.bg, 0.35)
                },
            );
            painter.circle_stroke(
                link_rect.center(),
                10.0 * z,
                Stroke::new(1.0_f32 * z, if is_source { color } else { c.line_strong }),
            );
            theme::draw_icon(
                painter,
                Icon::Branch,
                Rect::from_center_size(link_rect.center(), Vec2::splat(11.0 * z)),
                if is_source { Color32::WHITE } else { color },
            );
        }
    }

    fn show_idea_editor(&mut self, ui: &mut Ui, ctx: &egui::Context, edit: &EditState, c: &Colors) {
        let Some(rect) = self.idea_screen_rect(&edit.id) else {
            return;
        };
        let zoom = self.view.zoom.max(0.45);
        let edit_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 28.0 * zoom, rect.top() + 10.0 * zoom),
            Vec2::new(
                (rect.width() - 58.0 * zoom).max(80.0),
                (26.0 * zoom).max(22.0),
            ),
        );
        self.idea_edit_rect = edit_rect;
        ui.painter()
            .rect_filled(edit_rect.expand(3.0), Rounding::same(5.0), c.card);
        ui.painter().rect_stroke(
            edit_rect.expand(3.0),
            Rounding::same(5.0),
            Stroke::new(1.0_f32, c.line),
        );
        let response = ui.put(
            edit_rect,
            TextEdit::singleline(&mut self.idea_editing.as_mut().unwrap().buffer)
                .id(Id::new(("idea-edit", edit.id.clone())))
                .frame(false)
                .font(font(14.0 * zoom, true))
                .text_color(c.ink)
                .hint_text(if edit.is_new { "Idea name..." } else { "" })
                .margin(Vec2::new(0.0, 1.0)),
        );
        if let Some(state) = &mut self.idea_editing {
            if state.focus_requested {
                response.request_focus();
                state.focus_requested = false;
            }
        }
        if response.lost_focus()
            && !ctx.input(|i| i.key_pressed(Key::Escape))
            && !ctx.input(|i| i.key_pressed(Key::Enter))
        {
            self.commit_idea_edit(false);
        }
    }

    fn center_idea(&mut self, id: &str, canvas: Option<Rect>, zoom: Option<f32>) {
        let Some(node) = self.idea_board.node(id) else {
            return;
        };
        let area = canvas.unwrap_or(self.canvas_rect);
        let size = self.idea_size(id);
        let z = zoom.map(|z| clamp(z, 0.2, 2.6)).unwrap_or(self.view.zoom);
        self.view.zoom = z;
        self.view.pan = area.size() * 0.5 - (Pos2::new(node.x, node.y) + size * 0.5).to_vec2() * z;
        self.mark_view_dirty();
    }

    fn reveal_idea(&mut self, id: &str) {
        let Some(rect) = self.idea_screen_rect(id) else {
            return;
        };
        let visible = self.canvas_rect.shrink(70.0);
        if !visible.contains_rect(rect) {
            self.center_idea(id, None, None);
        }
    }

    fn fit_idea_view(&mut self) {
        if self.idea_board.nodes.is_empty() {
            self.view.pan = self.canvas_rect.size() * 0.5;
            self.view.zoom = 1.0;
            self.mark_view_dirty();
            return;
        }
        let mut min = Pos2::new(f32::INFINITY, f32::INFINITY);
        let mut max = Pos2::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
        for id in self.idea_board.nodes.keys() {
            let Some(node) = self.idea_board.node(id) else {
                continue;
            };
            let size = self.idea_size(id);
            min.x = min.x.min(node.x);
            min.y = min.y.min(node.y);
            max.x = max.x.max(node.x + size.x);
            max.y = max.y.max(node.y + size.y);
        }
        if !min.x.is_finite() || !min.y.is_finite() || !max.x.is_finite() || !max.y.is_finite() {
            return;
        }
        let bounds = Rect::from_min_max(min, max);
        let available = self.canvas_rect.shrink2(Vec2::new(80.0, 140.0));
        let scale = (available.width() / bounds.width().max(1.0))
            .min(available.height() / bounds.height().max(1.0))
            .clamp(0.2, 1.35);
        self.view.zoom = scale;
        self.view.pan = available.center().to_vec2()
            - bounds.center().to_vec2() * scale;
        self.mark_view_dirty();
    }

    fn compute_idea_tidy(&self) -> HashMap<String, Pos2> {
        let mut positions = HashMap::new();
        if self.idea_board.nodes.is_empty() {
            return positions;
        }
        let seed = self
            .idea_board
            .nodes
            .values()
            .max_by(|a, b| {
                a.links
                    .len()
                    .cmp(&b.links.len())
                    .then_with(|| b.id.cmp(&a.id))
            })
            .map(|n| n.id.clone())
            .unwrap_or_default();
        let mut levels: HashMap<String, usize> = HashMap::new();
        let mut order: Vec<Vec<String>> = Vec::new();
        levels.insert(seed.clone(), 0);
        let mut queue = VecDeque::new();
        queue.push_back(seed.clone());
        while let Some(current) = queue.pop_front() {
            let depth = levels[&current];
            if order.len() <= depth {
                order.resize_with(depth + 1, Vec::new);
            }
            order[depth].push(current.clone());
            for link in self.idea_board.linked_ids(&current) {
                if !levels.contains_key(&link) {
                    levels.insert(link.clone(), depth + 1);
                    queue.push_back(link);
                }
            }
        }
        positions.insert(seed.clone(), Pos2::new(0.0, 0.0));
        let mut max_y = 0.0_f32;
        for depth in 1..order.len() {
            let ids = &order[depth];
            if ids.is_empty() {
                continue;
            }
            let radius = 350.0 + (depth as f32 - 1.0) * 310.0;
            let start = -std::f32::consts::FRAC_PI_2 + depth as f32 * 0.32;
            for (i, id) in ids.iter().enumerate() {
                let angle = start + std::f32::consts::TAU * i as f32 / ids.len() as f32;
                let pos = Pos2::new(
                    angle.cos() * radius - IDEA_WIDTH * 0.5,
                    angle.sin() * radius - IDEA_BASE_HEIGHT * 0.5,
                );
                max_y = max_y.max(pos.y);
                positions.insert(id.clone(), pos);
            }
        }
        let mut extras: Vec<String> = self
            .idea_board
            .nodes
            .keys()
            .filter(|id| !positions.contains_key(*id))
            .cloned()
            .collect();
        extras.sort();
        let start_y = max_y + 220.0;
        for (i, id) in extras.iter().enumerate() {
            let col = i % 4;
            let row = i / 4;
            positions.insert(
                id.clone(),
                Pos2::new(
                    (col as f32 - 1.5) * (IDEA_WIDTH + 54.0),
                    start_y + row as f32 * 188.0,
                ),
            );
        }
        positions
    }

    fn tidy_ideas(&mut self) {
        if self.idea_board.nodes.is_empty() {
            return;
        }
        self.record_history();
        let positions = self.compute_idea_tidy();
        for (id, pos) in positions {
            if let Some(node) = self.idea_board.node_mut(&id) {
                node.x = pos.x;
                node.y = pos.y;
            }
        }
        self.fit_pending = true;
        self.save_ideas();
        self.toast("Ideas tidied");
    }

    fn show_idea_stats(&mut self, ctx: &egui::Context, c: &Colors) {
        if ctx.screen_rect().width() < 1120.0 {
            self.progress_rect = Rect::NOTHING;
            return;
        }
        let total = self.idea_board.len();
        let links = self.idea_board.link_count();
        let title = if self.idea_board.is_empty() {
            "No ideas yet".to_string()
        } else {
            format!("{total} idea{}", if total == 1 { "" } else { "s" })
        };
        let sub = if total == 0 {
            "Double-click the canvas to start.".to_string()
        } else if links == 0 {
            "Connect two ideas to give the board shape.".to_string()
        } else {
            format!("{links} connection{}", if links == 1 { "" } else { "s" })
        };
        let mut rect = Rect::NOTHING;
        egui::Area::new(Id::new("idea-stats"))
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
                            let (icon_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                            ui.painter()
                                .circle_filled(icon_rect.center(), 18.0, c.accent_soft);
                            theme::draw_icon(
                                ui.painter(),
                                Icon::Branch,
                                Rect::from_center_size(icon_rect.center(), Vec2::splat(18.0)),
                                c.accent,
                            );
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(
                                    egui::RichText::new("IDEATION")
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

    fn show_idea_dock(&mut self, ctx: &egui::Context, c: &Colors) {
        if self.modal.is_some() || self.history_open {
            self.dock_rect = Rect::NOTHING;
            return;
        }
        let Some(selected) = self.selected.clone() else {
            self.dock_rect = Rect::NOTHING;
            self.color_open = false;
            return;
        };
        let Some(node) = self.idea_board.node(&selected) else {
            self.dock_rect = Rect::NOTHING;
            return;
        };
        let name = node.text.clone();
        let dot = node.color.as_deref().map(hex).unwrap_or(c.accent);
        let interactive = self.idea_editing.is_none() && self.modal.is_none();
        let mut click = DockClick::default();
        let mut color_rect = Rect::NOTHING;
        let mut rect = Rect::NOTHING;
        egui::Area::new(Id::new("idea-dock"))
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
                            let (name_rect, _) =
                                ui.allocate_exact_size(Vec2::new(190.0, 32.0), Sense::hover());
                            ui.painter().circle_filled(
                                Pos2::new(name_rect.left() + 5.0, name_rect.center().y),
                                4.0,
                                dot,
                            );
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
                                "Idea",
                                Icon::Plus,
                                62.0,
                                false,
                                "Add a connected idea (Tab)",
                            );
                            if clicked {
                                click.child = true;
                            }
                            let (_, clicked) = dock_button(
                                ui,
                                c,
                                interactive,
                                "Free",
                                Icon::Plus,
                                58.0,
                                false,
                                "Add a free idea (Enter)",
                            );
                            if clicked {
                                click.sibling = true;
                            }
                            let (_, clicked) = dock_button(
                                ui,
                                c,
                                interactive,
                                "Link",
                                Icon::Branch,
                                58.0,
                                false,
                                "Connect to another idea",
                            );
                            if clicked {
                                click.link = true;
                            }
                            let (_, clicked) = dock_button(
                                ui,
                                c,
                                interactive,
                                "",
                                Icon::Pencil,
                                34.0,
                                false,
                                "Rename idea (F2)",
                            );
                            if clicked {
                                click.rename = true;
                            }
                            let (color_r, clicked) = dock_button(
                                ui,
                                c,
                                interactive,
                                "",
                                Icon::Palette,
                                34.0,
                                false,
                                "Idea color",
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
                                "Delete idea (Delete)",
                            );
                            if clicked {
                                click.delete = true;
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
            self.add_idea(Some(&selected), None);
            return;
        }
        if click.sibling {
            self.add_idea(None, None);
            return;
        }
        if click.link {
            self.link_source = Some(selected);
            self.toast("Click another idea to connect");
            return;
        }
        if click.rename {
            self.start_idea_edit(&selected);
            return;
        }
        if click.color {
            self.menu_open = false;
            self.color_open = !self.color_open;
            return;
        }
        if click.delete {
            self.delete_selected_idea();
        }
    }

    fn show_idea_inspector(&mut self, ui: &mut Ui, c: &Colors) {
        ui.spacing_mut().item_spacing.y = 7.0;
        ui.label(
            egui::RichText::new("IDEA DETAILS")
                .font(font(9.0, true))
                .color(c.muted),
        );
        let Some(id) = self.selected.clone() else {
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Select an idea")
                    .font(font(18.0, true))
                    .color(c.ink),
            );
            ui.label(
                egui::RichText::new(
                    "Click a node to edit its title, notes, color and connections. Double-click empty canvas to add an idea.",
                )
                .font(font(11.5, false))
                .color(c.muted),
            );
            ui.add_space(10.0);
            if ui.button("Add an idea").clicked() {
                self.add_idea(None, None);
            }
            return;
        };
        let Some(node) = self.idea_board.node(&id).cloned() else {
            self.selected = None;
            return;
        };
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Title")
                    .font(font(9.5, true))
                    .color(c.muted),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(format!("{} links", node.links.len()))
                        .font(font(9.0, false))
                        .color(c.muted),
                );
            });
        });
        let mut title = node.text.clone();
        let title_resp = ui.add(
            TextEdit::singleline(&mut title)
                .desired_width(f32::INFINITY)
                .font(font(15.0, true))
                .text_color(c.ink)
                .margin(Vec2::new(6.0, 5.0)),
        );
        if title_resp.gained_focus() {
            self.record_history();
        }
        if title_resp.changed() {
            self.idea_board.rename(&id, &title);
            self.save_ideas();
        }
        ui.add_space(4.0);
        ui.label(
            egui::RichText::new("Notes")
                .font(font(9.5, true))
                .color(c.muted),
        );
        let mut note = node.note.clone();
        let note_resp = ui.add(
            TextEdit::multiline(&mut note)
                .desired_width(f32::INFINITY)
                .desired_rows(6)
                .font(font(11.5, false))
                .text_color(c.ink_soft)
                .hint_text("Context, questions, next steps...")
                .margin(Vec2::new(6.0, 6.0)),
        );
        if note_resp.gained_focus() {
            self.record_history();
        }
        if note_resp.changed() {
            self.idea_board.set_note(&id, &note);
            self.save_ideas();
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Color")
                    .font(font(9.5, true))
                    .color(c.muted),
            );
            let current = node.color.clone();
            let mut chosen: Option<Option<String>> = None;
            let inherit = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
            ui.painter()
                .circle_filled(inherit.0.center(), 9.0, c.card);
            ui.painter()
                .circle_stroke(inherit.0.center(), 9.0, Stroke::new(1.0_f32, c.line));
            ui.painter().line_segment(
                [
                    inherit.0.center() + Vec2::new(-6.0, 6.0),
                    inherit.0.center() + Vec2::new(6.0, -6.0),
                ],
                Stroke::new(1.5_f32, c.danger),
            );
            if inherit.1.clicked() {
                chosen = Some(None);
            }
            for swatch in PALETTE.iter() {
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                let color = hex(swatch.hex);
                ui.painter().circle_filled(rect.center(), 9.0, color);
                if current.as_deref() == Some(swatch.hex) {
                    ui.painter()
                        .circle_stroke(rect.center(), 11.0, Stroke::new(1.4_f32, c.ink));
                }
                if resp.clicked() {
                    chosen = Some(Some(swatch.hex.to_string()));
                }
            }
            if let Some(color) = chosen {
                self.record_history();
                self.idea_board.set_color(&id, color.as_deref());
                self.save_ideas();
            }
        });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button("Connect").clicked() {
                self.link_source = Some(id.clone());
                self.toast("Click another idea to connect");
            }
            if ui.button("Rename").clicked() {
                self.start_idea_edit(&id);
            }
        });

        ui.separator();
        ui.label(
            egui::RichText::new("CONNECTIONS")
                .font(font(9.0, true))
                .color(c.muted),
        );
        if node.links.is_empty() {
            ui.label(
                egui::RichText::new("No connections yet.")
                    .font(font(10.5, false))
                    .color(c.muted),
            );
        } else {
            let mut remove: Option<String> = None;
            let mut jump: Option<String> = None;
            for link in &node.links {
                let label = self
                    .idea_board
                    .node(link)
                    .map(|n| n.text.clone())
                    .unwrap_or_else(|| "Untitled".into());
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Label::new(
                                egui::RichText::new(label)
                                    .font(font(10.5, false))
                                    .color(c.ink_soft),
                            )
                            .sense(Sense::click()),
                        )
                        .clicked()
                    {
                        jump = Some(link.clone());
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("×").on_hover_text("Remove connection").clicked() {
                            remove = Some(link.clone());
                        }
                    });
                });
            }
            if let Some(link) = jump {
                self.selected = Some(link.clone());
                self.center_idea(&link, None, None);
            }
            if let Some(link) = remove {
                self.record_history();
                self.idea_board.remove_link(&id, &link);
                self.save_ideas();
            }
        }

        ui.add_space(6.0);
        if ui
            .add(
                egui::Button::new(
                    egui::RichText::new("Delete idea")
                        .font(font(11.0, true))
                        .color(c.danger),
                )
                .fill(c.danger_soft),
            )
            .clicked()
        {
            self.delete_selected_idea();
        }
    }

    fn show_idea_canvas(&mut self, ctx: &egui::Context, c: &Colors) {
        egui::SidePanel::right("idea-inspector")
            .exact_width(IDEA_INSPECTOR_W)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(c.header)
                    .inner_margin(Margin::symmetric(16.0, 18.0)),
            )
            .show(ctx, |ui| self.show_idea_inspector(ui, c));

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(c.bg))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                self.canvas_rect = rect;
                self.idea_sizes = self.compute_idea_sizes(ctx);

                if self.ideas_need_layout {
                    let positions = self.compute_idea_tidy();
                    for (id, pos) in positions {
                        if let Some(node) = self.idea_board.node_mut(&id) {
                            node.x = pos.x;
                            node.y = pos.y;
                        }
                    }
                    self.ideas_need_layout = false;
                    if self.startup_idea_view.is_none() {
                        self.fit_pending = true;
                    }
                }
                if let Some(view) = self.startup_idea_view.take() {
                    if view.scale.is_finite()
                        && view.scale > 0.0
                        && view.x.is_finite()
                        && view.y.is_finite()
                    {
                        self.view = View {
                            pan: Vec2::new(view.x, view.y),
                            zoom: clamp(view.scale, 0.2, 2.6),
                        };
                    }
                    self.fit_pending = false;
                }
                if self.fit_pending {
                    self.fit_idea_view();
                    self.fit_pending = false;
                }
                if !self.started {
                    self.started = true;
                    self.save_board();
                    self.save_ideas();
                }

                self.handle_global_keys(ctx);
                self.close_popups_on_press(ctx);
                self.handle_context_menu_open(ctx);
                self.refresh_search();

                let painter = ui.painter().clone();
                painter.rect_filled(rect, 0.0, c.bg);
                self.paint_dots(&painter, rect, c);

                self.idea_hovered = self.idea_hit_test_hover(ctx);
                if self.idea_hovered.is_some() {
                    ctx.set_cursor_icon(egui::CursorIcon::Grab);
                }
                self.handle_idea_canvas_input(ctx);
                self.paint_idea_edges(&painter, c);
                self.paint_idea_nodes(&painter, ctx, c);

                if let Some(edit) = self.idea_editing.clone() {
                    self.show_idea_editor(ui, ctx, &edit, c);
                }
                let _ = ui.allocate_rect(rect, Sense::hover());
            });

        self.show_idea_stats(ctx, c);
        self.show_idea_dock(ctx, c);
        self.show_zoom(ctx, c);
        self.show_menu(ctx, c);
        self.show_color_popup(ctx, c);
        self.show_context_menu(ctx, c);
        self.show_toast(ctx, c);
        self.show_modal(ctx, c);
    }

    fn open_history(&mut self) {
        self.history_open = true;
        self.history_status = Some(versioning::status(&app_dir()));
    }

    fn show_history_window(&mut self, ctx: &egui::Context, c: &Colors) {
        if !self.history_open {
            return;
        }
        if self.history_status.is_none() {
            self.history_status = Some(versioning::status(&app_dir()));
        }
        let Some(status) = self.history_status.clone() else {
            return;
        };
        let mut open = self.history_open;
        let mut action: Option<HistoryAction> = None;
        egui::Window::new("Version history")
            .id(Id::new("version-history"))
            .open(&mut open)
            .resizable(false)
            .default_width(560.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(status.backend_label())
                            .font(font(12.0, true))
                            .color(c.ink),
                    );
                    ui.label(
                        egui::RichText::new(status.location.display().to_string())
                            .font(font(9.0, false))
                            .color(c.muted),
                    );
                });
                ui.label(
                    egui::RichText::new(status.message.clone())
                        .font(font(10.5, false))
                        .color(c.muted),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button("Commit snapshot").clicked() {
                        action = Some(HistoryAction::Commit);
                    }
                    if ui.button("Refresh").clicked() {
                        action = Some(HistoryAction::Refresh);
                    }
                    if ui.button("Open folder").clicked() {
                        action = Some(HistoryAction::OpenFolder);
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        if status.entries.is_empty() {
                            ui.label(
                                egui::RichText::new(
                                    "No snapshots yet. Commit one to start the timeline.",
                                )
                                .font(font(11.0, false))
                                .color(c.muted),
                            );
                        }
                        for entry in &status.entries {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        egui::RichText::new(&entry.date)
                                            .font(font(10.0, true))
                                            .color(c.ink_soft),
                                    );
                                    ui.label(
                                        egui::RichText::new(&entry.summary)
                                            .font(font(9.0, false))
                                            .color(c.muted),
                                    );
                                });
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("Restore").clicked() {
                                            action = Some(HistoryAction::Restore(entry.clone()));
                                        }
                                    },
                                );
                            });
                            ui.separator();
                        }
                    });
                ui.label(
                    egui::RichText::new(
                        "Snapshots include Tasks, Ideas and Notes. Restoring keeps your current state in undo.",
                    )
                    .font(font(9.0, false))
                    .color(c.muted),
                );
            });
        self.history_open = open;
        if let Some(action) = action {
            match action {
                HistoryAction::Commit => {
                    let board_json = self.board.to_json(Some(self.view_data()));
                    let ideas_json = self.idea_board.to_json(Some(self.idea_view_data()));
                    let notes_json = self.notes_board.to_json();
                    match (board_json, ideas_json, notes_json) {
                        (Ok(board_json), Ok(ideas_json), Ok(notes_json)) => {
                            match versioning::commit(&app_dir(), &board_json, &ideas_json, &notes_json) {
                                Ok(next) => {
                                    self.history_status = Some(next);
                                    self.toast("Snapshot committed");
                                }
                                Err(err) => self.toast(format!("Snapshot failed: {err}")),
                            }
                        }
                        _ => self.toast("Could not serialize the boards and notes"),
                    }
                }
                HistoryAction::Refresh => {
                    self.history_status = Some(versioning::status(&app_dir()));
                }
                HistoryAction::OpenFolder => versioning::open_folder(&app_dir()),
                HistoryAction::Restore(entry) => match versioning::restore(&app_dir(), &entry) {
                    Ok((board_json, ideas_json, notes_json)) => {
                        let board = Board::from_json(&board_json);
                        let ideas = IdeaBoard::from_json(&ideas_json);
                        let notes = if notes_json.trim().is_empty() {
                            Ok(self.notes_board.clone())
                        } else {
                            NotesBoard::from_json(&notes_json)
                        };
                        match (board, ideas, notes) {
                            (Ok(board), Ok(ideas), Ok(notes)) => {
                                self.history.push(self.board.clone());
                                self.future.clear();
                                self.idea_history.push(self.idea_board.clone());
                                self.idea_future.clear();
                                self.notes_history.push(self.notes_board.clone());
                                self.notes_future.clear();
                                self.board = board;
                                self.idea_board = ideas;
                                self.notes_board = notes;
                                self.selected = None;
                                self.editing = None;
                                self.idea_editing = None;
                                self.link_source = None;
                                self.ideas_need_layout = false;
                                self.needs_initial_layout = false;
                                self.fit_pending = true;
                                self.save_board();
                                self.save_ideas();
                                self.save_notes();
                                self.toast("Snapshot restored — Ctrl Z to undo");
                            }
                            (board, ideas, notes) => {
                                let err = board
                                    .err()
                                    .or_else(|| ideas.err())
                                    .or_else(|| notes.err())
                                    .unwrap_or_default();
                                self.toast(format!("Snapshot is invalid: {err}"));
                            }
                        }
                    }
                    Err(err) => self.toast(format!("Restore failed: {err}")),
                },
            }
        }
    }

    fn export_ideas(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Mindle ideas", &["json"])
            .set_file_name("mindle-ideas.json")
            .save_file()
        else {
            return;
        };
        match self.idea_board.to_json(Some(self.idea_view_data())) {
            Ok(json) => match std::fs::write(&path, json) {
                Ok(()) => self.toast("Ideas exported"),
                Err(err) => self.toast(format!("Export failed: {err}")),
            },
            Err(err) => self.toast(format!("Export failed: {err}")),
        }
    }

    fn import_ideas(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Mindle ideas", &["json"])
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
        match IdeaBoard::from_json(&text) {
            Ok(board) => {
                self.record_history();
                self.idea_board = board;
                self.selected = None;
                self.idea_editing = None;
                let all_zero = self.idea_board.nodes.values().all(|n| n.x == 0.0 && n.y == 0.0);
                self.ideas_need_layout = all_zero;
                self.fit_pending = true;
                self.save_ideas();
                self.toast("Ideas imported");
            }
            Err(err) => self.toast(format!("That isn't a Mindle ideas file: {err}")),
        }
    }

    fn clear_ideas(&mut self) {
        self.record_history();
        self.idea_board = IdeaBoard::empty();
        self.selected = None;
        self.idea_editing = None;
        self.link_source = None;
        self.ideas_need_layout = true;
        self.fit_pending = true;
        self.save_ideas();
        self.toast("Ideas cleared");
    }

    fn load_starter_ideas(&mut self) {
        self.record_history();
        self.idea_board = IdeaBoard::seed();
        self.selected = None;
        self.idea_editing = None;
        self.ideas_need_layout = true;
        self.fit_pending = true;
        self.save_ideas();
        self.toast("Starter ideas loaded");
    }

    fn pump_bridge(&mut self, ctx: &egui::Context) {
        let Some(bridge) = self.bridge.clone() else {
            return;
        };
        let snapshot = self.agent_plan_json();
        if snapshot != self.bridge_last_snapshot
            || self.bridge_last_publish.elapsed() > Duration::from_millis(700)
        {
            bridge.publish(snapshot.clone());
            self.bridge_last_snapshot = snapshot;
            self.bridge_last_publish = Instant::now();
        }
        let commands = bridge.drain();
        if commands.is_empty() {
            return;
        }
        for command in commands {
            let result = self.apply_agent_command(&command.action, command.args, ctx);
            let _ = command.reply.send(result);
        }
        let snapshot = self.agent_plan_json();
        bridge.publish(snapshot.clone());
        self.bridge_last_snapshot = snapshot;
        self.bridge_last_publish = Instant::now();
    }

    fn agent_plan_json(&self) -> String {
        serde_json::to_string_pretty(&self.agent_plan_value()).unwrap_or_else(|_| "{}".into())
    }

    fn agent_plan_value(&self) -> Value {
        let mut tasks = Vec::new();
        self.collect_agent_tasks(&self.board.root_id, 0, &mut tasks);
        let ideas: Vec<Value> = self
            .idea_board
            .nodes
            .values()
            .map(|node| {
                json!({
                    "id": node.id,
                    "title": node.text,
                    "note": node.note,
                    "color": node.color,
                    "links": node.links,
                })
            })
            .collect();
        let notes: Vec<Value> = self
            .notes_board
            .ordered_ids()
            .into_iter()
            .filter_map(|id| self.notes_board.note(&id))
            .map(|note| {
                json!({
                    "id": note.id,
                    "title": note.title,
                    "preview": notes::preview(note),
                    "pinned": note.pinned,
                    "updated_at": note.updated_at,
                })
            })
            .collect();
        let (total, done) = self.board.board_stats();
        json!({
            "project": self.board.node(&self.board.root_id).map(|n| n.text.clone()).unwrap_or_default(),
            "workspace": match self.workspace {
                Workspace::Tasks => "tasks",
                Workspace::Ideas => "ideas",
                Workspace::Notes => "notes",
            },
            "tasks": tasks,
            "ideas": ideas,
            "notes": notes,
            "stats": {
                "tasks": total,
                "done": done,
                "ideas": self.idea_board.len(),
                "links": self.idea_board.link_count(),
                "notes": self.notes_board.len(),
            },
            "bridge": self.bridge.as_ref().map(|b| b.url().to_string()),
            "version": env!("CARGO_PKG_VERSION"),
        })
    }

    fn collect_agent_tasks(&self, id: &str, depth: usize, out: &mut Vec<Value>) {
        let Some(node) = self.board.node(id) else {
            return;
        };
        out.push(json!({
            "id": node.id,
            "parent_id": node.parent_id,
            "title": node.text,
            "done": node.done,
            "color": node.color,
            "depth": depth,
        }));
        for child in self.board.children_ids(id) {
            self.collect_agent_tasks(&child, depth + 1, out);
        }
    }

    fn agent_notes_value(&self) -> Value {
        let notes: Vec<Value> = self
            .notes_board
            .ordered_ids()
            .into_iter()
            .filter_map(|id| self.notes_board.note(&id))
            .map(|note| {
                json!({
                    "id": note.id,
                    "title": note.title,
                    "body": note.body,
                    "color": note.color,
                    "pinned": note.pinned,
                    "updated_at": note.updated_at,
                })
            })
            .collect();
        json!({ "notes": notes })
    }

    fn apply_agent_command(
        &mut self,
        action: &str,
        args: Value,
        ctx: &egui::Context,
    ) -> Result<Value, String> {
        match action {
            "ping" | "status" => Ok(self.agent_plan_value()),
            "get_plan" => Ok(self.agent_plan_value()),
            "set_project" => {
                let title = args
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .trim();
                if title.is_empty() {
                    return Err("A project title is required.".into());
                }
                let root = self.board.root_id.clone();
                self.record_task_history();
                self.board.rename(&root, title);
                self.save_board();
                Ok(json!({ "plan": self.agent_plan_value() }))
            }
            "add_task" => {
                let parent = args
                    .get("parent_id")
                    .and_then(Value::as_str)
                    .filter(|id| self.board.nodes.contains_key(*id))
                    .unwrap_or(&self.board.root_id)
                    .to_string();
                let title = args
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("New task");
                let done = args.get("done").and_then(Value::as_bool).unwrap_or(false);
                let color = args
                    .get("color")
                    .and_then(Value::as_str)
                    .filter(|c| is_hex(c));
                let (x, y) = self.agent_task_position(&parent);
                self.record_task_history();
                let id = self
                    .board
                    .create_node(&parent, title, color, x, y)
                    .ok_or_else(|| "Parent task not found.".to_string())?;
                if done {
                    self.board.set_subtree_done(&id, true);
                    self.board.sync_ancestors(Some(&parent));
                }
                self.save_board();
                Ok(json!({ "id": id, "plan": self.agent_plan_value() }))
            }
            "update_task" => {
                let id = args
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "A task id is required.".to_string())?
                    .to_string();
                if !self.board.nodes.contains_key(&id) {
                    return Err("Task not found.".into());
                }
                self.record_task_history();
                if let Some(title) = args.get("title").and_then(Value::as_str) {
                    self.board.rename(&id, title);
                }
                if let Some(color) = args.get("color") {
                    self.board.set_color(&id, color.as_str().filter(|c| is_hex(c)));
                }
                if let Some(done) = args.get("done").and_then(Value::as_bool) {
                    if id != self.board.root_id {
                        self.board.set_subtree_done(&id, done);
                        let parent = self
                            .board
                            .node(&id)
                            .and_then(|n| n.parent_id.clone());
                        self.board.sync_ancestors(parent.as_deref());
                    }
                }
                self.save_board();
                Ok(json!({ "plan": self.agent_plan_value() }))
            }
            "delete_task" => {
                let id = args
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "A task id is required.".to_string())?;
                if id == self.board.root_id {
                    return Err("The project root cannot be deleted.".into());
                }
                if !self.board.nodes.contains_key(id) {
                    return Err("Task not found.".into());
                }
                self.record_task_history();
                self.board.delete_subtree(id);
                self.save_board();
                Ok(json!({ "plan": self.agent_plan_value() }))
            }
            "add_idea" => {
                let title = args
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("New idea");
                let note = args.get("note").and_then(Value::as_str).unwrap_or("");
                let color = args
                    .get("color")
                    .and_then(Value::as_str)
                    .filter(|c| is_hex(c));
                let (x, y) = self.agent_idea_position();
                self.record_idea_history();
                let id = self.idea_board.create_node(title, x, y);
                if !note.is_empty() {
                    self.idea_board.set_note(&id, note);
                }
                if let Some(color) = color {
                    self.idea_board.set_color(&id, Some(color));
                }
                if let Some(links) = args.get("links").and_then(Value::as_array) {
                    for link in links.iter().filter_map(Value::as_str) {
                        if self.idea_board.nodes.contains_key(link) {
                            self.idea_board.add_link(&id, link);
                        }
                    }
                }
                self.save_ideas();
                Ok(json!({ "id": id, "plan": self.agent_plan_value() }))
            }
            "update_idea" => {
                let id = args
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "An idea id is required.".to_string())?
                    .to_string();
                if !self.idea_board.nodes.contains_key(&id) {
                    return Err("Idea not found.".into());
                }
                self.record_idea_history();
                if let Some(title) = args.get("title").and_then(Value::as_str) {
                    self.idea_board.rename(&id, title);
                }
                if let Some(note) = args.get("note").and_then(Value::as_str) {
                    self.idea_board.set_note(&id, note);
                }
                if let Some(color) = args.get("color") {
                    self.idea_board
                        .set_color(&id, color.as_str().filter(|c| is_hex(c)));
                }
                if let Some(links) = args.get("links").and_then(Value::as_array) {
                    for existing in self.idea_board.linked_ids(&id) {
                        self.idea_board.remove_link(&id, &existing);
                    }
                    for link in links.iter().filter_map(Value::as_str) {
                        if self.idea_board.nodes.contains_key(link) {
                            self.idea_board.add_link(&id, link);
                        }
                    }
                }
                self.save_ideas();
                Ok(json!({ "plan": self.agent_plan_value() }))
            }
            "link_ideas" | "unlink_ideas" => {
                let a = args
                    .get("a")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "Idea 'a' is required.".to_string())?;
                let b = args
                    .get("b")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "Idea 'b' is required.".to_string())?;
                if !self.idea_board.nodes.contains_key(a)
                    || !self.idea_board.nodes.contains_key(b)
                {
                    return Err("One or both ideas were not found.".into());
                }
                self.record_idea_history();
                let changed = if action == "link_ideas" {
                    self.idea_board.add_link(a, b)
                } else {
                    self.idea_board.remove_link(a, b)
                };
                if changed {
                    self.save_ideas();
                }
                Ok(json!({ "changed": changed, "plan": self.agent_plan_value() }))
            }
            "delete_idea" => {
                let id = args
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "An idea id is required.".to_string())?;
                if !self.idea_board.nodes.contains_key(id) {
                    return Err("Idea not found.".into());
                }
                self.record_idea_history();
                self.idea_board.delete_node(id);
                self.save_ideas();
                Ok(json!({ "plan": self.agent_plan_value() }))
            }
            "replace_plan" => {
                let input: AgentPlanInput = serde_json::from_value(args)
                    .map_err(|e| format!("Invalid plan payload: {e}"))?;
                let project = input
                    .project
                    .clone()
                    .filter(|p| !p.trim().is_empty())
                    .unwrap_or_else(|| {
                        self.board
                            .node(&self.board.root_id)
                            .map(|n| n.text.clone())
                            .unwrap_or_else(|| "Project".into())
                    });
                let mut board = Board::empty(&project);
                let root = board.root_id.clone();
                let mut task_map = HashMap::new();
                for task in &input.tasks {
                    add_agent_task(&mut board, &root, task, &mut task_map);
                }
                let mut ideas = IdeaBoard::empty();
                let mut idea_map: HashMap<String, String> = HashMap::new();
                let mut built_ideas: Vec<(String, String)> = Vec::new();
                for idea in &input.ideas {
                    let id = ideas.create_node(&idea.title, 0.0, 0.0);
                    if !idea.note.is_empty() {
                        ideas.set_note(&id, &idea.note);
                    }
                    if let Some(color) = idea.color.as_deref().filter(|c| is_hex(c)) {
                        ideas.set_color(&id, Some(color));
                    }
                    if let Some(key) = &idea.id {
                        idea_map.insert(key.clone(), id.clone());
                    }
                    built_ideas.push((id, idea.id.clone().unwrap_or_default()));
                }
                for (generated, key) in &built_ideas {
                    if let Some(idea) = input
                        .ideas
                        .iter()
                        .find(|candidate| candidate.id.as_deref() == Some(key.as_str()))
                    {
                        for link in &idea.links {
                            if let Some(target) = idea_map.get(link) {
                                ideas.add_link(generated, target);
                            }
                        }
                    }
                }
                self.record_task_history();
                self.record_idea_history();
                self.board = board;
                self.idea_board = ideas;
                if let Some(note_inputs) = &input.notes {
                    let mut notes_board = NotesBoard::empty();
                    for note in note_inputs {
                        let id = notes_board.create(&note.title, &note.body);
                        if let Some(color) = note.color.as_deref().filter(|c| is_hex(c)) {
                            notes_board.set_color(&id, Some(color));
                        }
                        if note.pinned {
                            let pinned = notes_board.note(&id).map(|n| n.pinned).unwrap_or(false);
                            if !pinned {
                                notes_board.toggle_pin(&id);
                            }
                        }
                    }
                    notes_board.selected = notes_board.ordered_ids().first().cloned();
                    self.record_notes_history();
                    self.notes_board = notes_board;
                    self.save_notes();
                }
                self.selected = None;
                self.editing = None;
                self.idea_editing = None;
                self.link_source = None;
                self.needs_initial_layout = true;
                self.ideas_need_layout = true;
                self.fit_pending = true;
                self.save_board();
                self.save_ideas();
                self.toast("Agent plan loaded");
                Ok(json!({ "plan": self.agent_plan_value() }))
            }
            "get_notes" => Ok(self.agent_notes_value()),
            "add_note" => {
                let title = args
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or("Untitled note");
                let body = args.get("body").and_then(Value::as_str).unwrap_or("");
                let color = args
                    .get("color")
                    .and_then(Value::as_str)
                    .filter(|c| is_hex(c));
                let pinned = args.get("pinned").and_then(Value::as_bool).unwrap_or(false);
                self.record_notes_history();
                let id = self.notes_board.create(title, body);
                if let Some(color) = color {
                    self.notes_board.set_color(&id, Some(color));
                }
                if pinned && !self.notes_board.note(&id).map(|n| n.pinned).unwrap_or(false) {
                    self.notes_board.toggle_pin(&id);
                }
                self.save_notes();
                Ok(json!({ "id": id, "plan": self.agent_plan_value() }))
            }
            "update_note" => {
                let id = args
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "A note id is required.".to_string())?
                    .to_string();
                if !self.notes_board.notes.contains_key(&id) {
                    return Err("Note not found.".into());
                }
                self.record_notes_history();
                if let Some(title) = args.get("title").and_then(Value::as_str) {
                    self.notes_board.set_title(&id, title);
                }
                if let Some(body) = args.get("body").and_then(Value::as_str) {
                    self.notes_board.set_body(&id, body);
                }
                if let Some(color) = args.get("color") {
                    self.notes_board
                        .set_color(&id, color.as_str().filter(|c| is_hex(c)));
                }
                if let Some(pinned) = args.get("pinned").and_then(Value::as_bool) {
                    let current = self.notes_board.note(&id).map(|n| n.pinned).unwrap_or(false);
                    if current != pinned {
                        self.notes_board.toggle_pin(&id);
                    }
                }
                self.save_notes();
                Ok(json!({ "plan": self.agent_plan_value() }))
            }
            "delete_note" => {
                let id = args
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| "A note id is required.".to_string())?;
                if !self.notes_board.notes.contains_key(id) {
                    return Err("Note not found.".into());
                }
                self.record_notes_history();
                self.notes_board.delete(id);
                self.save_notes();
                Ok(json!({ "plan": self.agent_plan_value() }))
            }
            "focus" => {
                let kind = args.get("kind").and_then(Value::as_str).unwrap_or("task");
                let id = args.get("id").and_then(Value::as_str);
                match kind {
                    "ideas" | "idea" => self.switch_workspace(Workspace::Ideas),
                    "notes" | "note" => self.switch_workspace(Workspace::Notes),
                    _ => self.switch_workspace(Workspace::Tasks),
                }
                if let Some(id) = id {
                    match self.workspace {
                        Workspace::Tasks => {
                            if self.board.nodes.contains_key(id) {
                                self.selected = Some(id.to_string());
                                self.center_node(id, None, None);
                            }
                        }
                        Workspace::Ideas => {
                            if self.idea_board.nodes.contains_key(id) {
                                self.selected = Some(id.to_string());
                                self.center_idea(id, None, None);
                            }
                        }
                        Workspace::Notes => {
                            if self.notes_board.notes.contains_key(id) {
                                self.notes_board.select(id);
                            }
                        }
                    }
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                ctx.request_repaint();
                Ok(json!({ "plan": self.agent_plan_value() }))
            }
            _ => Err(format!("Unknown Mindle command: {action}")),
        }
    }

    fn agent_task_position(&self, parent: &str) -> (f32, f32) {
        let Some(node) = self.board.node(parent) else {
            return (0.0, 0.0);
        };
        let count = self.board.children_ids(parent).len() as f32;
        (
            node.x + NEW_W + H_GAP + 12.0,
            node.y + count * (NEW_H + V_GAP),
        )
    }

    fn agent_idea_position(&self) -> (f32, f32) {
        if let Some(id) = self.selected.as_deref() {
            if let Some(node) = self.idea_board.node(id) {
                return (node.x + IDEA_WIDTH + 62.0, node.y + 10.0);
            }
        }
        let count = self.idea_board.len() as f32;
        (count * 24.0, count * 18.0)
    }

    fn show_agents_window(&mut self, ctx: &egui::Context, c: &Colors) {
        if !self.agents_open {
            return;
        }
        let mut open = self.agents_open;
        let bridge_url = self
            .bridge
            .as_ref()
            .map(|b| b.url().to_string())
            .unwrap_or_else(|| "bridge unavailable".into());
        let mcp_exe = mcp_exe_path();
        let config = mcp_config_json(&mcp_exe);
        let cli = format!("claude mcp add mindle -- \"{}\"", mcp_exe.display());
        let opencode = serde_json::to_string_pretty(&json!({
            "$schema": "https://opencode.ai/config.json",
            "mcp": {
                "servers": {
                    "mindle": {
                        "type": "local",
                        "command": [mcp_exe.display().to_string()],
                        "protocol": "legacy"
                    }
                }
            }
        }))
        .unwrap_or_default();
        let quoted_path =
            serde_json::to_string(&mcp_exe.display().to_string()).unwrap_or_else(|_| "\"\"".into());
        let codex = format!("[mcp_servers.mindle]\ncommand = {quoted_path}\n");
        egui::Window::new("Connect agent harnesses")
            .id(Id::new("connect-agents"))
            .open(&mut open)
            .resizable(false)
            .default_width(620.0)
            .show(ctx, |ui| {
                ui.label(
                    egui::RichText::new("MCP over stdio · local-only bridge")
                        .font(font(10.0, true))
                        .color(c.muted),
                );
                ui.add_space(3.0);
                ui.label(
                    egui::RichText::new(
                        "Mindle exposes your current project to any MCP-capable agent harness. The bridge only listens on 127.0.0.1.",
                    )
                    .font(font(11.0, false))
                    .color(c.ink_soft),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Bridge")
                            .font(font(9.0, true))
                            .color(c.muted),
                    );
                    ui.label(
                        egui::RichText::new(&bridge_url)
                            .font(font(10.0, false))
                            .color(c.ink),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("MCP server")
                            .font(font(9.0, true))
                            .color(c.muted),
                    );
                    ui.label(
                        egui::RichText::new(mcp_exe.display().to_string())
                            .font(font(10.0, false))
                            .color(c.ink),
                    );
                });
                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    if ui.button("Copy MCP config").clicked() {
                        ctx.copy_text(config.clone());
                        self.toast("MCP config copied");
                    }
                    if ui.button("Copy Claude Code command").clicked() {
                        ctx.copy_text(cli.clone());
                        self.toast("Claude Code command copied");
                    }
                    if ui.button("Open Mindle data folder").clicked() {
                        open_app_folder();
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copy OpenCode config").clicked() {
                        ctx.copy_text(opencode.clone());
                        self.toast("OpenCode config copied");
                    }
                    if ui.button("Copy Codex config").clicked() {
                        ctx.copy_text(codex.clone());
                        self.toast("Codex config copied");
                    }
                });
                ui.add_space(6.0);
                let mut shown = config.clone();
                ui.add(
                    egui::TextEdit::multiline(&mut shown)
                        .interactive(false)
                        .desired_width(f32::INFINITY)
                        .desired_rows(7)
                        .font(font(9.5, false))
                        .text_color(c.ink_soft),
                );
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new("Works with")
                        .font(font(9.0, true))
                        .color(c.muted),
                );
                ui.label(
                    egui::RichText::new(
                        "Claude Desktop / Claude Code · Cursor · OpenCode · Codex · Windsurf · any MCP stdio client",
                    )
                    .font(font(10.0, false))
                    .color(c.ink_soft),
                );
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "Add the server, restart the harness, then ask it to read the Mindle plan or replace it with a project map. Tools: get_plan, get_notes, set_project, add_task, update_task, add_idea, update_idea, link_ideas, add_note, update_note, replace_plan, focus.",
                    )
                    .font(font(9.5, false))
                    .color(c.muted),
                );
            });
        self.agents_open = open;
    }

    fn add_note(&mut self) {
        self.record_notes_history();
        let id = self.notes_board.create("Untitled note", "");
        self.notes_board.select(&id);
        self.notes_focus_title = true;
        self.save_notes();
    }

    fn delete_note(&mut self) {
        let Some(id) = self.notes_board.selected.clone() else {
            return;
        };
        if !self.notes_board.notes.contains_key(&id) {
            return;
        }
        self.record_notes_history();
        self.notes_board.delete(&id);
        self.save_notes();
        self.toast("Note deleted");
    }

    fn handle_notes_shortcuts(&mut self, ctx: &egui::Context) {
        if self.history_open || self.agents_open {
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
            if ctx.input(|i| i.key_pressed(Key::N)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::N));
                self.add_note();
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::Num1)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num1));
                self.switch_workspace(Workspace::Tasks);
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::Num2)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num2));
                self.switch_workspace(Workspace::Ideas);
                return;
            }
            if ctx.input(|i| i.key_pressed(Key::Num3)) {
                ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num3));
                self.switch_workspace(Workspace::Notes);
                return;
            }
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            if self.menu_open {
                self.menu_open = false;
            } else if !self.search.is_empty() {
                self.clear_search(false, ctx);
            }
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Questionmark)) {
            ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Questionmark));
            self.modal = Some(ModalState {
                kind: ModalKind::Help,
            });
        }
    }

    fn show_notes_canvas(&mut self, ctx: &egui::Context, c: &Colors) {
        self.handle_global_keys(ctx);
        self.refresh_search();
        self.close_popups_on_press(ctx);
        egui::SidePanel::left("notes-list")
            .exact_width(300.0)
            .resizable(false)
            .frame(
                egui::Frame::none()
                    .fill(c.header)
                    .inner_margin(Margin::symmetric(14.0, 16.0)),
            )
            .show(ctx, |ui| self.show_notes_list(ui, c));

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(c.bg))
            .show(ctx, |ui| {
                egui::Frame::none()
                    .fill(c.card)
                    .stroke(Stroke::new(1.0_f32, c.line))
                    .rounding(Rounding::same(16.0))
                    .inner_margin(Margin::symmetric(24.0, 20.0))
                    .show(ui, |ui| self.show_note_editor(ui, c));
            });

        self.show_menu(ctx, c);
        self.show_toast(ctx, c);
        self.show_modal(ctx, c);
    }

    fn show_notes_list(&mut self, ui: &mut Ui, c: &Colors) {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("NOTES")
                    .font(font(9.0, true))
                    .color(c.muted),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("+ New")
                                .font(font(10.0, true))
                                .color(c.ink),
                        )
                        .fill(c.card)
                        .stroke(Stroke::new(1.0_f32, c.line)),
                    )
                    .clicked()
                {
                    self.add_note();
                }
            });
        });
        ui.add_space(6.0);
        let searching = !self.search.trim().is_empty();
        let mut ids = self.notes_board.ordered_ids();
        if searching {
            ids.retain(|id| self.search_hits.iter().any(|hit| hit == id));
        }
        if ids.is_empty() {
            ui.add_space(14.0);
            ui.label(
                egui::RichText::new(if searching {
                    "No notes match this search."
                } else {
                    "No notes yet."
                })
                .font(font(11.0, false))
                .color(c.muted),
            );
            if !searching && ui.button("Write the first note").clicked() {
                self.add_note();
            }
            return;
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for id in ids {
                    let Some(note) = self.notes_board.note(&id).cloned() else {
                        continue;
                    };
                    let selected = self.notes_board.selected.as_deref() == Some(id.as_str());
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 76.0), Sense::click());
                    if response.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if response.clicked() {
                        self.notes_board.select(&id);
                    }
                    if response.double_clicked() {
                        self.notes_board.select(&id);
                        self.notes_focus_title = true;
                    }
                    let fill = if selected {
                        c.card
                    } else if response.hovered() {
                        mix(c.header, c.hover, 0.55)
                    } else {
                        c.header
                    };
                    ui.painter().rect_filled(rect.shrink(2.0), Rounding::same(10.0), fill);
                    if selected {
                        ui.painter().rect_stroke(
                            rect.shrink(2.0),
                            Rounding::same(10.0),
                            Stroke::new(1.0_f32, c.line_strong),
                        );
                    }
                    let dot = note
                        .color
                        .as_deref()
                        .map(hex)
                        .unwrap_or(if note.pinned { c.accent } else { c.line_strong });
                    ui.painter().circle_filled(
                        Pos2::new(rect.left() + 13.0, rect.top() + 18.0),
                        3.2,
                        dot,
                    );
                    let title_rect = Rect::from_min_max(
                        Pos2::new(rect.left() + 23.0, rect.top() + 8.0),
                        Pos2::new(rect.right() - (if note.pinned { 26.0 } else { 10.0 }), rect.top() + 30.0),
                    );
                    ui.painter().with_clip_rect(title_rect).text(
                        title_rect.left_center(),
                        Align2::LEFT_CENTER,
                        &note.title,
                        font(12.0, selected),
                        c.ink,
                    );
                    if note.pinned {
                        ui.painter().circle_filled(
                            Pos2::new(rect.right() - 14.0, rect.top() + 18.0),
                            3.0,
                            c.accent,
                        );
                    }
                    let preview_rect = Rect::from_min_max(
                        Pos2::new(rect.left() + 23.0, rect.top() + 32.0),
                        Pos2::new(rect.right() - 10.0, rect.top() + 52.0),
                    );
                    ui.painter().with_clip_rect(preview_rect).text(
                        preview_rect.left_center(),
                        Align2::LEFT_CENTER,
                        notes::preview(&note),
                        font(9.5, false),
                        c.muted,
                    );
                    ui.painter().text(
                        Pos2::new(rect.left() + 23.0, rect.bottom() - 13.0),
                        Align2::LEFT_CENTER,
                        format_note_time(note.updated_at),
                        font(8.5, false),
                        c.muted,
                    );
                }
            });
    }

    fn show_note_editor(&mut self, ui: &mut Ui, c: &Colors) {
        let Some(id) = self.notes_board.selected.clone() else {
            ui.vertical_centered(|ui| {
                ui.add_space(80.0);
                ui.label(
                    egui::RichText::new("A quiet place for context")
                        .font(font(22.0, true))
                        .color(c.ink),
                );
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(
                        "Use Notes for the details that don't belong on a card: meeting notes, research, links, decisions, or an agent handoff.",
                    )
                    .font(font(12.0, false))
                    .color(c.muted),
                );
                ui.add_space(14.0);
                if ui.button("Write a note").clicked() {
                    self.add_note();
                }
            });
            return;
        };
        let Some(note) = self.notes_board.note(&id).cloned() else {
            return;
        };

        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("NOTE")
                    .font(font(9.0, true))
                    .color(c.muted),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            egui::RichText::new("Delete")
                                .font(font(10.0, true))
                                .color(c.danger),
                        )
                        .fill(c.danger_soft),
                    )
                    .clicked()
                {
                    self.delete_note();
                }
                let pin_label = if note.pinned { "Pinned" } else { "Pin" };
                if ui.selectable_label(note.pinned, pin_label).clicked() {
                    self.record_notes_history();
                    self.notes_board.toggle_pin(&id);
                    self.save_notes();
                }
                for swatch in PALETTE.iter() {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                    ui.painter().circle_filled(rect.center(), 7.5, hex(swatch.hex));
                    if resp.clicked() {
                        self.record_notes_history();
                        self.notes_board.set_color(&id, Some(swatch.hex));
                        self.save_notes();
                    }
                }
            });
        });
        ui.add_space(8.0);

        let mut title = note.title.clone();
        let title_resp = ui.add(
            TextEdit::singleline(&mut title)
                .desired_width(f32::INFINITY)
                .font(font(24.0, true))
                .text_color(c.ink)
                .hint_text("Note title...")
                .margin(Vec2::new(0.0, 4.0)),
        );
        if self.notes_focus_title {
            title_resp.request_focus();
            self.notes_focus_title = false;
        }
        if title_resp.gained_focus() {
            self.record_notes_history();
        }
        if title_resp.changed() {
            self.notes_board.set_title(&id, &title);
            self.save_notes();
        }
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(format!(
                    "{} words  ·  edited {}",
                    notes::word_count(&note.body),
                    format_note_time(note.updated_at)
                ))
                .font(font(9.5, false))
                .color(c.muted),
            );
        });
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);

        let mut body = note.body.clone();
        let body_height = (ui.available_height() - 24.0).max(160.0);
        let body_resp = ui.add_sized(
            [ui.available_width(), body_height],
            TextEdit::multiline(&mut body)
                .desired_width(f32::INFINITY)
                .font(font(13.0, false))
                .text_color(c.ink_soft)
                .hint_text("Write context, decisions, links, research...")
                .margin(Vec2::new(10.0, 8.0)),
        );
        if body_resp.gained_focus() {
            self.record_notes_history();
        }
        if body_resp.changed() {
            self.notes_board.set_body(&id, &body);
            self.save_notes();
        }
    }

    fn export_notes(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Mindle notes", &["json"])
            .set_file_name("mindle-notes.json")
            .save_file()
        else {
            return;
        };
        match self.notes_board.to_json() {
            Ok(json) => match std::fs::write(&path, json) {
                Ok(()) => self.toast("Notes exported"),
                Err(err) => self.toast(format!("Export failed: {err}")),
            },
            Err(err) => self.toast(format!("Export failed: {err}")),
        }
    }

    fn import_notes(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("Mindle notes", &["json"])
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
        match NotesBoard::from_json(&text) {
            Ok(board) => {
                self.record_notes_history();
                self.notes_board = board;
                self.save_notes();
                self.toast("Notes imported");
            }
            Err(err) => self.toast(format!("That isn't a Mindle notes file: {err}")),
        }
    }

    fn load_starter_notes(&mut self) {
        self.record_notes_history();
        self.notes_board = NotesBoard::seed();
        self.save_notes();
        self.toast("Starter notes loaded");
    }

    fn show_idea_context_menu(&mut self, ctx: &egui::Context, c: &Colors) {
        let Some(state) = self.context_menu.clone() else {
            self.context_menu_rect = Rect::NOTHING;
            return;
        };
        if self.modal.is_some() {
            self.context_menu = None;
            return;
        }
        let width = 236.0;
        let height_est = 252.0;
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
        let name = self
            .idea_board
            .node(&state.id)
            .map(|n| n.text.clone())
            .unwrap_or_default();
        let mut action: Option<&'static str> = None;
        let mut rect = Rect::NOTHING;
        egui::Area::new(Id::new("idea-context-menu"))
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
                            if name.is_empty() { "Selected idea" } else { &name },
                            font(10.5, true),
                            c.muted,
                        );
                        menu_separator(ui, c);
                        menu_item(ui, c, Icon::Plus, "Add connected idea", Some("Tab"), false, &mut action, "idea-child");
                        menu_item(ui, c, Icon::Plus, "Add free idea", Some("Enter"), false, &mut action, "idea-free");
                        menu_item(ui, c, Icon::Pencil, "Rename", Some("F2"), false, &mut action, "idea-rename");
                        menu_item(ui, c, Icon::Branch, "Connect to...", None, false, &mut action, "idea-link");
                        menu_separator(ui, c);
                        menu_item(ui, c, Icon::Trash, "Delete idea", Some("Del"), true, &mut action, "idea-delete");
                    });
                rect = frame.response.rect;
            });
        self.context_menu_rect = rect;
        if let Some(command) = action {
            self.context_menu = None;
            let id = state.id;
            match command {
                "idea-child" => {
                    self.selected = Some(id.clone());
                    self.add_idea(Some(&id), None);
                }
                "idea-free" => {
                    self.selected = Some(id);
                    self.add_idea(None, None);
                }
                "idea-rename" => {
                    self.start_idea_edit(&id);
                }
                "idea-link" => {
                    self.selected = Some(id.clone());
                    self.link_source = Some(id);
                    self.toast("Click another idea to connect");
                }
                "idea-delete" => {
                    self.selected = Some(id);
                    self.delete_selected_idea();
                }
                _ => {}
            }
        }
    }
}

impl eframe::App for MindleApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let colors = self.colors();
        self.ensure_theme(ctx, &colors);
        self.pump_bridge(ctx);

        let top = self.show_topbar(ctx, &colors);
        if self.modal.is_none() && self.editing.is_none() && self.idea_editing.is_none() {
            if let Some(workspace) = top.workspace {
                self.switch_workspace(workspace);
            }
            if top.undo {
                self.undo();
            }
            if top.redo {
                self.redo();
            }
            if top.tidy {
                match self.workspace {
                    Workspace::Tasks => self.tidy_board(),
                    Workspace::Ideas => self.tidy_ideas(),
                    Workspace::Notes => {}
                }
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
        self.show_history_window(ctx, &colors);
        self.show_agents_window(ctx, &colors);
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

fn mcp_exe_path() -> PathBuf {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("mindle-mcp.exe"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("target\\release\\mindle-mcp.exe"));
        candidates.push(cwd.join("target\\debug\\mindle-mcp.exe"));
    }
    candidates
        .into_iter()
        .find(|path| path.exists())
        .unwrap_or_else(|| PathBuf::from("mindle-mcp.exe"))
}

fn mcp_config_json(path: &PathBuf) -> String {
    serde_json::to_string_pretty(&json!({
        "mcpServers": {
            "mindle": {
                "command": path.display().to_string()
            }
        }
    }))
    .unwrap_or_default()
}

fn open_app_folder() {
    let path = app_dir();
    let _ = std::fs::create_dir_all(&path);
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer").arg(&path).spawn();
    }
}

fn format_note_time(ms: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let then = ms / 1000;
    let secs = now.saturating_sub(then);
    if secs < 60 {
        "just now".to_string()
    } else if secs < 3_600 {
        format!("{}m ago", secs / 60)
    } else if secs < 86_400 {
        format!("{}h ago", secs / 3_600)
    } else if secs < 604_800 {
        format!("{}d ago", secs / 86_400)
    } else if secs < 31_536_000 {
        format!("{}w ago", secs / 604_800)
    } else {
        format!("{}y ago", secs / 31_536_000)
    }
}

fn add_agent_task(
    board: &mut Board,
    parent: &str,
    input: &AgentTaskInput,
    map: &mut HashMap<String, String>,
) {
    let Some(id) = board.create_node(
        parent,
        &input.title,
        input.color.as_deref().filter(|c| is_hex(c)),
        0.0,
        0.0,
    ) else {
        return;
    };
    if let Some(key) = &input.id {
        map.insert(key.clone(), id.clone());
    }
    for child in &input.children {
        add_agent_task(board, &id, child, map);
    }
    if input.done {
        board.set_subtree_done(&id, true);
    }
}

fn board_path() -> PathBuf {
    app_dir().join("board.json")
}

fn ideas_path() -> PathBuf {
    app_dir().join("ideas.json")
}

fn notes_path() -> PathBuf {
    app_dir().join("notes.json")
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

fn load_ideas_from_disk() -> Result<Option<(IdeaBoard, Option<ViewData>, bool)>, String> {
    let path = ideas_path();
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let file: IdeaSaveFile = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let view = file.view;
    let all_at_origin = file.nodes.values().all(|n| n.x == 0.0 && n.y == 0.0);
    let board = IdeaBoard::from_save_file(file)?;
    Ok(Some((board, view, all_at_origin)))
}

fn load_notes_from_disk() -> Result<Option<NotesBoard>, String> {
    let path = notes_path();
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let board = NotesBoard::from_json(&text)?;
    Ok(Some(board))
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
