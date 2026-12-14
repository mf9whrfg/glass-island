use serde::Deserialize;
use std::fs;
use std::process::Command;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread;
use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    URL_COMPONENTS, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_OPEN_REQUEST_FLAGS,
};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    NoUrlConfigured,
    Downloading(String),
    Restarting,
    Error(String),
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    download_url: String,
}

pub struct AutoUpdater {
    status: Arc<Mutex<UpdateStatus>>,
    checking: Arc<AtomicBool>,
    pub restart_requested: Arc<AtomicBool>,
}

impl AutoUpdater {
    pub fn new() -> Self {
        Self {
            status: Arc::new(Mutex::new(UpdateStatus::Idle)),
            checking: Arc::new(AtomicBool::new(false)),
            restart_requested: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn status(&self) -> UpdateStatus {
        self.status
            .lock()
            .map(|g| g.clone())
            .unwrap_or(UpdateStatus::Idle)
    }

    pub fn check_now(&self, manifest_url: String, explicit: bool) {
        let trimmed = manifest_url.trim().to_string();
        if trimmed.is_empty() {
            if explicit {
                if let Ok(mut g) = self.status.lock() {
                    *g = UpdateStatus::NoUrlConfigured;
                }
            }
            return;
        }
        if self.checking.swap(true, Ordering::SeqCst) {
            return;
        }

        let status_arc = Arc::clone(&self.status);
        let checking_arc = Arc::clone(&self.checking);
        let restart_arc = Arc::clone(&self.restart_requested);

        if let Ok(mut g) = status_arc.lock() {
            *g = UpdateStatus::Checking;
        }

        thread::spawn(move || {
            let res = run_update_cycle(&trimmed, &status_arc);
            match res {
                Ok(true) => {
                    if let Ok(mut g) = status_arc.lock() {
                        *g = UpdateStatus::Restarting;
                    }
                    restart_arc.store(true, Ordering::SeqCst);
                }
                Ok(false) => {
                    if let Ok(mut g) = status_arc.lock() {
                        *g = UpdateStatus::UpToDate;
                    }
                }
                Err(msg) => {
                    if let Ok(mut g) = status_arc.lock() {
                        *g = UpdateStatus::Error(msg);
                    }
                }
            }
            checking_arc.store(false, Ordering::SeqCst);
        });
    }
}

pub fn cleanup_old_binary() {
    if let Ok(exe) = std::env::current_exe() {
        let old = exe.with_extension("exe.old");
        if old.exists() {
            let _ = fs::remove_file(old);
        }
    }
}

fn run_update_cycle(
    manifest_url: &str,
    status_arc: &Arc<Mutex<UpdateStatus>>,
) -> Result<bool, String> {
    let raw = http_get(manifest_url)?;
    let manifest: Manifest =
        serde_json::from_slice(&raw).map_err(|e| format!("Invalid JSON: {}", e))?;

    if !is_newer_version(&manifest.version, APP_VERSION) {
        return Ok(false);
    }

    if let Ok(mut g) = status_arc.lock() {
        *g = UpdateStatus::Downloading(manifest.version.clone());
    }

    let bin = http_get(&manifest.download_url)?;
    if bin.len() < 16_384 {
        return Err("Downloaded binary is too small".to_string());
    }

    let cur_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let new_exe = cur_exe.with_extension("exe.new");
    let old_exe = cur_exe.with_extension("exe.old");

    fs::write(&new_exe, &bin).map_err(|e| e.to_string())?;
    let _ = fs::remove_file(&old_exe);
    // Windows allows renaming a running executable so the new version can take its path immediately.
    fs::rename(&cur_exe, &old_exe).map_err(|e| e.to_string())?;
    if let Err(e) = fs::rename(&new_exe, &cur_exe) {
        let _ = fs::rename(&old_exe, &cur_exe);
        return Err(e.to_string());
    }

    Command::new(&cur_exe).spawn().map_err(|e| e.to_string())?;
    Ok(true)
}

pub fn is_newer_version(remote: &str, local: &str) -> bool {
    let parse = |s: &str| -> (u32, u32, u32) {
        let clean = s.trim().trim_start_matches('v');
        let mut it = clean.split('.');
        let a = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let b = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let c = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        (a, b, c)
    };
    parse(remote) > parse(local)
}

pub(crate) fn http_get(url: &str) -> Result<Vec<u8>, String> {
    let url_w: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let mut host_buf = vec![0u16; 256];
    let mut path_buf = vec![0u16; 1024];
    let mut comps = URL_COMPONENTS {
        dwStructSize: std::mem::size_of::<URL_COMPONENTS>() as u32,
        lpszHostName: windows::core::PWSTR(host_buf.as_mut_ptr()),
        dwHostNameLength: host_buf.len() as u32,
        lpszUrlPath: windows::core::PWSTR(path_buf.as_mut_ptr()),
        dwUrlPathLength: path_buf.len() as u32,
        ..Default::default()
    };

    unsafe {
        WinHttpCrackUrl(
            &url_w[..url_w.len() - 1],
            0,
            &mut comps,
        )
        .map_err(|e| format!("URL error: {}", e))?;

        let agent: Vec<u16> = "GlassIsland/0.2\0".encode_utf16().collect();
        let h_session = WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            None,
            None,
            0,
        );
        if h_session.is_null() {
            return Err("WinHttpOpen failed".to_string());
        }

        let host_len = comps.dwHostNameLength as usize;
        let mut host_w = host_buf[..host_len].to_vec();
        host_w.push(0);

        let h_connect = WinHttpConnect(h_session, PCWSTR(host_w.as_ptr()), comps.nPort, 0);
        if h_connect.is_null() {
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpConnect failed".to_string());
        }

        let path_len = comps.dwUrlPathLength as usize;
        let mut path_w = if path_len > 0 {
            path_buf[..path_len].to_vec()
        } else {
            vec![b'/' as u16]
        };
        path_w.push(0);

        let verb: Vec<u16> = "GET\0".encode_utf16().collect();
        let flags = if comps.nScheme.0 == 2 {
            WINHTTP_FLAG_SECURE
        } else {
            WINHTTP_OPEN_REQUEST_FLAGS(0)
        };
        let h_request = WinHttpOpenRequest(
            h_connect,
            PCWSTR(verb.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            None,
            None,
            std::ptr::null(),
            flags,
        );
        if h_request.is_null() {
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("WinHttpOpenRequest failed".to_string());
        }

        let send_ok = WinHttpSendRequest(h_request, None, None, 0, 0, 0).is_ok()
            && WinHttpReceiveResponse(h_request, std::ptr::null_mut()).is_ok();
        if !send_ok {
            let _ = WinHttpCloseHandle(h_request);
            let _ = WinHttpCloseHandle(h_connect);
            let _ = WinHttpCloseHandle(h_session);
            return Err("HTTP request failed".to_string());
        }

        let mut body = Vec::new();
        loop {
            let mut avail = 0u32;
            if WinHttpQueryDataAvailable(h_request, &mut avail).is_err() || avail == 0 {
                break;
            }
            let mut chunk = vec![0u8; avail as usize];
            let mut read = 0u32;
            if WinHttpReadData(
                h_request,
                chunk.as_mut_ptr() as *mut _,
                avail,
                &mut read,
            )
            .is_err()
                || read == 0
            {
                break;
            }
            body.extend_from_slice(&chunk[..read as usize]);
        }

        let _ = WinHttpCloseHandle(h_request);
        let _ = WinHttpCloseHandle(h_connect);
        let _ = WinHttpCloseHandle(h_session);
        Ok(body)
    }
}

#[cfg(test)]
mod tests {
    use super::is_newer_version;

    #[test]
    fn compares_semver_cleanly() {
        assert!(is_newer_version("0.2.1", "0.2.0"));
        assert!(is_newer_version("v1.0.0", "0.9.9"));
        assert!(!is_newer_version("0.2.0", "0.2.0"));
        assert!(!is_newer_version("0.1.9", "0.2.0"));
    }
}
