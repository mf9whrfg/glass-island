use std::collections::VecDeque;
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_UNICODETEXT;

const MAX_ITEMS: usize = 25;
const MAX_CHARS: usize = 4096;

pub struct ClipboardHistory {
    pub items: VecDeque<String>,
}

impl ClipboardHistory {
    pub fn new() -> Self {
        Self {
            items: VecDeque::with_capacity(MAX_ITEMS),
        }
    }

    pub fn capture_current(&mut self, hwnd: HWND) {
        if let Some(text) = read_clipboard_text(hwnd) {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return;
            }
            let capped: String = text.chars().take(MAX_CHARS).collect();
            if self.items.front().map(|s| s == &capped).unwrap_or(false) {
                return;
            }
            self.items.retain(|s| s != &capped);
            self.items.push_front(capped);
            while self.items.len() > MAX_ITEMS {
                self.items.pop_back();
            }
        }
    }

    pub fn copy_to_clipboard(&mut self, hwnd: HWND, text: &str) -> bool {
        if write_clipboard_text(hwnd, text) {
            self.items.retain(|s| s != text);
            self.items.push_front(text.to_string());
            while self.items.len() > MAX_ITEMS {
                self.items.pop_back();
            }
            true
        } else {
            false
        }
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
