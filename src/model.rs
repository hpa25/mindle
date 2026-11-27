use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

pub const NEUTRAL_HEX: &str = "#8d93a1";

pub const PALETTE: [PaletteColor; 7] = [
    PaletteColor { name: "Coral", hex: "#ef6f5e" },
    PaletteColor { name: "Amber", hex: "#e2a03f" },
    PaletteColor { name: "Fern", hex: "#57a773" },
    PaletteColor { name: "Sky", hex: "#4f91d6" },
    PaletteColor { name: "Iris", hex: "#8a71d8" },
    PaletteColor { name: "Rose", hex: "#d968a5" },
    PaletteColor { name: "Teal", hex: "#3fa9a0" },
];

#[derive(Clone, Copy, Debug)]
pub struct PaletteColor {
    pub name: &'static str,
    pub hex: &'static str,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub id: String,
    pub parent_id: Option<String>,
    pub text: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub order: u64,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct ViewData {
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default = "one")]
    pub scale: f32,
}

fn one() -> f32 {
    1.0
}

fn one_u32() -> u32 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveFile {
    #[serde(default = "default_app")]
    pub app: String,
    #[serde(default = "one_u32")]
    pub version: u32,
    pub root_id: String,
    pub nodes: BTreeMap<String, Node>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<ViewData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<u64>,
}

fn default_app() -> String {
    "Mindle".to_string()
}

#[derive(Clone, Debug)]
pub struct Board {
    pub root_id: String,
    pub nodes: BTreeMap<String, Node>,
}

impl Default for Board {
    fn default() -> Self {
        Board::seed()
    }
}

impl Board {
    pub fn seed() -> Self {
        let mut board = Board {
            root_id: "root".to_string(),
            nodes: BTreeMap::new(),
        };
        board.nodes.insert(
            "root".into(),
            Node {
                id: "root".into(),
                parent_id: None,
                text: "This week".into(),
                done: false,
                color: None,
                x: 0.0,
                y: 0.0,
                order: 0,
            },
        );

        let work = board.add_seed("root", "Work", Some(PALETTE[0].hex), false, 1);
        board.add_seed(&work, "Finish the onboarding flow", None, true, 1);
        board.add_seed(&work, "Review the Q4 roadmap", None, false, 2);
        let demo = board.add_seed(&work, "Prep the Friday demo", None, false, 3);
        board.add_seed(&demo, "Write the walkthrough script", None, false, 1);

        let personal = board.add_seed("root", "Personal", Some(PALETTE[2].hex), false, 2);
        board.add_seed(&personal, "Book the dentist", None, true, 1);
        board.add_seed(&personal, "Plan a weekend hike", None, false, 2);
        board.add_seed(&personal, "Call Mom", None, false, 3);

        let home = board.add_seed("root", "Home", Some(PALETTE[1].hex), false, 3);
        board.add_seed(&home, "Fix the kitchen shelf", None, false, 1);
        board.add_seed(&home, "Do the grocery run", None, false, 2);

        let ideas = board.add_seed("root", "Ideas", Some(PALETTE[4].hex), false, 4);
        board.add_seed(&ideas, "Outline the habit tracker", None, false, 1);
        board.add_seed(&ideas, "Read 20 pages", None, false, 2);

        board
    }

    fn add_seed(
        &mut self,
        parent: &str,
        text: &str,
        color: Option<&str>,
        done: bool,
        order: u64,
    ) -> String {
        let id = format!("seed-{}-{}", parent, order);
        let id = if self.nodes.contains_key(&id) {
            new_id()
        } else {
            id
        };
        let node = Node {
            id: id.clone(),
            parent_id: Some(parent.to_string()),
            text: text.to_string(),
            done,
            color: color.map(|c| c.to_string()),
            x: 0.0,
            y: 0.0,
            order,
        };
        self.nodes.insert(id.clone(), node);
        id
    }

