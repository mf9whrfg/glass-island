use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, RwLock,
};
use std::thread;
use windows::core::PCWSTR;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

const MAX_ENTRIES: usize = 50_000;
const MAX_DEPTH: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    App,
    Folder,
    File,
}

#[derive(Debug, Clone)]
pub struct IndexEntry {
    pub name: String,
    pub name_lower: String,
    pub dir: Arc<str>,
    pub kind: ItemKind,
}

impl IndexEntry {
    pub fn full_path(&self) -> String {
        if self.dir.ends_with('\\') || self.dir.ends_with('/') {
            format!("{}{}", self.dir, self.name)
        } else {
            format!("{}\\{}", self.dir, self.name)
        }
    }
}

#[derive(Debug, Clone)]
pub struct SearchHit {
    pub name: String,
    pub dir: String,
    pub full_path: String,
    pub kind: ItemKind,
    pub score: i32,
}

pub struct FileIndexer {
    entries: Arc<RwLock<Vec<IndexEntry>>>,
    indexing: Arc<AtomicBool>,
}

impl FileIndexer {
    pub fn new(extra_dirs: Vec<String>) -> Self {
        let me = Self {
            entries: Arc::new(RwLock::new(Vec::new())),
            indexing: Arc::new(AtomicBool::new(false)),
        };
        me.reindex(extra_dirs);
        me
    }

    pub fn is_indexing(&self) -> bool {
        self.indexing.load(Ordering::Relaxed)
    }

    pub fn count(&self) -> usize {
        self.entries.read().map(|v| v.len()).unwrap_or(0)
    }

    pub fn reindex(&self, extra_dirs: Vec<String>) {
        if self.indexing.swap(true, Ordering::SeqCst) {
            return;
        }
        let entries_arc = Arc::clone(&self.entries);
        let indexing_arc = Arc::clone(&self.indexing);

        thread::spawn(move || {
            let collected = build_index(&extra_dirs);
            if let Ok(mut guard) = entries_arc.write() {
                *guard = collected;
            }
            indexing_arc.store(false, Ordering::SeqCst);
        });
    }

    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchHit> {
        let q = query.trim().to_lowercase();
        let guard = match self.entries.read() {
            Ok(g) => g,
            Err(_) => return Vec::new(),
        };

        if q.is_empty() {
            // Surface Start Menu apps first when search is opened with an empty query.
            return guard
                .iter()
                .filter(|e| e.kind == ItemKind::App)
                .take(limit)
                .map(|e| SearchHit {
                    name: e.name.clone(),
                    dir: e.dir.to_string(),
                    full_path: e.full_path(),
                    kind: e.kind,
                    score: 100,
                })
                .collect();
        }

        let q_chars: Vec<char> = q.chars().collect();
        let mut hits: Vec<SearchHit> = Vec::new();

        for entry in guard.iter() {
            if let Some(score) = score_entry(entry, &q, &q_chars) {
                hits.push(SearchHit {
                    name: entry.name.clone(),
                    dir: entry.dir.to_string(),
                    full_path: entry.full_path(),
                    kind: entry.kind,
                    score,
                });
            }
        }

        hits.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| a.name.len().cmp(&b.name.len()))
                .then_with(|| a.name.cmp(&b.name))
        });
        hits.truncate(limit);
        hits
    }
}

fn score_entry(entry: &IndexEntry, q: &str, q_chars: &[char]) -> Option<i32> {
    let base = match entry.kind {
        ItemKind::App => 140,
        ItemKind::Folder => 40,
        ItemKind::File => 0,
    };

    if entry.name_lower == q {
        return Some(base + 1000);
    }
    if entry.name_lower.starts_with(q) {
        return Some(base + 700 - (entry.name_lower.len() as i32).min(120));
    }
    if let Some(idx) = entry.name_lower.find(q) {
        let boundary_bonus = if idx == 0
            || entry.name_lower[..idx]
                .chars()
                .last()
                .map(|c| " _-.\\".contains(c))
                .unwrap_or(false)
        {
            160
        } else {
            0
        };
        return Some(base + 420 + boundary_bonus - (idx as i32 * 2).min(120));
    }

    // Subsequence fuzzy match over filename only when query has >= 2 characters.
    if q_chars.len() >= 2 {
        let mut qi = 0usize;
        let mut gap_penalty = 0i32;
        let mut last_match = 0usize;
        for (i, c) in entry.name_lower.chars().enumerate() {
            if c == q_chars[qi] {
                if qi > 0 {
                    gap_penalty += ((i - last_match) as i32 - 1).min(20);
                }
                last_match = i;
                qi += 1;
                if qi == q_chars.len() {
                    return Some((base + 220 - gap_penalty).max(base + 20));
                }
            }
        }
    }

    // Fallback: match against directory path for queries like "downloads report".
    let dir_lower = entry.dir.to_lowercase();
    if dir_lower.contains(q) {
        return Some(base + 90);
    }

    None
}

