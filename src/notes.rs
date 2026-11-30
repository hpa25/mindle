use crate::model::{clean_text, is_hex, new_id};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotesSaveFile {
    #[serde(default = "default_app")]
    pub app: String,
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub notes: BTreeMap<String, Note>,
    #[serde(default)]
    pub selected: Option<String>,
}

fn default_app() -> String {
    "Mindle Notes".to_string()
}

fn default_version() -> u32 {
    1
}

#[derive(Clone, Debug)]
pub struct NotesBoard {
    pub notes: BTreeMap<String, Note>,
    pub selected: Option<String>,
}

impl Default for NotesBoard {
    fn default() -> Self {
        Self::seed()
    }
}

impl NotesBoard {
    pub fn empty() -> Self {
        Self {
            notes: BTreeMap::new(),
            selected: None,
        }
    }

    pub fn seed() -> Self {
        let mut board = Self::empty();
        let id = board.create(
            "Welcome to Mindle Notes",
            "Notes is the place for the context that doesn't fit on a card.\n\n\
Use it for meeting notes, research, links, decisions, or the paragraph you want an \
agent to read before it touches the plan.\n\n\
- Notes are local and autosaved.\n\
- Pin the important ones.\n\
- Version history snapshots notes too.\n\
- Agents can read and write notes through the MCP bridge.",
        );
        board.toggle_pin(&id);
        let id2 = board.create(
            "Working agreement",
            "Before changing the plan, read the current tasks, ideas and notes. \
Prefer small, reversible edits. Keep the project title current.",
        );
        board.selected = Some(id2);
        board
    }

    pub fn create(&mut self, title: &str, body: &str) -> String {
        let now = now_ms();
        let id = new_id();
        self.notes.insert(
            id.clone(),
            Note {
                id: id.clone(),
                title: clean_title(title),
                body: clean_body(body),
                color: None,
                pinned: false,
                created_at: now,
                updated_at: now,
            },
        );
        self.selected = Some(id.clone());
        id
    }

    pub fn note(&self, id: &str) -> Option<&Note> {
        self.notes.get(id)
    }

    pub fn len(&self) -> usize {
        self.notes.len()
    }

    pub fn select(&mut self, id: &str) {
        if self.notes.contains_key(id) {
            self.selected = Some(id.to_string());
        }
    }

    pub fn selected_note(&self) -> Option<&Note> {
        self.selected
            .as_deref()
            .and_then(|id| self.notes.get(id))
    }

    pub fn delete(&mut self, id: &str) -> bool {
        if self.notes.remove(id).is_none() {
            return false;
        }
        if self.selected.as_deref() == Some(id) {
            self.selected = self.ordered_ids().first().cloned();
        }
        true
    }

    pub fn set_title(&mut self, id: &str, title: &str) {
        if let Some(note) = self.notes.get_mut(id) {
            note.title = clean_title(title);
            note.updated_at = now_ms();
        }
    }

    pub fn set_body(&mut self, id: &str, body: &str) {
        if let Some(note) = self.notes.get_mut(id) {
            note.body = clean_body(body);
            note.updated_at = now_ms();
        }
    }

    pub fn set_color(&mut self, id: &str, color: Option<&str>) {
        if let Some(note) = self.notes.get_mut(id) {
            note.color = color.and_then(|c| {
                if is_hex(c) {
                    Some(c.to_ascii_lowercase())
                } else {
                    None
                }
            });
            note.updated_at = now_ms();
        }
    }

    pub fn toggle_pin(&mut self, id: &str) {
        if let Some(note) = self.notes.get_mut(id) {
            note.pinned = !note.pinned;
            note.updated_at = now_ms();
        }
    }

    pub fn ordered_ids(&self) -> Vec<String> {
        let mut ids: Vec<&Note> = self.notes.values().collect();
        ids.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.updated_at.cmp(&a.updated_at))
                .then_with(|| b.id.cmp(&a.id))
        });
        ids.into_iter().map(|n| n.id.clone()).collect()
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(&NotesSaveFile {
            app: "Mindle Notes".into(),
            version: 1,
            notes: self.notes.clone(),
            selected: self.selected.clone(),
        })
        .map_err(|e| e.to_string())
    }

    pub fn from_json(raw: &str) -> Result<NotesBoard, String> {
        let file: NotesSaveFile =
            serde_json::from_str(raw).map_err(|e| format!("Invalid notes file: {e}"))?;
        NotesBoard::from_save_file(file)
    }

    pub fn from_save_file(mut file: NotesSaveFile) -> Result<NotesBoard, String> {
        if file.notes.len() > 1000 {
            return Err("That notes file is too large (more than 1000 notes).".into());
        }
        let now = now_ms();
        for (key, note) in file.notes.iter_mut() {
            note.id = key.clone();
            note.title = clean_title(&note.title);
            note.body = clean_body(&note.body);
            note.color = note
                .color
                .as_ref()
                .filter(|c| is_hex(c))
                .map(|c| c.to_ascii_lowercase());
            if note.created_at == 0 {
                note.created_at = now;
            }
            if note.updated_at == 0 {
                note.updated_at = note.created_at;
            }
        }
        let mut board = NotesBoard {
            notes: file.notes,
            selected: file.selected,
        };
        if board
            .selected
            .as_deref()
            .map(|id| !board.notes.contains_key(id))
            .unwrap_or(true)
        {
            board.selected = board.ordered_ids().first().cloned();
        }
        Ok(board)
    }
}

pub fn clean_title(title: &str) -> String {
    let clean = clean_text(title);
    if clean == "Untitled" {
        "Untitled note".to_string()
    } else {
        clean
    }
}

pub fn clean_body(body: &str) -> String {
    let normalized = body.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::new();
    for line in normalized.lines() {
        let trimmed = line
            .chars()
            .filter(|c| *c != '\0')
            .collect::<String>()
            .trim_end()
            .to_string();
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&trimmed);
    }
    out.trim().chars().take(50_000).collect()
}

pub fn preview(note: &Note) -> String {
    for line in note.body.lines() {
        let line = line.trim();
        if !line.is_empty() {
            let mut preview: String = line.chars().take(90).collect();
            if line.chars().count() > 90 {
                preview.push('…');
            }
            return preview;
        }
    }
    "No content yet".to_string()
}

pub fn word_count(body: &str) -> usize {
    body.split_whitespace().count()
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
    fn seed_has_two_notes_and_selection() {
        let board = NotesBoard::seed();
        assert_eq!(board.len(), 2);
        assert!(board.selected_note().is_some());
    }

    #[test]
    fn pinned_notes_sort_first() {
        let mut board = NotesBoard::empty();
        let a = board.create("A", "first");
        let b = board.create("B", "second");
        board.toggle_pin(&a);
        assert_eq!(board.ordered_ids()[0], a);
        assert_eq!(board.ordered_ids()[1], b);
    }

    #[test]
    fn body_preserves_newlines() {
        let body = clean_body("line one\r\nline two\r\n\r\nline four");
        assert_eq!(body, "line one\nline two\n\nline four");
    }

    #[test]
    fn round_trip_preserves_notes() {
        let board = NotesBoard::seed();
        let json = board.to_json().unwrap();
        let loaded = NotesBoard::from_json(&json).unwrap();
        assert_eq!(loaded.len(), board.len());
        assert_eq!(loaded.selected, board.selected);
    }

    #[test]
    fn delete_selects_another_note() {
        let mut board = NotesBoard::seed();
        let id = board.selected.clone().unwrap();
        assert!(board.delete(&id));
        assert!(board.selected_note().is_some());
        assert_eq!(board.len(), 1);
    }
}
