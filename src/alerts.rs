use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, Mutex,
};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::UI::WindowsAndMessaging::MB_ICONEXCLAMATION;

use crate::updater::http_get;

const ALERTS_URL: &str = "https://ubilling.net.ua/aerialalerts/";

#[derive(Debug, Clone, Copy)]
pub struct AlertRegion {
    pub short_name: &'static str,
    pub api_key: &'static str,
}

pub const UKRAINE_REGIONS: &[AlertRegion] = &[
    AlertRegion { short_name: "Київ", api_key: "м. Київ" },
    AlertRegion { short_name: "Київська", api_key: "Київська область" },
    AlertRegion { short_name: "Харків", api_key: "Харківська область" },
    AlertRegion { short_name: "Одеса", api_key: "Одеська область" },
    AlertRegion { short_name: "Дніпро", api_key: "Дніпропетровська область" },
    AlertRegion { short_name: "Львів", api_key: "Львівська область" },
    AlertRegion { short_name: "Запоріжжя", api_key: "Запорізька область" },
    AlertRegion { short_name: "Миколаїв", api_key: "Миколаївська область" },
    AlertRegion { short_name: "Вінниця", api_key: "Вінницька область" },
    AlertRegion { short_name: "Полтава", api_key: "Полтавська область" },
    AlertRegion { short_name: "Чернігів", api_key: "Чернігівська область" },
    AlertRegion { short_name: "Суми", api_key: "Сумська область" },
    AlertRegion { short_name: "Житомир", api_key: "Житомирська область" },
    AlertRegion { short_name: "Черкаси", api_key: "Черкаська область" },
    AlertRegion { short_name: "Хмельницький", api_key: "Хмельницька область" },
    AlertRegion { short_name: "Рівне", api_key: "Рівненська область" },
    AlertRegion { short_name: "Тернопіль", api_key: "Тернопільська область" },
    AlertRegion { short_name: "Ів.-Франківськ", api_key: "Івано-Франківська область" },
    AlertRegion { short_name: "Луцьк", api_key: "Волинська область" },
    AlertRegion { short_name: "Ужгород", api_key: "Закарпатська область" },
    AlertRegion { short_name: "Чернівці", api_key: "Чернівецька область" },
    AlertRegion { short_name: "Кропивницький", api_key: "Кіровоградська область" },
    AlertRegion { short_name: "Херсон", api_key: "Херсонська область" },
    AlertRegion { short_name: "Донецька", api_key: "Донецька область" },
    AlertRegion { short_name: "Луганська", api_key: "Луганська область" },
    AlertRegion { short_name: "Севастополь", api_key: "Севастополь" },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertStatus {
    Loading,
    Clear,
    Active,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertSnapshot {
    pub status: AlertStatus,
    pub region_short: String,
    pub api_key: String,
    pub updated_hm: String,
}

impl Default for AlertSnapshot {
    fn default() -> Self {
        let first = UKRAINE_REGIONS[0];
        Self {
            status: AlertStatus::Loading,
            region_short: first.short_name.to_string(),
            api_key: first.api_key.to_string(),
            updated_hm: String::new(),
        }
    }
}

#[derive(Deserialize)]
struct ApiResponse {
    #[serde(default)]
    cachedat: String,
    states: HashMap<String, ApiRegionState>,
}

#[derive(Deserialize)]
struct ApiRegionState {
    alertnow: bool,
}

pub struct AlertMonitor {
    shared: Arc<Mutex<AlertSnapshot>>,
    states_cache: Arc<Mutex<HashMap<String, bool>>>,
    enabled: Arc<AtomicBool>,
    region_idx: Arc<AtomicUsize>,
    pub snapshot: AlertSnapshot,
}

impl AlertMonitor {
    pub fn new(initial_enabled: bool, initial_region_key: &str) -> Self {
        let idx = find_region_index(initial_region_key);
        let region = UKRAINE_REGIONS[idx];
        let initial_snap = AlertSnapshot {
            status: AlertStatus::Loading,
            region_short: region.short_name.to_string(),
            api_key: region.api_key.to_string(),
            updated_hm: String::new(),
        };

        let shared = Arc::new(Mutex::new(initial_snap.clone()));
        let states_cache = Arc::new(Mutex::new(HashMap::<String, bool>::new()));
        let enabled = Arc::new(AtomicBool::new(initial_enabled));
        let region_idx = Arc::new(AtomicUsize::new(idx));

        let shared_bg = Arc::clone(&shared);
        let cache_bg = Arc::clone(&states_cache);
        let enabled_bg = Arc::clone(&enabled);
        let idx_bg = Arc::clone(&region_idx);

        thread::spawn(move || {
            let mut last_fetch: Option<Instant> = None;
            let mut prev_active: Option<bool> = None;

            loop {
                if enabled_bg.load(Ordering::Relaxed) {
                    let due = last_fetch
                        .map(|t| t.elapsed() >= Duration::from_secs(15))
                        .unwrap_or(true);
                    if due {
                        last_fetch = Some(Instant::now());
                        if let Ok(raw) = http_get(ALERTS_URL) {
                            if let Ok((map, updated_hm)) = parse_alerts_json(&raw) {
                                if let Ok(mut cg) = cache_bg.lock() {
                                    *cg = map.clone();
                                }
                                let r_idx = idx_bg.load(Ordering::Relaxed).min(UKRAINE_REGIONS.len() - 1);
                                let reg = UKRAINE_REGIONS[r_idx];
                                let is_alert = map.get(reg.api_key).copied();
                                let status = match is_alert {
                                    Some(true) => AlertStatus::Active,
                                    Some(false) => AlertStatus::Clear,
                                    None => AlertStatus::Error,
                                };
                                if is_alert == Some(true) && prev_active == Some(false) {
                                    unsafe {
                                        let _ = MessageBeep(MB_ICONEXCLAMATION);
                                    }
                                }
                                prev_active = is_alert;

                                if let Ok(mut sg) = shared_bg.lock() {
                                    sg.status = status;
                                    sg.region_short = reg.short_name.to_string();
                                    sg.api_key = reg.api_key.to_string();
                                    sg.updated_hm = updated_hm;
                                }
                            } else if let Ok(mut sg) = shared_bg.lock() {
                                if sg.status == AlertStatus::Loading {
                                    sg.status = AlertStatus::Error;
                                }
                            }
                        } else if let Ok(mut sg) = shared_bg.lock() {
                            if sg.status == AlertStatus::Loading {
                                sg.status = AlertStatus::Error;
                            }
                        }
                    }
                } else {
                    last_fetch = None;
                    prev_active = None;
                }
                thread::sleep(Duration::from_millis(500));
            }
        });

        Self {
            shared,
            states_cache,
            enabled,
            region_idx,
            snapshot: initial_snap,
        }
    }

    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
    }

    pub fn region_index(&self) -> usize {
        self.region_idx
            .load(Ordering::Relaxed)
            .min(UKRAINE_REGIONS.len() - 1)
    }

    pub fn cycle_region(&mut self, delta: isize) -> &'static str {
        let len = UKRAINE_REGIONS.len() as isize;
        let cur = self.region_index() as isize;
        let next = (cur + delta).rem_euclid(len) as usize;
        let key = UKRAINE_REGIONS[next].api_key;
        self.set_region_by_index(next);
        key
    }

    pub fn set_region_by_index(&mut self, idx: usize) {
        let clamped = idx.min(UKRAINE_REGIONS.len() - 1);
        self.region_idx.store(clamped, Ordering::Relaxed);
        let reg = UKRAINE_REGIONS[clamped];

        let cached_status = self
            .states_cache
            .try_lock()
            .ok()
            .and_then(|map| map.get(reg.api_key).copied())
            .map(|a| if a { AlertStatus::Active } else { AlertStatus::Clear });

        if let Ok(mut sg) = self.shared.lock() {
            sg.region_short = reg.short_name.to_string();
            sg.api_key = reg.api_key.to_string();
            if let Some(st) = cached_status {
                sg.status = st;
            }
            self.snapshot = sg.clone();
        } else {
            self.snapshot.region_short = reg.short_name.to_string();
            self.snapshot.api_key = reg.api_key.to_string();
            if let Some(st) = cached_status {
                self.snapshot.status = st;
            }
        }
    }

    pub fn refresh_cache(&mut self) -> bool {
        if let Ok(guard) = self.shared.try_lock() {
            if *guard != self.snapshot {
                self.snapshot = guard.clone();
                return true;
            }
        }
        false
    }
}

