use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Backend {
    Git,
    Snapshots,
}

#[derive(Clone, Debug)]
pub struct VersionEntry {
    pub id: String,
    pub date: String,
    pub summary: String,
}

#[derive(Clone, Debug)]
pub struct VersionStatus {
    pub backend: Backend,
    pub location: PathBuf,
    pub message: String,
    pub entries: Vec<VersionEntry>,
}

impl VersionStatus {
    pub fn backend_label(&self) -> &'static str {
        match self.backend {
            Backend::Git => "Git",
            Backend::Snapshots => "Local snapshots",
        }
    }
}

pub fn status(data_dir: &Path) -> VersionStatus {
    if git_available() {
        match ensure_repo(data_dir).and_then(|repo| git_log(&repo)) {
            Ok(entries) => {
                let message = if entries.is_empty() {
                    "No snapshots yet. Commit one to start the timeline.".to_string()
                } else {
                    "Git-backed history. Restore any snapshot; your current board is kept in undo.".to_string()
                };
                return VersionStatus {
                    backend: Backend::Git,
                    location: repo_dir(data_dir),
                    message: message.into(),
                    entries,
                };
            }
            Err(err) => {
                return VersionStatus {
                    backend: Backend::Snapshots,
                    location: snapshot_dir(data_dir),
                    message: format!("Git is unavailable ({err}); using local snapshots."),
                    entries: snapshot_entries(data_dir),
                };
            }
        }
    }
    VersionStatus {
        backend: Backend::Snapshots,
        location: snapshot_dir(data_dir),
        message: "Git is not installed; using local snapshot folders instead.".into(),
        entries: snapshot_entries(data_dir),
    }
}

pub fn commit(
    data_dir: &Path,
    board_json: &str,
    ideas_json: &str,
    notes_json: &str,
) -> Result<VersionStatus, String> {
    if git_available() {
        match commit_git(data_dir, board_json, ideas_json, notes_json) {
            Ok(committed) => {
                let mut next = status(data_dir);
                next.message = if committed {
                    "Snapshot committed to Git.".into()
                } else {
                    "No changes since the last snapshot.".into()
                };
                return Ok(next);
            }
            Err(err) => {
                let id = save_snapshot(data_dir, board_json, ideas_json, notes_json)?;
                let mut next = status(data_dir);
                next.message = format!("Git failed ({err}); saved local snapshot {id}.");
                return Ok(next);
            }
        }
    }
    let id = save_snapshot(data_dir, board_json, ideas_json, notes_json)?;
    let mut next = status(data_dir);
    next.message = format!("Saved local snapshot {id}.");
    Ok(next)
}

pub fn restore(
    data_dir: &Path,
    entry: &VersionEntry,
) -> Result<(String, String, String), String> {
    if let Some(hash) = entry.id.strip_prefix("git:") {
        if hash.len() < 7
            || hash.len() > 40
            || !hash.chars().all(|c| c.is_ascii_hexdigit())
        {
            return Err("That Git snapshot reference is invalid.".into());
        }
        let repo = repo_dir(data_dir);
        let board = git_show(&repo, hash, "board.json")?;
        let ideas = git_show(&repo, hash, "ideas.json")?;
        let notes = git_show(&repo, hash, "notes.json")
            .unwrap_or_else(|_| String::new());
        return Ok((board, ideas, notes));
    }
    if let Some(id) = entry.id.strip_prefix("snap:") {
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err("That snapshot reference is invalid.".into());
        }
        let folder = snapshot_dir(data_dir).join(id);
        let board = fs::read_to_string(folder.join("board.json"))
            .map_err(|e| format!("Could not read snapshot board: {e}"))?;
        let ideas = fs::read_to_string(folder.join("ideas.json"))
            .map_err(|e| format!("Could not read snapshot ideas: {e}"))?;
        let notes = fs::read_to_string(folder.join("notes.json"))
            .unwrap_or_else(|_| String::new());
        return Ok((board, ideas, notes));
    }
    Err("Unknown snapshot type.".into())
}

