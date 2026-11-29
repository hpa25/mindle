use crate::model::{clamp, clean_text, is_hex, new_id, ViewData};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

pub const IDEA_WIDTH: f32 = 246.0;
pub const IDEA_BASE_HEIGHT: f32 = 104.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdeaNode {
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default)]
    pub links: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdeaSaveFile {
    #[serde(default = "default_app")]
    pub app: String,
    #[serde(default = "default_version")]
    pub version: u32,
    pub nodes: BTreeMap<String, IdeaNode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<ViewData>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<u64>,
}

fn default_app() -> String {
    "Mindle Ideas".to_string()
}

fn default_version() -> u32 {
    1
}

#[derive(Clone, Debug)]
pub struct IdeaBoard {
    pub nodes: BTreeMap<String, IdeaNode>,
}

impl Default for IdeaBoard {
    fn default() -> Self {
        Self::seed()
    }
}

impl IdeaBoard {
    pub fn empty() -> Self {
        Self {
            nodes: BTreeMap::new(),
        }
    }

    pub fn seed() -> Self {
        let mut board = Self::empty();
        let center = board.add_seed(
            "Shape the next release",
            "A calmer way to turn a fuzzy thought into a branch of concrete possibilities.",
            None,
            0.0,
            0.0,
        );
        let audience = board.add_seed(
            "Who is this for?",
            "Creators, planners, small teams, and anyone who thinks in branches instead of lists.",
            Some("#ef6f5e"),
            -340.0,
            -170.0,
        );
        let format = board.add_seed(
            "What does it feel like?",
            "Fast capture, quiet canvas, visible connections. No forms, no setup, no pressure.",
            Some("#4f91d6"),
            310.0,
            -175.0,
        );
        let ritual = board.add_seed(
            "Weekly review ritual",
            "Open the board, pick one thread, add three new nodes, connect the strongest pair.",
            Some("#57a773"),
            -330.0,
            175.0,
        );
        let mobile = board.add_seed(
            "Capture from anywhere",
            "A tiny quick-add surface for phone notes that lands in the right idea cluster.",
            Some("#8a71d8"),
            310.0,
            185.0,
        );
        let template = board.add_seed(
            "Idea templates",
            "Starter clusters for launches, trips, writing, and product decisions.",
            Some("#e2a03f"),
            0.0,
            330.0,
        );
        board.add_link(&center, &audience);
        board.add_link(&center, &format);
        board.add_link(&center, &ritual);
        board.add_link(&center, &mobile);
        board.add_link(&center, &template);
        board.add_link(&audience, &ritual);
        board.add_link(&format, &mobile);
        board
    }

    fn add_seed(
        &mut self,
        text: &str,
        note: &str,
        color: Option<&str>,
        x: f32,
        y: f32,
    ) -> String {
        let id = new_id();
        self.nodes.insert(
            id.clone(),
            IdeaNode {
                id: id.clone(),
                text: text.to_string(),
                note: note.to_string(),
                color: color.map(|c| c.to_string()),
                x,
                y,
                links: Vec::new(),
            },
        );
        id
    }

    pub fn node(&self, id: &str) -> Option<&IdeaNode> {
        self.nodes.get(id)
    }