fn build_index(extra_dirs: &[String]) -> Vec<IndexEntry> {
    let mut entries = Vec::with_capacity(4096);
    let mut roots: Vec<(PathBuf, bool)> = Vec::new();

    if let Some(pd) = std::env::var_os("ProgramData") {
        roots.push((
            PathBuf::from(pd).join("Microsoft\\Windows\\Start Menu\\Programs"),
            true,
        ));
    }
    if let Some(app) = std::env::var_os("APPDATA") {
        roots.push((
            PathBuf::from(app).join("Microsoft\\Windows\\Start Menu\\Programs"),
            true,
        ));
    }

    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let p = PathBuf::from(profile);
        for sub in ["Desktop", "Documents", "Downloads", "Pictures", "Videos", "Music"] {
            roots.push((p.join(sub), false));
        }
    }

    for dir in extra_dirs {
        roots.push((PathBuf::from(dir), false));
    }

    let mut queue: VecDeque<(PathBuf, usize, bool)> = VecDeque::new();
    for (root, is_app_root) in roots {
        if root.exists() {
            queue.push_back((root, 0, is_app_root));
        }
    }

    while let Some((dir, depth, is_app_root)) = queue.pop_front() {
        if entries.len() >= MAX_ENTRIES {
            break;
        }
        let Ok(read_dir) = fs::read_dir(&dir) else {
            continue;
        };
        let dir_arc: Arc<str> = Arc::from(dir.to_string_lossy().as_ref());

        for item in read_dir.flatten() {
            if entries.len() >= MAX_ENTRIES {
                break;
            }
            let name_os = item.file_name();
            let name = name_os.to_string_lossy().into_owned();
            if name.starts_with('.') || is_ignored_name(&name) {
                continue;
            }
            let Ok(ft) = item.file_type() else {
                continue;
            };

            if ft.is_dir() {
                if !is_app_root {
                    entries.push(IndexEntry {
                        name_lower: name.to_lowercase(),
                        name: name.clone(),
                        dir: Arc::clone(&dir_arc),
                        kind: ItemKind::Folder,
                    });
                }
                if depth < MAX_DEPTH {
                    queue.push_back((item.path(), depth + 1, is_app_root));
                }
            } else if ft.is_file() {
                if name.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let lower = name.to_lowercase();
                let is_app = is_app_root && (lower.ends_with(".lnk") || lower.ends_with(".exe") || lower.ends_with(".url"));
                let display_name = if is_app {
                    strip_shortcut_ext(&name)
                } else {
                    name
                };
                let kind = if is_app { ItemKind::App } else { ItemKind::File };
                entries.push(IndexEntry {
                    name_lower: display_name.to_lowercase(),
                    name: display_name,
                    dir: Arc::clone(&dir_arc),
                    kind,
                });
            }
        }
    }

    entries
}

fn strip_shortcut_ext(name: &str) -> String {
    for ext in [".lnk", ".url", ".LNK", ".URL"] {
        if let Some(stripped) = name.strip_suffix(ext) {
            return stripped.to_string();
        }
    }
    name.to_string()
}

fn is_ignored_name(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "node_modules" | "target" | ".git" | "__pycache__" | ".venv" | "venv" | "$recycle.bin" | "system volume information"
    )
}

pub fn open_path(path: &str) {
    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

pub fn reveal_in_explorer(path: &str) {
    let exe: Vec<u16> = "explorer.exe\0".encode_utf16().collect();
    let args = format!("/select,\"{}\"", path);
    let args_w: Vec<u16> = args.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        ShellExecuteW(
            None,
            None,
            PCWSTR(exe.as_ptr()),
            PCWSTR(args_w.as_ptr()),
            None,
            SW_SHOWNORMAL,
        );
    }
}

#[allow(dead_code)]
fn _path_exists(p: &Path) -> bool {
    p.exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_cyrillic_and_latin_matches() {
        let dir: Arc<str> = Arc::from("C:\\Users\\user\\Documents");
        let entries = vec![
            IndexEntry {
                name: "Отчет за декабрь.docx".into(),
                name_lower: "отчет за декабрь.docx".into(),
                dir: Arc::clone(&dir),
                kind: ItemKind::File,
            },
            IndexEntry {
                name: "Notepad++".into(),
                name_lower: "notepad++".into(),
                dir: Arc::clone(&dir),
                kind: ItemKind::App,
            },
        ];

        let q1 = "отчет";
        let qc1: Vec<char> = q1.chars().collect();
        assert!(score_entry(&entries[0], q1, &qc1).is_some());

        let q2 = "npp";
        let qc2: Vec<char> = q2.chars().collect();
        assert!(score_entry(&entries[1], q2, &qc2).is_none());

        let q3 = "ntp";
        let qc3: Vec<char> = q3.chars().collect();
        assert!(score_entry(&entries[1], q3, &qc3).is_some());
    }
}