pub fn open_folder(data_dir: &Path) {
    let folder = if git_available() {
        repo_dir(data_dir)
    } else {
        snapshot_dir(data_dir)
    };
    let _ = fs::create_dir_all(&folder);
    #[cfg(windows)]
    {
        let _ = Command::new("explorer").arg(&folder).spawn();
    }
}

fn git_available() -> bool {
    command("git", &["--version"])
        .map(|out| out.status.success())
        .unwrap_or(false)
}

fn ensure_repo(data_dir: &Path) -> Result<PathBuf, String> {
    let repo = repo_dir(data_dir);
    fs::create_dir_all(&repo).map_err(|e| format!("Could not create version folder: {e}"))?;
    if !repo.join(".git").exists() {
        run_git(&repo, &["init", "-q"])?;
    }
    let _ = run_git(&repo, &["config", "user.name", "Mindle"]);
    let _ = run_git(&repo, &["config", "user.email", "mindle@local"]);
    Ok(repo)
}

fn commit_git(
    data_dir: &Path,
    board_json: &str,
    ideas_json: &str,
    notes_json: &str,
) -> Result<bool, String> {
    let repo = ensure_repo(data_dir)?;
    write_atomic(&repo.join("board.json"), board_json)?;
    write_atomic(&repo.join("ideas.json"), ideas_json)?;
    write_atomic(&repo.join("notes.json"), notes_json)?;
    run_git(&repo, &["add", "--", "board.json", "ideas.json", "notes.json"])?;
    let changed = run_git(&repo, &["diff", "--cached", "--quiet"])
        .map(|out| !out.status.success())
        .unwrap_or(true);
    if !changed {
        return Ok(false);
    }
    let message = format!("Mindle snapshot {}", now_stamp());
    run_git(&repo, &["commit", "-q", "-m", &message])?;
    Ok(true)
}

fn git_log(repo: &Path) -> Result<Vec<VersionEntry>, String> {
    let out = run_git(
        repo,
        &[
            "log",
            "--max-count=30",
            "--date=format:%Y-%m-%d %H:%M",
            "--pretty=format:%H%x1f%ad%x1f%s",
        ],
    )?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if stderr.contains("does not have any commits") || stderr.contains("your current branch") {
            return Ok(Vec::new());
        }
        return Err(if stderr.is_empty() {
            "Could not read Git history.".into()
        } else {
            stderr
        });
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut entries = Vec::new();
    for line in text.lines() {
        let mut parts = line.splitn(3, '\u{1f}');
        let hash = parts.next().unwrap_or_default();
        let date = parts.next().unwrap_or_default();
        let summary = parts.next().unwrap_or("Mindle snapshot");
        if hash.len() >= 7 {
            entries.push(VersionEntry {
                id: format!("git:{hash}"),
                date: date.to_string(),
                summary: summary.to_string(),
            });
        }
    }
    Ok(entries)
}

