use std::collections::VecDeque;
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_UNICODETEXT;

const MAX_ITEMS: usize = 25;
const MAX_CHARS: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipItem {
    pub text: String,
    pub pinned: bool,
}

pub struct ClipboardHistory {
    pub items: VecDeque<ClipItem>,
}

impl ClipboardHistory {
    pub fn new() -> Self {
        Self {
            items: VecDeque::with_capacity(MAX_ITEMS),
        }
    }

    pub fn push_text(&mut self, text: String) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        let capped: String = text.chars().take(MAX_CHARS).collect();
        let was_pinned = self
            .items
            .iter()
            .find(|i| i.text == capped)
            .map(|i| i.pinned)
            .unwrap_or(false);
        if self
            .items
            .front()
            .map(|i| i.text == capped && i.pinned == was_pinned)
            .unwrap_or(false)
        {
            return;
        }
        self.items.retain(|i| i.text != capped);
        if was_pinned {
            self.items.push_front(ClipItem {
                text: capped,
                pinned: true,
            });
        } else {
            let insert_at = self.items.iter().take_while(|i| i.pinned).count();
            self.items.insert(
                insert_at,
                ClipItem {
                    text: capped,
                    pinned: false,
                },
            );
        }
        self.enforce_limit();
    }

    fn enforce_limit(&mut self) {
        while self.items.len() > MAX_ITEMS {
            if let Some(pos) = self.items.iter().rposition(|i| !i.pinned) {
                self.items.remove(pos);
            } else {
                break;
            }
        }
    }

    pub fn capture_current(&mut self, hwnd: HWND) {
        if let Some(text) = read_clipboard_text(hwnd) {
            self.push_text(text);
        }
    }

    pub fn copy_to_clipboard(&mut self, hwnd: HWND, text: &str) -> bool {
        if write_clipboard_text(hwnd, text) {
            self.push_text(text.to_string());
            true
        } else {
            false
        }
    }

    pub fn toggle_pin(&mut self, idx: usize) {
        if idx >= self.items.len() {
            return;
        }
        let mut item = self.items.remove(idx).unwrap();
        item.pinned = !item.pinned;
        if item.pinned {
            self.items.push_front(item);
        } else {
            let insert_at = self.items.iter().take_while(|i| i.pinned).count();
            self.items.insert(insert_at, item);
        }
    }

    pub fn remove(&mut self, idx: usize) {
        if idx < self.items.len() {
            self.items.remove(idx);
        }
    }

    pub fn clear_unpinned(&mut self) {
        if self.items.iter().any(|i| !i.pinned) {
            self.items.retain(|i| i.pinned);
        } else {
            self.items.clear();
        }
    }

    pub fn filtered_indices(&self, query: &str) -> Vec<usize> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return (0..self.items.len()).collect();
        }
        self.items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.text.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    }
}

pub fn read_clipboard_text(hwnd: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(hwnd).is_err() {
            return None;
        }
        let result = (|| {
            let handle = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
            let hglobal = HGLOBAL(handle.0);
            let ptr = GlobalLock(hglobal) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while len < MAX_CHARS && *ptr.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let s = String::from_utf16_lossy(slice);
            let _ = GlobalUnlock(hglobal);
            Some(s)
        })();
        let _ = CloseClipboard();
        result
    }
}

pub fn write_clipboard_text(hwnd: HWND, text: &str) -> bool {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let byte_len = wide.len() * 2;
    unsafe {
        let Ok(hmem) = GlobalAlloc(GMEM_MOVEABLE, byte_len) else {
            return false;
        };
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);

        if OpenClipboard(hwnd).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let ok = SetClipboardData(CF_UNICODETEXT.0 as u32, HANDLE(hmem.0)).is_ok();
        let _ = CloseClipboard();
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_protects_from_eviction_and_clear_unpinned() {
        let mut hist = ClipboardHistory::new();
        hist.push_text("important".to_string());
        hist.toggle_pin(0);
        for i in 0..30 {
            hist.push_text(format!("item {i}"));
        }
        assert_eq!(hist.items.front().unwrap().text, "important");
        assert!(hist.items.front().unwrap().pinned);
        assert_eq!(hist.items.len(), MAX_ITEMS);

        hist.clear_unpinned();
        assert_eq!(hist.items.len(), 1);
        assert_eq!(hist.items[0].text, "important");
    }

    #[test]
    fn filter_and_remove_work_case_insensitively() {
        let mut hist = ClipboardHistory::new();
        hist.push_text("Hello World".to_string());
        hist.push_text("Привет мир".to_string());
        hist.push_text("cargo build".to_string());

        let hits = hist.filtered_indices("world");
        assert_eq!(hits.len(), 1);
        assert_eq!(hist.items[hits[0]].text, "Hello World");

        let ru_hits = hist.filtered_indices("МИР");
        assert_eq!(ru_hits.len(), 1);
        hist.remove(ru_hits[0]);
        assert!(hist.filtered_indices("мир").is_empty());
    }
}