    pub fn node_mut(&mut self, id: &str) -> Option<&mut IdeaNode> {
        self.nodes.get_mut(id)
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn link_count(&self) -> usize {
        self.nodes.values().map(|n| n.links.len()).sum::<usize>() / 2
    }

    pub fn create_node(&mut self, text: &str, x: f32, y: f32) -> String {
        let id = new_id();
        self.nodes.insert(
            id.clone(),
            IdeaNode {
                id: id.clone(),
                text: clean_text(text),
                note: String::new(),
                color: None,
                x,
                y,
                links: Vec::new(),
            },
        );
        id
    }

    pub fn delete_node(&mut self, id: &str) -> bool {
        if self.nodes.remove(id).is_none() {
            return false;
        }
        for node in self.nodes.values_mut() {
            node.links.retain(|link| link != id);
        }
        true
    }

    pub fn rename(&mut self, id: &str, text: &str) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.text = clean_text(text);
        }
    }

    pub fn set_note(&mut self, id: &str, note: &str) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.note = clean_note(note);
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

    pub fn move_node(&mut self, id: &str, dx: f32, dy: f32) {
        if let Some(node) = self.nodes.get_mut(id) {
            node.x = clamp(node.x + dx, -1_000_000.0, 1_000_000.0);
            node.y = clamp(node.y + dy, -1_000_000.0, 1_000_000.0);
        }
    }

    pub fn add_link(&mut self, a: &str, b: &str) -> bool {
        if a == b || !self.nodes.contains_key(a) || !self.nodes.contains_key(b) {
            return false;
        }
        let mut changed = false;
        if let Some(node) = self.nodes.get_mut(a) {
            if !node.links.iter().any(|id| id == b) {
                node.links.push(b.to_string());
                node.links.sort();
                node.links.dedup();
                changed = true;
            }
        }
        if let Some(node) = self.nodes.get_mut(b) {
            if !node.links.iter().any(|id| id == a) {
                node.links.push(a.to_string());
                node.links.sort();
                node.links.dedup();
                changed = true;
            }
        }
        changed
    }

    pub fn remove_link(&mut self, a: &str, b: &str) -> bool {
        let mut changed = false;
        if let Some(node) = self.nodes.get_mut(a) {
            let before = node.links.len();
            node.links.retain(|id| id != b);
            changed |= before != node.links.len();
        }
        if let Some(node) = self.nodes.get_mut(b) {
            let before = node.links.len();
            node.links.retain(|id| id != a);
            changed |= before != node.links.len();
        }
        changed
    }

    #[allow(dead_code)]
    pub fn has_link(&self, a: &str, b: &str) -> bool {
        self.nodes
            .get(a)
            .map(|n| n.links.iter().any(|id| id == b))
            .unwrap_or(false)
    }

    pub fn linked_ids(&self, id: &str) -> Vec<String> {
        self.nodes
            .get(id)
            .map(|n| n.links.clone())
            .unwrap_or_default()
    }

    pub fn to_save_file(&self, view: Option<ViewData>) -> IdeaSaveFile {
        IdeaSaveFile {
            app: "Mindle Ideas".into(),
            version: 1,
            nodes: self.nodes.clone(),
            view,
            updated_at: Some(now_ms()),
        }
    }

    pub fn to_json(&self, view: Option<ViewData>) -> Result<String, String> {
        serde_json::to_string_pretty(&self.to_save_file(view)).map_err(|e| e.to_string())
    }

    pub fn from_json(raw: &str) -> Result<IdeaBoard, String> {
        let file: IdeaSaveFile =
            serde_json::from_str(raw).map_err(|e| format!("Invalid idea board file: {e}"))?;
        IdeaBoard::from_save_file(file)
    }

    pub fn from_save_file(mut file: IdeaSaveFile) -> Result<IdeaBoard, String> {
        if file.nodes.len() > 500 {
            return Err("That idea board is too large (more than 500 nodes).".into());
        }
        let known: HashSet<String> = file.nodes.keys().cloned().collect();
        for (key, node) in file.nodes.iter_mut() {
            node.id = key.clone();
            node.text = clean_text(&node.text);
            node.note = clean_note(&node.note);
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
            node.links.retain(|id| id != key && known.contains(id));
            node.links.sort();
            node.links.dedup();
        }
        let keys: Vec<String> = file.nodes.keys().cloned().collect();
        for id in keys {
            let links = file.nodes.get(&id).map(|n| n.links.clone()).unwrap_or_default();
            for link in links {
                if let Some(other) = file.nodes.get_mut(&link) {
                    if !other.links.iter().any(|candidate| candidate == &id) {
                        other.links.push(id.clone());
                        other.links.sort();
                        other.links.dedup();
                    }
                }
            }
        }
        Ok(IdeaBoard { nodes: file.nodes })
    }
}

pub fn clean_note(note: &str) -> String {
    let normalized = note.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::new();
    let mut last_blank = false;
    for line in normalized.lines() {
        let clean = line
            .chars()
            .filter(|c| *c != '\0')
            .collect::<String>()
            .trim()
            .to_string();
        if clean.is_empty() {
            if !last_blank && !out.is_empty() {
                out.push('\n');
            }
            last_blank = true;
        } else {
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&clean);
            last_blank = false;
        }
    }
    out.trim().chars().take(1200).collect()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_has_links() {
        let board = IdeaBoard::seed();
        assert_eq!(board.len(), 6);
        assert_eq!(board.link_count(), 7);
    }

    #[test]
    fn links_are_symmetric_and_deduplicated() {
        let mut board = IdeaBoard::empty();
        let a = board.create_node("A", 0.0, 0.0);
        let b = board.create_node("B", 10.0, 10.0);
        assert!(board.add_link(&a, &b));
        assert!(!board.add_link(&b, &a));
        assert_eq!(board.node(&a).unwrap().links, vec![b.clone()]);
        assert_eq!(board.node(&b).unwrap().links, vec![a.clone()]);
        assert_eq!(board.link_count(), 1);
    }

    #[test]
    fn delete_removes_links() {
        let mut board = IdeaBoard::seed();
        let center = board
            .nodes
            .values()
            .find(|n| n.text == "Shape the next release")
            .unwrap()
            .id
            .clone();
        let links = board.linked_ids(&center);
        assert!(!links.is_empty());
        board.delete_node(&center);
        assert!(board.nodes.values().all(|n| !n.links.contains(&center)));
    }

    #[test]
    fn round_trip_preserves_links() {
        let board = IdeaBoard::seed();
        let json = board.to_json(None).unwrap();
        let loaded = IdeaBoard::from_json(&json).unwrap();
        assert_eq!(loaded.len(), board.len());
        assert_eq!(loaded.link_count(), board.link_count());
    }
}