fn git_show(repo: &Path, hash: &str, name: &str) -> Result<String, String> {
    let spec = format!("{hash}:{name}");
    let out = run_git(repo, &["show", &spec])?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("Snapshot is missing {name}.")
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn save_snapshot(
    data_dir: &Path,
    board_json: &str,
    ideas_json: &str,
    notes_json: &str,
) -> Result<String, String> {
    let root = snapshot_dir(data_dir);
    fs::create_dir_all(&root).map_err(|e| format!("Could not create snapshot folder: {e}"))?;
    let base = now_stamp();
    let mut id = base.clone();
    let mut counter = 1;
    while root.join(&id).exists() {
        id = format!("{base}-{counter}");
        counter += 1;
    }
    let folder = root.join(&id);
    fs::create_dir_all(&folder).map_err(|e| format!("Could not create snapshot: {e}"))?;
    write_atomic(&folder.join("board.json"), board_json)?;
    write_atomic(&folder.join("ideas.json"), ideas_json)?;
    write_atomic(&folder.join("notes.json"), notes_json)?;
    let info = format!(
        "Mindle snapshot\nCreated: {}\nContains: board.json, ideas.json, notes.json\n",
        id
    );
    write_atomic(&folder.join("info.txt"), &info)?;
    Ok(id)
}

fn snapshot_entries(data_dir: &Path) -> Vec<VersionEntry> {
    let root = snapshot_dir(data_dir);
    let Ok(read) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut entries: Vec<VersionEntry> = read
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter_map(|entry| {
            let id = entry.file_name().to_string_lossy().to_string();
            let date = display_stamp(&id);
            Some(VersionEntry {
                id: format!("snap:{id}"),
                date,
                summary: "Local snapshot".into(),
            })
        })
        .collect();
    entries.sort_by(|a, b| b.id.cmp(&a.id));
    entries.truncate(30);
    entries
}

fn run_git(repo: &Path, args: &[&str]) -> Result<Output, String> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(repo).args(args);
    hide_console(&mut cmd);
    cmd.output()
        .map_err(|e| format!("Could not run Git: {e}"))
}

fn command(program: &str, args: &[&str]) -> Result<Output, String> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    hide_console(&mut cmd);
    cmd.output()
        .map_err(|e| format!("Could not run {program}: {e}"))
}

fn hide_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
}

fn write_atomic(path: &Path, contents: &str) -> Result<(), String> {
    fs::write(path, contents).map_err(|e| format!("Could not write {}: {e}", path.display()))
}

fn repo_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("versions")
}

fn snapshot_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("snapshots")
}

fn now_stamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let (y, m, d, hh, mm, ss) = civil_time(seconds);
    format!("{y:04}-{m:02}-{d:02}_{hh:02}-{mm:02}-{ss:02}")
}

fn display_stamp(id: &str) -> String {
    let core = id.split('-').next().unwrap_or(id);
    let (date, time) = core.split_once('_').unwrap_or((core, ""));
    let time = time.replace('-', ":");
    if time.is_empty() {
        date.to_string()
    } else {
        format!("{date} {time}")
    }
}

fn civil_time(seconds: i64) -> (i32, u32, u32, u32, u32, u32) {
    let days = seconds.div_euclid(86_400);
    let secs = seconds.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    let hh = (secs / 3600) as u32;
    let mm = ((secs % 3600) / 60) as u32;
    let ss = (secs % 60) as u32;
    (y, m, d, hh, mm, ss)
}

fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    (y as i32 + if m <= 2 { 1 } else { 0 }, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_date_is_sane() {
        let (y, m, d, _, _, _) = civil_time(1_700_000_000);
        assert_eq!((y, m, d), (2023, 11, 14));
    }

    #[test]
    fn stamp_round_trips_loosely() {
        let stamp = now_stamp();
        assert!(stamp.len() >= 19);
        assert!(stamp.contains('_'));
    }

    #[test]
    fn commit_and_restore_round_trip() {
        let dir = std::env::temp_dir().join(format!("mindle-version-test-{}", now_stamp()));
        let _ = fs::remove_dir_all(&dir);
        let board = r#"{"rootId":"root","nodes":{"root":{"id":"root","parentId":null,"text":"Root"}}}"#;
        let ideas = r#"{"nodes":{}}"#;
        let notes = r#"{"notes":{}}"#;
        let status = commit(&dir, board, ideas, notes).expect("commit snapshot");
        assert!(!status.entries.is_empty(), "snapshot should be listed");
        let restored = restore(&dir, &status.entries[0]).expect("restore snapshot");
        assert_eq!(restored.0, board);
        assert_eq!(restored.1, ideas);
        assert_eq!(restored.2, notes);
        let _ = fs::remove_dir_all(&dir);
    }
}
