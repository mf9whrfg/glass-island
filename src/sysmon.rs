use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread;
use std::time::Duration;
use windows::core::{Interface, PCWSTR};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter1, IDXGIAdapter3, IDXGIFactory1,
    DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Debug, Clone, Default)]
pub struct GpuInfo {
    pub name: String,
    pub vram_used_mb: u64,
    pub vram_total_mb: u64,
    pub vram_pct: u8,
}

#[derive(Debug, Clone, Default)]
pub struct SysStats {
    pub cpu_name: String,
    pub cpu_threads: usize,
    pub cpu_pct: u8,
    pub ram_pct: u8,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub battery_pct: Option<u8>,
    pub ac_online: bool,
    pub gpus: Vec<GpuInfo>,
}

struct GpuAdapterHandle {
    adapter: IDXGIAdapter1,
    name: String,
    dedicated_mb: u64,
}

pub struct SysMonitor {
    shared: Arc<Mutex<SysStats>>,
    gpu_poll_active: Arc<AtomicBool>,
    pub stats: SysStats,
}

impl SysMonitor {
    pub fn new() -> Self {
        let initial = SysStats {
            cpu_name: read_cpu_name(),
            cpu_threads: std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1),
            ..Default::default()
        };
        let shared = Arc::new(Mutex::new(initial.clone()));
        let gpu_poll_active = Arc::new(AtomicBool::new(false));

        let shared_bg = Arc::clone(&shared);
        let gpu_flag_bg = Arc::clone(&gpu_poll_active);

        let mut local = initial.clone();
        thread::spawn(move || {
            let gpu_handles = enumerate_gpus();
            local.gpus = gpu_handles
                .iter()
                .map(|g| GpuInfo {
                    name: g.name.clone(),
                    vram_used_mb: 0,
                    vram_total_mb: g.dedicated_mb,
                    vram_pct: 0,
                })
                .collect();

            let mut prev_idle = 0u64;
            let mut prev_kernel = 0u64;
            let mut prev_user = 0u64;

            loop {
                sample_into(
                    &mut local,
                    &gpu_handles,
                    gpu_flag_bg.load(Ordering::Relaxed),
                    &mut prev_idle,
                    &mut prev_kernel,
                    &mut prev_user,
                );
                if let Ok(mut guard) = shared_bg.lock() {
                    *guard = local.clone();
                }
                thread::sleep(Duration::from_millis(1000));
            }
        });

        Self {
            shared,
            gpu_poll_active,
            stats: initial,
        }
    }

    pub fn set_gpu_polling(&self, enabled: bool) {
        self.gpu_poll_active.store(enabled, Ordering::Relaxed);
    }

    pub fn refresh_cache(&mut self) -> bool {
        if let Ok(guard) = self.shared.try_lock() {
            self.stats = guard.clone();
            true
        } else {
            false
        }
    }
}

fn sample_into(
    stats: &mut SysStats,
    gpu_handles: &[GpuAdapterHandle],
    query_gpus: bool,
    prev_idle: &mut u64,
    prev_kernel: &mut u64,
    prev_user: &mut u64,
) {
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();

    unsafe {
        if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
            let i = ft_to_u64(idle);
            let k = ft_to_u64(kernel);
            let u = ft_to_u64(user);

            if *prev_kernel > 0 {
                let di = i.saturating_sub(*prev_idle);
                let dk = k.saturating_sub(*prev_kernel);
                let du = u.saturating_sub(*prev_user);
                let total = dk + du;
                if total > 0 {
                    let busy = total.saturating_sub(di);
                    let pct = ((busy as f64 / total as f64) * 100.0).round();
                    stats.cpu_pct = pct.clamp(0.0, 100.0) as u8;
                }
            }
            *prev_idle = i;
            *prev_kernel = k;
            *prev_user = u;
        }

        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if GlobalMemoryStatusEx(&mut mem).is_ok() {
            stats.ram_pct = mem.dwMemoryLoad as u8;
            let total_gb = mem.ullTotalPhys as f64 / (1024.0 * 1024.0 * 1024.0);
            let avail_gb = mem.ullAvailPhys as f64 / (1024.0 * 1024.0 * 1024.0);
            stats.ram_total_gb = total_gb as f32;
            stats.ram_used_gb = (total_gb - avail_gb).max(0.0) as f32;
        }

        let mut pwr = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut pwr).is_ok() {
            stats.ac_online = pwr.ACLineStatus == 1;
            stats.battery_pct = if pwr.BatteryFlag == 128 || pwr.BatteryLifePercent > 100 {
                None
            } else {
                Some(pwr.BatteryLifePercent)
            };
        }

        if query_gpus {
            for (idx, handle) in gpu_handles.iter().enumerate() {
                if let Some(info) = stats.gpus.get_mut(idx) {
                    if let Ok(a3) = handle.adapter.cast::<IDXGIAdapter3>() {
                        let mut vmi = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
                        if a3
                            .QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut vmi)
                            .is_ok()
                        {
                            let used_mb = vmi.CurrentUsage / (1024 * 1024);
                            let total_mb = if handle.dedicated_mb > 0 {
                                handle.dedicated_mb
                            } else {
                                vmi.Budget / (1024 * 1024)
                            };
                            info.vram_used_mb = used_mb;
                            info.vram_total_mb = total_mb;
                            info.vram_pct = if total_mb > 0 {
                                ((used_mb as f64 / total_mb as f64) * 100.0)
                                    .round()
                                    .clamp(0.0, 100.0) as u8
                            } else {
                                0
                            };
                        }
                    }
                }
            }
        }
    }
}

fn enumerate_gpus() -> Vec<GpuAdapterHandle> {
    let mut out = Vec::new();
    unsafe {
        let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory1>() else {
            return out;
        };
        let mut idx = 0u32;
        while let Ok(adapter) = factory.EnumAdapters1(idx) {
            idx += 1;
            let Ok(desc) = adapter.GetDesc1() else {
                continue;
            };
            if (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                continue;
            }
            let len = desc
                .Description
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(desc.Description.len());
            let name = String::from_utf16_lossy(&desc.Description[..len])
                .trim()
                .to_string();
            if name.is_empty() {
                continue;
            }
            let dedicated_mb = (desc.DedicatedVideoMemory as u64) / (1024 * 1024);
            out.push(GpuAdapterHandle {
                adapter,
                name,
                dedicated_mb,
            });
            if out.len() >= 2 {
                break;
            }
        }
    }
    out
}

fn read_cpu_name() -> String {
    let key_w: Vec<u16> = "HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0\0"
        .encode_utf16()
        .collect();
    let val_w: Vec<u16> = "ProcessorNameString\0".encode_utf16().collect();
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            PCWSTR(key_w.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return "CPU".to_string();
        }
        let mut buf = [0u16; 128];
        let mut byte_len = (buf.len() * 2) as u32;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut byte_len),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if ok {
            let char_len = (byte_len as usize / 2).min(buf.len());
            let trimmed_len = buf[..char_len]
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(char_len);
            let s = String::from_utf16_lossy(&buf[..trimmed_len])
                .trim()
                .to_string();
            if !s.is_empty() {
                return s;
            }
        }
    }
    "CPU".to_string()
}

fn ft_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}
