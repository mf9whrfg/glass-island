use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject, HBITMAP};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos,
    SetForegroundWindow, TrackPopupMenu, HICON, ICONINFO, MF_CHECKED, MF_SEPARATOR, MF_STRING,
    MF_UNCHECKED, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD, WM_APP,
};

use crate::i18n::{tr, Lang};

pub const WM_TRAYICON: u32 = WM_APP + 10;

pub const MENU_SEARCH: usize = 1001;
pub const MENU_CENTER: usize = 1002;
pub const MENU_TOGGLE_SHOW: usize = 1003;
pub const MENU_AUTOSTART: usize = 1004;
pub const MENU_REINDEX: usize = 1005;
pub const MENU_EXIT: usize = 1006;

pub struct TrayIcon {
    hwnd: HWND,
    hicon: HICON,
}

impl TrayIcon {
    pub fn new(hwnd: HWND) -> Self {
        let hicon = create_glass_icon();
        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_TRAYICON,
            hIcon: hicon,
            ..Default::default()
        };
        let tip: Vec<u16> = "GlassIsland (Alt+Space)".encode_utf16().collect();
        let copy_len = tip.len().min(nid.szTip.len() - 1);
        nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);

        unsafe {
            let _ = Shell_NotifyIconW(NIM_ADD, &nid);
        }

        Self { hwnd, hicon }
    }

    pub fn show_context_menu(&self, lang: Lang, autostart: bool, visible: bool) -> Option<usize> {
        unsafe {
            let Ok(hmenu) = CreatePopupMenu() else {
                return None;
            };

            let w_search = to_wide(tr(lang, "tray_search"));
            let w_center = to_wide(tr(lang, "tray_center"));
            let w_toggle = to_wide(if visible {
                tr(lang, "tray_hide")
            } else {
                tr(lang, "tray_show")
            });
            let w_auto = to_wide(tr(lang, "tray_autostart"));
            let w_reindex = to_wide(tr(lang, "tray_reindex"));
            let w_exit = to_wide(tr(lang, "tray_quit"));

            let _ = AppendMenuW(hmenu, MF_STRING, MENU_SEARCH, PCWSTR(w_search.as_ptr()));
            let _ = AppendMenuW(hmenu, MF_STRING, MENU_CENTER, PCWSTR(w_center.as_ptr()));
            let _ = AppendMenuW(hmenu, MF_STRING, MENU_TOGGLE_SHOW, PCWSTR(w_toggle.as_ptr()));
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);
            let auto_flags = MF_STRING | if autostart { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(hmenu, auto_flags, MENU_AUTOSTART, PCWSTR(w_auto.as_ptr()));
            let _ = AppendMenuW(hmenu, MF_STRING, MENU_REINDEX, PCWSTR(w_reindex.as_ptr()));
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(hmenu, MF_STRING, MENU_EXIT, PCWSTR(w_exit.as_ptr()));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);
            let cmd = TrackPopupMenu(
                hmenu,
                TPM_RETURNCMD | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                self.hwnd,
                None,
            );
            let _ = DestroyMenu(hmenu);

            if cmd.0 > 0 {
                Some(cmd.0 as usize)
            } else {
                None
            }
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        let nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            ..Default::default()
        };
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            if !self.hicon.is_invalid() {
                let _ = DestroyIcon(self.hicon);
            }
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn create_glass_icon() -> HICON {
    // 32x32 BGRA icon generated from assets/avatar.png and embedded directly in the binary.
    const W: i32 = 32;
    const ICON_BYTES: &[u8] = include_bytes!("../assets/icon32.bgra");
    let mask_bits = vec![0u8; (W * W / 8) as usize];
    unsafe {
        let hbm_color: HBITMAP = CreateBitmap(W, W, 1, 32, Some(ICON_BYTES.as_ptr() as *const _));
        let hbm_mask: HBITMAP = CreateBitmap(W, W, 1, 1, Some(mask_bits.as_ptr() as *const _));
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };
        let icon = CreateIconIndirect(&info).unwrap_or_default();
        let _ = DeleteObject(hbm_color);
        let _ = DeleteObject(hbm_mask);
        icon
    }
}