pub fn find_region_index(key_or_short: &str) -> usize {
    UKRAINE_REGIONS
        .iter()
        .position(|r| r.api_key == key_or_short || r.short_name == key_or_short)
        .unwrap_or(0)
}

pub fn parse_alerts_json(raw: &[u8]) -> Result<(HashMap<String, bool>, String), String> {
    let parsed: ApiResponse =
        serde_json::from_slice(raw).map_err(|e| format!("Alert JSON error: {}", e))?;
    let mut out = HashMap::with_capacity(parsed.states.len());
    for (k, v) in parsed.states {
        out.insert(k, v.alertnow);
    }
    let hm = parsed
        .cachedat
        .split_whitespace()
        .nth(1)
        .and_then(|t| t.get(0..5))
        .unwrap_or("")
        .to_string();
    Ok((out, hm))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ubilling_alert_payload() {
        let sample = br#"{
            "source": "test",
            "cachedat": "2026-12-14 08:43:13",
            "states": {
                "\u043c. \u041a\u0438\u0457\u0432": {"alertnow": false, "changed": "2026-12-14 08:43:13"},
                "\u0425\u0430\u0440\u043a\u0456\u0432\u0441\u044c\u043a\u0430 \u043e\u0431\u043b\u0430\u0441\u0442\u044c": {"alertnow": true, "changed": "2026-12-14 08:00:00"}
            }
        }"#;
        let (map, hm) = parse_alerts_json(sample).expect("should parse sample");
        assert_eq!(hm, "08:43");
        assert_eq!(map.get("м. Київ"), Some(&false));
        assert_eq!(map.get("Харківська область"), Some(&true));
    }
}