    pub fn empty(title: &str) -> Self {
        let mut board = Board {
            root_id: "root".into(),
            nodes: BTreeMap::new(),
        };
        board.nodes.insert(
            "root".into(),
            Node {
                id: "root".into(),
                parent_id: None,
                text: title.to_string(),
                done: false,
                color: None,
                x: 0.0,
                y: 0.0,
                order: 0,
            },
        );
        board
    }

    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.get(id)
    }

    pub fn node_mut(&mut self, id: &str) -> Option<&mut Node> {
        self.nodes.get_mut(id)
    }

    pub fn children_ids(&self, id: &str) -> Vec<String> {
        let mut kids: Vec<&Node> = self
            .nodes
            .values()
            .filter(|n| n.parent_id.as_deref() == Some(id))
            .collect();
        kids.sort_by(|a, b| {
            a.order
                .cmp(&b.order)
                .then_with(|| a.y.total_cmp(&b.y))
                .then_with(|| a.x.total_cmp(&b.x))
                .then_with(|| a.id.cmp(&b.id))
        });
        kids.into_iter().map(|n| n.id.clone()).collect()
    }

    pub fn depth(&self, id: &str) -> usize {
        let mut depth = 0;
        let mut current = self.nodes.get(id);
        let mut guard = 0;
        while let Some(node) = current {
            if node.id == self.root_id {
                break;
            }
            depth += 1;
            current = node
                .parent_id
                .as_deref()
                .and_then(|parent| self.nodes.get(parent));
            guard += 1;
            if guard > 1000 {
                break;
            }
        }
        depth
    }

    pub fn subtree_ids(&self, id: &str) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut stack = vec![id.to_string()];
        let mut out = Vec::new();
        while let Some(current) = stack.pop() {
            if !seen.insert(current.clone()) || !self.nodes.contains_key(&current) {
                continue;
            }
            out.push(current.clone());
            for kid in self.children_ids(&current) {
                stack.push(kid);
            }
        }
        out
    }

    pub fn effective_color(&self, id: &str) -> &str {
        let mut current = self.nodes.get(id);
        let mut guard = 0;
        while let Some(node) = current {
            if node.id == self.root_id {
                break;
            }
            if let Some(color) = node.color.as_deref() {
                if is_hex(color) {
                    return color;
                }
            }
            current = node
                .parent_id
                .as_deref()
                .and_then(|parent| self.nodes.get(parent));
            guard += 1;
            if guard > 1000 {
                break;
            }
        }
        NEUTRAL_HEX
    }

    pub fn leaf_stats(&self, id: &str) -> (usize, usize) {
        let mut memo: HashMap<String, (usize, usize)> = HashMap::new();
        self.leaf_stats_inner(id, &mut memo)
    }

    fn leaf_stats_inner(
        &self,
        id: &str,
        memo: &mut HashMap<String, (usize, usize)>,
    ) -> (usize, usize) {
        if let Some(found) = memo.get(id) {
            return *found;
        }
        let kids = self.children_ids(id);
        let value = if kids.is_empty() {
            let done = self
                .nodes
                .get(id)
                .map(|n| n.done && id != self.root_id)
                .unwrap_or(false);
            (if id == self.root_id { 0 } else { 1 }, if done { 1 } else { 0 })
        } else {
            let mut total = 0;
            let mut done = 0;
            for kid in kids {
                let (kt, kd) = self.leaf_stats_inner(&kid, memo);
                total += kt;
                done += kd;
            }
            (total, done)
        };
        memo.insert(id.to_string(), value);
        value
    }

    pub fn board_stats(&self) -> (usize, usize) {
        self.leaf_stats(&self.root_id)
    }

    pub fn is_complete(&self) -> bool {
        let (total, done) = self.board_stats();
        total > 0 && done == total
    }

    pub fn sync_ancestors(&mut self, start_parent: Option<&str>) {
        let mut current = start_parent.map(str::to_string);
        let mut guard = 0;
        while let Some(id) = current {
            if id == self.root_id {
                break;
            }
            let kids = self.children_ids(&id);
            if !kids.is_empty() {
                let all_done = kids
                    .iter()
                    .all(|kid| self.nodes.get(kid).map(|n| n.done).unwrap_or(false));
                if let Some(node) = self.nodes.get_mut(&id) {
                    node.done = all_done;
                }
            }
            current = self
                .nodes
                .get(&id)
                .and_then(|n| n.parent_id.clone());
            guard += 1;
            if guard > 1000 {
                break;
            }
        }
    }

    pub fn set_subtree_done(&mut self, id: &str, done: bool) {
        for nid in self.subtree_ids(id) {
            if let Some(node) = self.nodes.get_mut(&nid) {
                node.done = done;
            }
        }
    }

    pub fn toggle_done(&mut self, id: &str) {
        if id == self.root_id {
            return;
        }
        let (want, parent) = match self.nodes.get(id) {
            Some(node) => (!node.done, node.parent_id.clone()),
            None => return,
        };
        self.set_subtree_done(id, want);
        self.sync_ancestors(parent.as_deref());
    }

    pub fn create_node(
        &mut self,
        parent_id: &str,
        text: &str,
        color: Option<&str>,
        x: f32,
        y: f32,
    ) -> Option<String> {
        if !self.nodes.contains_key(parent_id) {
            return None;
        }
        let order = self
            .children_ids(parent_id)
            .iter()
            .filter_map(|id| self.nodes.get(id).map(|n| n.order))
            .max()
            .unwrap_or(0)
            + 1;
        let id = new_id();
        self.nodes.insert(
            id.clone(),
            Node {
                id: id.clone(),
                parent_id: Some(parent_id.to_string()),
                text: text.to_string(),
                done: false,
                color: color.map(str::to_string),
                x,
                y,
                order,
            },
        );
        self.sync_ancestors(Some(parent_id));
        Some(id)
    }

    pub fn delete_subtree(&mut self, id: &str) -> Option<String> {
        if id == self.root_id {
            return None;
        }
        let parent = self
            .nodes
            .get(id)
            .and_then(|node| node.parent_id.clone());
        for nid in self.subtree_ids(id) {
            if nid != self.root_id {
                self.nodes.remove(&nid);
            }
        }
        self.sync_ancestors(parent.as_deref());
        parent
    }

    pub fn move_subtree(&mut self, id: &str, dx: f32, dy: f32) {
        for nid in self.subtree_ids(id) {
            if let Some(node) = self.nodes.get_mut(&nid) {
                node.x = clamp(node.x + dx, -1_000_000.0, 1_000_000.0);
                node.y = clamp(node.y + dy, -1_000_000.0, 1_000_000.0);
            }
        }
    }

    pub fn rename(&mut self, id: &str, text: &str) {
        let clean = clean_text(text);
        if let Some(node) = self.nodes.get_mut(id) {
            node.text = clean;
        }
    }

    pub fn set_color(&mut self, id: &str, color: Option<&str>) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.color = color.and_then(|c| {
                if is_hex(c) {
                    Some(c.to_ascii_lowercase())
                } else {
                    None
                }
            });
        }
    }

    pub fn to_save_file(&self, view: Option<ViewData>) -> SaveFile {
        SaveFile {
            app: "Mindle".into(),
            version: 1,
            root_id: self.root_id.clone(),
            nodes: self.nodes.clone(),
            view,
            updated_at: Some(now_ms()),
        }
    }

    pub fn to_json(&self, view: Option<ViewData>) -> Result<String, String> {
        serde_json::to_string_pretty(&self.to_save_file(view)).map_err(|e| e.to_string())
    }

    pub fn from_json(raw: &str) -> Result<Board, String> {
        let file: SaveFile = serde_json::from_str(raw).map_err(|e| format!("Invalid board file: {e}"))?;
        Board::from_save_file(file)
    }

    pub fn from_save_file(mut file: SaveFile) -> Result<Board, String> {
        if file.nodes.is_empty() {
            return Err("The board has no cards.".into());
        }
        if file.nodes.len() > 1000 {
            return Err("That board is too large (more than 1000 cards).".into());
        }

        let mut root_id = file.root_id.clone();
        if !file.nodes.contains_key(&root_id) {
            root_id = file
                .nodes
                .iter()
                .find(|(_, n)| n.parent_id.is_none())
                .map(|(id, _)| id.clone())
                .or_else(|| file.nodes.keys().next().cloned())
                .ok_or_else(|| "The board has no root card.".to_string())?;
        }

        for (key, node) in file.nodes.iter_mut() {
            node.id = key.clone();
            node.text = clean_text(&node.text);
            node.color = node
                .color
                .as_ref()
                .filter(|c| is_hex(c))
                .map(|c| c.to_ascii_lowercase());
            if !node.x.is_finite() {
                node.x = 0.0;
            }
            if !node.y.is_finite() {
                node.y = 0.0;
            }
            node.x = clamp(node.x, -1_000_000.0, 1_000_000.0);
            node.y = clamp(node.y, -1_000_000.0, 1_000_000.0);
            if key == &root_id {
                node.parent_id = None;
                node.done = false;
            }
        }

        let known: HashSet<String> = file.nodes.keys().cloned().collect();
        let root_for_nodes = root_id.clone();
        for (id, node) in file.nodes.iter_mut() {
            if id == &root_for_nodes {
                continue;
            }
            let valid = node
                .parent_id
                .as_deref()
                .map(|parent| known.contains(parent) && parent != id)
                .unwrap_or(false);
            if !valid {
                node.parent_id = Some(root_for_nodes.clone());
            }
        }

        for id in file.nodes.keys().cloned().collect::<Vec<_>>() {
            let mut current = Some(id.clone());
            let mut guard = 0;
            let mut reaches_root = false;
            while let Some(cur) = current {
                if cur == root_for_nodes {
                    reaches_root = true;
                    break;
                }
                current = file.nodes.get(&cur).and_then(|n| n.parent_id.clone());
                guard += 1;
                if guard > 1000 {
                    break;
                }
            }
            if !reaches_root && id != root_for_nodes {
                if let Some(node) = file.nodes.get_mut(&id) {
                    node.parent_id = Some(root_for_nodes.clone());
                }
            }
        }

        Ok(Board {
            root_id,
            nodes: file.nodes,
        })
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

static ID_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn new_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let count = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("n{:x}{:x}", nanos, count)
}

pub fn clamp(value: f32, min: f32, max: f32) -> f32 {
    value.min(max).max(min)
}

pub fn clean_text(text: &str) -> String {
    let mut out = String::new();
    let mut last_space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    let trimmed = out.trim();
    let value = if trimmed.is_empty() {
        "Untitled".to_string()
    } else {
        trimmed.to_string()
    };
    value.chars().take(240).collect()
}

pub fn is_hex(value: &str) -> bool {
    if value.len() != 7 || !value.starts_with('#') {
        return false;
    }
    value[1..].chars().all(|c| c.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_has_expected_counts() {
        let board = Board::seed();
        assert_eq!(board.children_ids("root").len(), 4);
        let (total, done) = board.board_stats();
        assert_eq!((total, done), (10, 2));
        assert!(!board.is_complete());
    }

    #[test]
    fn branch_toggle_rolls_up() {
        let mut board = Board::seed();
        let work = board
            .children_ids("root")
            .into_iter()
            .find(|id| board.node(id).is_some_and(|n| n.text == "Work"))
            .unwrap();
        let (_, before) = board.board_stats();
        board.toggle_done(&work);
        let (_, after) = board.board_stats();
        assert_eq!(after - before, 2);
        assert!(board.node(&work).unwrap().done);
        assert!(board.node(&board.children_ids(&work)[0]).unwrap().done);
        board.toggle_done(&work);
        let (_, uncheck) = board.board_stats();
        assert_eq!(uncheck, 1);
        assert!(!board.node(&work).unwrap().done);
    }

    #[test]
    fn add_to_done_parent_reopens_it() {
        let mut board = Board::seed();
        let personal = board
            .children_ids("root")
            .into_iter()
            .find(|id| board.node(id).is_some_and(|n| n.text == "Personal"))
            .unwrap();
        let dentist = board
            .children_ids(&personal)
            .into_iter()
            .find(|id| board.node(id).is_some_and(|n| n.text == "Book the dentist"))
            .unwrap();
        assert!(board.node(&dentist).unwrap().done);
        board.create_node(&dentist, "New task", None, 0.0, 0.0);
        assert!(!board.node(&dentist).unwrap().done);
    }

    #[test]
    fn round_trip_preserves_board() {
        let board = Board::seed();
        let json = board.to_json(None).unwrap();
        let loaded = Board::from_json(&json).unwrap();
        assert_eq!(loaded.root_id, board.root_id);
        assert_eq!(loaded.nodes.len(), board.nodes.len());
        assert_eq!(loaded.board_stats(), board.board_stats());
    }

    #[test]
    fn cycles_are_repaired() {
        let json = r#"{
          "rootId": "root",
          "nodes": {
            "root": {"id":"root","parentId":null,"text":"Root"},
            "a": {"id":"a","parentId":"b","text":"A"},
            "b": {"id":"b","parentId":"a","text":"B"}
          }
        }"#;
        let board = Board::from_json(json).unwrap();
        assert_eq!(board.nodes.len(), 3);
        for start in ["a", "b"] {
            let mut current = Some(start.to_string());
            let mut guard = 0;
            let mut reaches_root = false;
            while let Some(id) = current {
                if id == "root" {
                    reaches_root = true;
                    break;
                }
                current = board.node(&id).and_then(|n| n.parent_id.clone());
                guard += 1;
                assert!(guard < 20, "cycle was not repaired");
            }
            assert!(reaches_root, "{start} does not reach the root");
        }
    }

    #[test]
    fn delete_removes_subtree() {
        let mut board = Board::seed();
        let work = board
            .children_ids("root")
            .into_iter()
            .find(|id| board.node(id).is_some_and(|n| n.text == "Work"))
            .unwrap();
        let removed = board.subtree_ids(&work).len();
        let parent = board.delete_subtree(&work);
        assert_eq!(parent.as_deref(), Some("root"));
        assert_eq!(board.nodes.len(), 16 - removed);
    }
}
