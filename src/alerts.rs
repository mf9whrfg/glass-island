use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::MB_ICONEXCLAMATION;

use crate::updater::http_get;

const ALERTS_URL: &str = "https://vadimklimenko.com/map/statuses.json";
const MAX_HISTORY_PER_REGION: usize = 20;

const DEFAULT_LOCATIONS: &[(&str, &str)] = &[
    ("м. Київ", ""),
    ("Вінницька область", ""),
    ("Вінницький район", "Вінницька область"),
    ("Гайсинський район", "Вінницька область"),
    ("Жмеринський район", "Вінницька область"),
    ("Могилів-Подільський район", "Вінницька область"),
    ("Тульчинський район", "Вінницька область"),
    ("Хмільницький район", "Вінницька область"),
    ("Волинська область", ""),
    ("Володимирський район", "Волинська область"),
    ("Камінь-Каширський район", "Волинська область"),
    ("Ковельський район", "Волинська область"),
    ("Луцький район", "Волинська область"),
    ("Дніпропетровська область", ""),
    ("Дніпровський район", "Дніпропетровська область"),
    ("Кам'янський район", "Дніпропетровська область"),
    ("Криворізький район", "Дніпропетровська область"),
    ("Нікопольський район", "Дніпропетровська область"),
    ("Павлоградський район", "Дніпропетровська область"),
    ("Самарівський район", "Дніпропетровська область"),
    ("Синельниківський район", "Дніпропетровська область"),
    ("Донецька область", ""),
    ("Бахмутський район", "Донецька область"),
    ("Волноваський район", "Донецька область"),
    ("Горлівський район", "Донецька область"),
    ("Донецький район", "Донецька область"),
    ("Кальміуський район", "Донецька область"),
    ("Краматорський район", "Донецька область"),
    ("Маріупольський район", "Донецька область"),
    ("Покровський район", "Донецька область"),
    ("Житомирська область", ""),
    ("Бердичівський район", "Житомирська область"),
    ("Житомирський район", "Житомирська область"),
    ("Звягельський район", "Житомирська область"),
    ("Коростенський район", "Житомирська область"),
    ("Закарпатська область", ""),
    ("Берегівський район", "Закарпатська область"),
    ("Мукачівський район", "Закарпатська область"),
    ("Рахівський район", "Закарпатська область"),
    ("Тячівський район", "Закарпатська область"),
    ("Ужгородський район", "Закарпатська область"),
    ("Хустський район", "Закарпатська область"),
    ("Запорізька область", ""),
    ("Бердянський район", "Запорізька область"),
    ("Василівський район", "Запорізька область"),
    ("Запорізький район", "Запорізька область"),
    ("Мелітопольський район", "Запорізька область"),
    ("Пологівський район", "Запорізька область"),
    ("Івано-Франківська область", ""),
    ("Верховинський район", "Івано-Франківська область"),
    ("Івано-Франківський район", "Івано-Франківська область"),
    ("Калуський район", "Івано-Франківська область"),
    ("Коломийський район", "Івано-Франківська область"),
    ("Косівський район", "Івано-Франківська область"),
    ("Надвірнянський район", "Івано-Франківська область"),
    ("Київська область", ""),
    ("Білоцерківський район", "Київська область"),
    ("Бориспільський район", "Київська область"),
    ("Броварський район", "Київська область"),
    ("Бучанський район", "Київська область"),
    ("Вишгородський район", "Київська область"),
    ("Обухівський район", "Київська область"),
    ("Фастівський район", "Київська область"),
    ("Кіровоградська область", ""),
    ("Голованівський район", "Кіровоградська область"),
    ("Кропивницький район", "Кіровоградська область"),
    ("Новоукраїнський район", "Кіровоградська область"),
    ("Олександрійський район", "Кіровоградська область"),
    ("Луганська область", ""),
    ("Алчевський район", "Луганська область"),
    ("Довжанський район", "Луганська область"),
    ("Луганський район", "Луганська область"),
    ("Ровеньківський район", "Луганська область"),
    ("Сватівський район", "Луганська область"),
    ("Сіверськодонецький район", "Луганська область"),
    ("Старобільський район", "Луганська область"),
    ("Щастинський район", "Луганська область"),
    ("Львівська область", ""),
    ("Дрогобицький район", "Львівська область"),
    ("Золочівський район", "Львівська область"),
    ("Львівський район", "Львівська область"),
    ("Самбірський район", "Львівська область"),
    ("Стрийський район", "Львівська область"),
    ("Шептицький район", "Львівська область"),
    ("Яворівський район", "Львівська область"),
    ("Миколаївська область", ""),
    ("Баштанський район", "Миколаївська область"),
    ("Вознесенський район", "Миколаївська область"),
    ("Миколаївський район", "Миколаївська область"),
    ("Первомайський район", "Миколаївська область"),
    ("Одеська область", ""),
    ("Березівський район", "Одеська область"),
    ("Білгород-Дністровський район", "Одеська область"),
    ("Болградський район", "Одеська область"),
    ("Ізмаїльський район", "Одеська область"),
    ("Одеський район", "Одеська область"),
    ("Подільський район", "Одеська область"),
    ("Роздільнянський район", "Одеська область"),
    ("Полтавська область", ""),
    ("Кременчуцький район", "Полтавська область"),
    ("Лубенський район", "Полтавська область"),
    ("Миргородський район", "Полтавська область"),
    ("Полтавський район", "Полтавська область"),
    ("Рівненська область", ""),
    ("Вараський район", "Рівненська область"),
    ("Дубенський район", "Рівненська область"),
    ("Рівненський район", "Рівненська область"),
    ("Сарненський район", "Рівненська область"),
    ("Сумська область", ""),
    ("Конотопський район", "Сумська область"),
    ("Охтирський район", "Сумська область"),
    ("Роменський район", "Сумська область"),
    ("Сумський район", "Сумська область"),
    ("Шосткинський район", "Сумська область"),
    ("Тернопільська область", ""),
    ("Кременецький район", "Тернопільська область"),
    ("Тернопільський район", "Тернопільська область"),
    ("Чортківський район", "Тернопільська область"),
    ("Харківська область", ""),
    ("Берестинський район", "Харківська область"),
    ("Богодухівський район", "Харківська область"),
    ("Ізюмський район", "Харківська область"),
    ("Куп'янський район", "Харківська область"),
    ("Лозівський район", "Харківська область"),
    ("Харківський район", "Харківська область"),
    ("Чугуївський район", "Харківська область"),
    ("Херсонська область", ""),
    ("Бериславський район", "Херсонська область"),
    ("Генічеський район", "Херсонська область"),
    ("Каховський район", "Херсонська область"),
    ("Скадовський район", "Херсонська область"),
    ("Херсонський район", "Херсонська область"),
    ("Хмельницька область", ""),
    ("Кам'янець-Подільський район", "Хмельницька область"),
    ("Хмельницький район", "Хмельницька область"),
    ("Шепетівський район", "Хмельницька область"),
    ("Черкаська область", ""),
    ("Звенигородський район", "Черкаська область"),
    ("Золотоніський район", "Черкаська область"),
    ("Уманський район", "Черкаська область"),
    ("Черкаський район", "Черкаська область"),
    ("Чернівецька область", ""),
    ("Вижницький район", "Чернівецька область"),
    ("Дністровський район", "Чернівецька область"),
    ("Чернівецький район", "Чернівецька область"),
    ("Чернігівська область", ""),
    ("Корюківський район", "Чернігівська область"),
    ("Ніжинський район", "Чернігівська область"),
    ("Новгород-Сіверський район", "Чернігівська область"),
    ("Прилуцький район", "Чернігівська область"),
    ("Чернігівський район", "Чернігівська область"),
    ("АР Крим", ""),
    ("Севастополь", ""),
];

const FEATURED_KEYS: &[&str] = &[
    "м. Київ",
    "Харківський район",
    "Дніпровський район",
    "Одеський район",
    "Львівський район",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertLocation {
    pub name: String,
    pub short_name: String,
    pub oblast: String,
    pub is_district: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertSearchHit {
    pub location: AlertLocation,
    pub alert: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertStatus {
    Loading,
    Clear,
    Active,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AlertHistoryEntry {
    pub start_hm: String,
    pub end_hm: Option<String>,
    pub start_min: u32,
    pub end_min: Option<u32>,
}

impl AlertHistoryEntry {
    pub fn duration_minutes(&self, now_min: u32) -> u32 {
        let end = self.end_min.unwrap_or(now_min);
        end.saturating_sub(self.start_min)
    }

    pub fn is_ongoing(&self) -> bool {
        self.end_min.is_none()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct AlertHistoryStore {
    date: String,
    events: HashMap<String, Vec<AlertHistoryEntry>>,
}

impl AlertHistoryStore {
    fn ensure_date(&mut self, today: &str) -> bool {
        if self.date != today {
            self.date = today.to_string();
            self.events.clear();
            return true;
        }
        false
    }

    fn record_status(
        &mut self,
        region_key: &str,
        active: bool,
        today: &str,
        now_hm: &str,
        now_min: u32,
    ) -> bool {
        let mut changed = self.ensure_date(today);
        let list = self.events.entry(region_key.to_string()).or_default();
        if active {
            let already_open = list.first().map(|e| e.end_min.is_none()).unwrap_or(false);
            if !already_open {
                list.insert(
                    0,
                    AlertHistoryEntry {
                        start_hm: now_hm.to_string(),
                        end_hm: None,
                        start_min: now_min,
                        end_min: None,
                    },
                );
                if list.len() > MAX_HISTORY_PER_REGION {
                    list.truncate(MAX_HISTORY_PER_REGION);
                }
                changed = true;
            }
        } else if let Some(open) = list.iter_mut().find(|e| e.end_min.is_none()) {
            open.end_hm = Some(now_hm.to_string());
            open.end_min = Some(now_min.max(open.start_min));
            changed = true;
        }
        changed
    }

    fn entries_for(&self, region_key: &str, today: &str) -> Vec<AlertHistoryEntry> {
        if self.date != today {
            return Vec::new();
        }
        self.events.get(region_key).cloned().unwrap_or_default()
    }
}

fn history_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("GlassIsland").join("alert_history.json")
}

fn local_date_and_time() -> (String, String, u32) {
    let st = unsafe { GetLocalTime() };
    let date = format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay);
    let hm = format!("{:02}:{:02}", st.wHour, st.wMinute);
    let mins = st.wHour as u32 * 60 + st.wMinute as u32;
    (date, hm, mins)
}

pub fn local_minutes_now() -> u32 {
    let st = unsafe { GetLocalTime() };
    st.wHour as u32 * 60 + st.wMinute as u32
}

fn load_history(today: &str) -> AlertHistoryStore {
    let path = history_path();
    if let Ok(raw) = fs::read_to_string(&path) {
        let trimmed = raw.trim_start_matches('\u{FEFF}');
        if let Ok(mut store) = serde_json::from_str::<AlertHistoryStore>(trimmed) {
            store.ensure_date(today);
            return store;
        }
    }
    AlertHistoryStore {
        date: today.to_string(),
        events: HashMap::new(),
    }
}

fn save_history(store: &AlertHistoryStore) {
    let path = history_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(store) {
        let _ = fs::write(path, json);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertSnapshot {
    pub status: AlertStatus,
    pub region_short: String,
    pub api_key: String,
    pub today_history: Vec<AlertHistoryEntry>,
}

impl Default for AlertSnapshot {
    fn default() -> Self {
        let first = make_location(DEFAULT_LOCATIONS[0].0, DEFAULT_LOCATIONS[0].1);
        Self {
            status: AlertStatus::Loading,
            region_short: first.short_name,
            api_key: first.name,
            today_history: Vec::new(),
        }
    }
}

#[derive(Deserialize)]
struct ApiStatusesResponse {
    states: HashMap<String, ApiState>,
}

#[derive(Deserialize)]
struct ApiState {
    enabled: bool,
    #[serde(default)]
    districts: HashMap<String, ApiDistrict>,
}

#[derive(Deserialize)]
struct ApiDistrict {
    enabled: bool,
}

pub struct AlertMonitor {
    shared: Arc<Mutex<AlertSnapshot>>,
    states_cache: Arc<Mutex<HashMap<String, bool>>>,
    history: Arc<Mutex<AlertHistoryStore>>,
    locations: Arc<Mutex<Vec<AlertLocation>>>,
    enabled: Arc<AtomicBool>,
    selected_key: Arc<Mutex<String>>,
    pub snapshot: AlertSnapshot,
}

impl AlertMonitor {
    pub fn new(initial_enabled: bool, initial_region_key: &str) -> Self {
        let initial_locs = build_default_locations();
        let resolved = resolve_location(&initial_locs, initial_region_key);
        let (today, _, _) = local_date_and_time();
        let loaded_history = load_history(&today);
        let initial_history = loaded_history.entries_for(&resolved.name, &today);
        let initial_snap = AlertSnapshot {
            status: AlertStatus::Loading,
            region_short: resolved.short_name.clone(),
            api_key: resolved.name.clone(),
            today_history: initial_history,
        };

        let shared = Arc::new(Mutex::new(initial_snap.clone()));
        let states_cache = Arc::new(Mutex::new(HashMap::<String, bool>::new()));
        let history = Arc::new(Mutex::new(loaded_history));
        let locations = Arc::new(Mutex::new(initial_locs));
        let enabled = Arc::new(AtomicBool::new(initial_enabled));
        let selected_key = Arc::new(Mutex::new(resolved.name));

        let shared_bg = Arc::clone(&shared);
        let cache_bg = Arc::clone(&states_cache);
        let hist_bg = Arc::clone(&history);
        let locs_bg = Arc::clone(&locations);
        let enabled_bg = Arc::clone(&enabled);
        let key_bg = Arc::clone(&selected_key);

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
                            if let Ok((map, parsed_locs)) = parse_statuses_json(&raw) {
                                if let Ok(mut cg) = cache_bg.lock() {
                                    *cg = map.clone();
                                }
                                if !parsed_locs.is_empty() {
                                    if let Ok(mut lg) = locs_bg.lock() {
                                        *lg = parsed_locs.clone();
                                    }
                                }
                                let active_key = key_bg
                                    .lock()
                                    .map(|g| g.clone())
                                    .unwrap_or_else(|_| DEFAULT_LOCATIONS[0].0.to_string());
                                let loc = resolve_location(&parsed_locs, &active_key);
                                let is_alert = map.get(&loc.name).copied();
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

                                let (today, now_hm, now_min) = local_date_and_time();
                                let region_history = if let Ok(mut hg) = hist_bg.lock() {
                                    let mut dirty = hg.ensure_date(&today);
                                    if let Some(active) = is_alert {
                                        if hg.record_status(&loc.name, active, &today, &now_hm, now_min) {
                                            dirty = true;
                                        }
                                    }
                                    if dirty {
                                        save_history(&hg);
                                    }
                                    hg.entries_for(&loc.name, &today)
                                } else {
                                    Vec::new()
                                };

                                if let Ok(mut sg) = shared_bg.lock() {
                                    sg.status = status;
                                    sg.region_short = loc.short_name;
                                    sg.api_key = loc.name;
                                    sg.today_history = region_history;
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
            history,
            locations,
            enabled,
            selected_key,
            snapshot: initial_snap,
        }
    }

    pub fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
    }

    pub fn set_region_by_key(&mut self, key: &str) {
        let loc = self
            .locations
            .try_lock()
            .map(|locs| resolve_location(&locs, key))
            .unwrap_or_else(|_| resolve_location(&build_default_locations(), key));

        if let Ok(mut kg) = self.selected_key.lock() {
            *kg = loc.name.clone();
        }

        let cached_alert = self
            .states_cache
            .try_lock()
            .ok()
            .and_then(|map| map.get(&loc.name).copied());
        let cached_status =
            cached_alert.map(|a| if a { AlertStatus::Active } else { AlertStatus::Clear });

        let (today, now_hm, now_min) = local_date_and_time();
        let region_history = if let Ok(mut hg) = self.history.try_lock() {
            let mut dirty = hg.ensure_date(&today);
            if let Some(active) = cached_alert {
                if hg.record_status(&loc.name, active, &today, &now_hm, now_min) {
                    dirty = true;
                }
            }
            if dirty {
                save_history(&hg);
            }
            hg.entries_for(&loc.name, &today)
        } else {
            Vec::new()
        };

        if let Ok(mut sg) = self.shared.lock() {
            sg.region_short = loc.short_name.clone();
            sg.api_key = loc.name.clone();
            sg.today_history = region_history;
            if let Some(st) = cached_status {
                sg.status = st;
            }
            self.snapshot = sg.clone();
        } else {
            self.snapshot.region_short = loc.short_name;
            self.snapshot.api_key = loc.name;
            self.snapshot.today_history = region_history;
            if let Some(st) = cached_status {
                self.snapshot.status = st;
            }
        }
    }

    pub fn search_locations(&self, query: &str, limit: usize) -> Vec<AlertSearchHit> {
        let locs = self
            .locations
            .try_lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| build_default_locations());
        let statuses = self
            .states_cache
            .try_lock()
            .map(|g| g.clone())
            .unwrap_or_default();
        search_in_locations(&locs, &statuses, query, limit)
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

pub fn make_short_name(name: &str) -> String {
    if let Some(stripped) = name.strip_prefix("м. ") {
        return stripped.to_string();
    }
    if let Some(stripped) = name.strip_suffix(" район") {
        return format!("{} р-н", stripped);
    }
    if let Some(stripped) = name.strip_suffix(" область") {
        return stripped.to_string();
    }
    name.to_string()
}

fn make_location(name: &str, oblast: &str) -> AlertLocation {
    AlertLocation {
        name: name.to_string(),
        short_name: make_short_name(name),
        oblast: oblast.to_string(),
        is_district: !oblast.is_empty(),
    }
}

fn build_default_locations() -> Vec<AlertLocation> {
    DEFAULT_LOCATIONS
        .iter()
        .map(|(n, o)| make_location(n, o))
        .collect()
}

fn resolve_location(locs: &[AlertLocation], key_or_short: &str) -> AlertLocation {
    let trimmed = key_or_short.trim();
    if let Some(found) = locs
        .iter()
        .find(|l| l.name == trimmed || l.short_name == trimmed)
    {
        return found.clone();
    }
    locs.first()
        .cloned()
        .unwrap_or_else(|| make_location(DEFAULT_LOCATIONS[0].0, DEFAULT_LOCATIONS[0].1))
}

pub fn parse_statuses_json(raw: &[u8]) -> Result<(HashMap<String, bool>, Vec<AlertLocation>), String> {
    let parsed: ApiStatusesResponse =
        serde_json::from_slice(raw).map_err(|e| format!("Alert JSON error: {}", e))?;

    let mut statuses = HashMap::with_capacity(parsed.states.len() * 6);
    let mut state_names: Vec<String> = parsed.states.keys().cloned().collect();
    state_names.sort();

    // Put Kyiv city first so fallback resolution stays deterministic.
    if let Some(pos) = state_names.iter().position(|n| n == "м. Київ") {
        let kyiv = state_names.remove(pos);
        state_names.insert(0, kyiv);
    }

    let mut locations = Vec::with_capacity(160);
    for state_name in state_names {
        if let Some(st) = parsed.states.get(&state_name) {
            statuses.insert(state_name.clone(), st.enabled);
            locations.push(make_location(&state_name, ""));

            let mut dist_names: Vec<String> = st.districts.keys().cloned().collect();
            dist_names.sort();
            for dist_name in dist_names {
                if let Some(dist) = st.districts.get(&dist_name) {
                    // API keeps child districts `enabled: false` during oblast-wide alerts.
                    let active = st.enabled || dist.enabled;
                    statuses.insert(dist_name.clone(), active);
                    locations.push(make_location(&dist_name, &state_name));
                }
            }
        }
    }

    Ok((statuses, locations))
}

fn normalize_ua_ru(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.to_lowercase().chars() {
        let mapped = match ch {
            'і' | 'ї' | 'й' | 'ы' => 'и',
            'є' | 'э' | 'ё' => 'е',
            'ґ' => 'г',
            'ь' | '\'' | '’' | 'ʼ' | '-' | '.' => continue,
            _ => ch,
        };
        out.push(mapped);
    }
    out
}

fn apply_ru_uk_aliases(norm_query: &str) -> String {
    const ALIASES: &[(&str, &str)] = &[
        ("киев", "киив"),
        ("харков", "харкив"),
        ("лвов", "лвив"),
        ("ровно", "ривне"),
        ("николаев", "миколаив"),
        ("одесса", "одеса"),
        ("днепр", "днипр"),
        ("белоцерк", "билоцерк"),
        ("кривои", "крив"),
        ("запорож", "запориж"),
        ("чернигов", "чернигив"),
        ("черновц", "чернивц"),
        ("тернопол", "тернопил"),
    ];
    let mut q = norm_query.to_string();
    for (ru, uk) in ALIASES {
        if q.contains(ru) {
            q = q.replace(ru, uk);
        }
    }
    q
}

fn fuzzy_subsequence_score(haystack: &str, needle: &str) -> Option<i32> {
    let hay: Vec<char> = haystack.chars().collect();
    let ned: Vec<char> = needle.chars().collect();
    if ned.is_empty() {
        return Some(0);
    }

    let mut hi = 0usize;
    let mut prev_pos: Option<usize> = None;
    let mut gaps = 0i32;

    for nc in ned {
        let mut matched = false;
        while hi < hay.len() {
            if hay[hi] == nc {
                if let Some(prev) = prev_pos {
                    gaps += (hi - prev - 1) as i32;
                }
                prev_pos = Some(hi);
                hi += 1;
                matched = true;
                break;
            }
            hi += 1;
        }
        if !matched {
            return None;
        }
    }
    Some((200 - gaps * 4).max(20))
}

fn score_location(loc: &AlertLocation, q: &str) -> i32 {
    let clean_name = loc.name.strip_prefix("м. ").unwrap_or(&loc.name);
    let norm_name = normalize_ua_ru(clean_name);
    let norm_oblast = normalize_ua_ru(&loc.oblast);
    let wants_oblast = q.contains("обл");

    let mut score = 0i32;
    if norm_name.starts_with(q) {
        score = 1000;
        if !wants_oblast && (loc.is_district || loc.name == "м. Київ" || loc.name == "Севастополь")
        {
            score += 20;
        }
    } else if norm_name.split_whitespace().any(|w| w.starts_with(q)) {
        score = 820;
    } else if norm_name.contains(q) {
        score = 650;
    } else if !norm_oblast.is_empty() && norm_oblast.contains(q) {
        score = 420;
    } else if let Some(sub) = fuzzy_subsequence_score(&norm_name, q) {
        score = sub;
    }

    if wants_oblast && !loc.is_district && score > 0 {
        score += 40;
    }
    score
}

pub fn search_in_locations(
    locs: &[AlertLocation],
    statuses: &HashMap<String, bool>,
    query: &str,
    limit: usize,
) -> Vec<AlertSearchHit> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        let mut out = Vec::new();
        for key in FEATURED_KEYS {
            if let Some(loc) = locs.iter().find(|l| l.name == *key) {
                out.push(AlertSearchHit {
                    alert: statuses.get(&loc.name).copied(),
                    location: loc.clone(),
                });
                if out.len() >= limit {
                    break;
                }
            }
        }
        return out;
    }

    let q_norm = apply_ru_uk_aliases(&normalize_ua_ru(trimmed));
    if q_norm.is_empty() {
        return Vec::new();
    }

    let mut scored: Vec<(i32, &AlertLocation)> = locs
        .iter()
        .filter_map(|loc| {
            let s = score_location(loc, &q_norm);
            if s > 0 {
                Some((s, loc))
            } else {
                None
            }
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));

    scored
        .into_iter()
        .take(limit)
        .map(|(_, loc)| AlertSearchHit {
            alert: statuses.get(&loc.name).copied(),
            location: loc.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_statuses_and_propagates_oblast_alert() {
        let sample = br#"{
            "version": 10,
            "states": {
                "\u041b\u0443\u0433\u0430\u043d\u0441\u044c\u043a\u0430 \u043e\u0431\u043b\u0430\u0441\u0442\u044c": {
                    "enabled": true,
                    "districts": {
                        "\u0421\u0442\u0430\u0440\u043e\u0431\u0456\u043b\u044c\u0441\u044c\u043a\u0438\u0439 \u0440\u0430\u0439\u043e\u043d": {"enabled": false}
                    }
                },
                "\u0414\u043d\u0456\u043f\u0440\u043e\u043f\u0435\u0442\u0440\u043e\u0432\u0441\u044c\u043a\u0430 \u043e\u0431\u043b\u0430\u0441\u0442\u044c": {
                    "enabled": false,
                    "districts": {
                        "\u0421\u0438\u043d\u0435\u043b\u044c\u043d\u0438\u043a\u0456\u0432\u0441\u044c\u043a\u0438\u0439 \u0440\u0430\u0439\u043e\u043d": {"enabled": true},
                        "\u041f\u0430\u0432\u043b\u043e\u0433\u0440\u0430\u0434\u0441\u044c\u043a\u0438\u0439 \u0440\u0430\u0439\u043e\u043d": {"enabled": false}
                    }
                }
            }
        }"#;
        let (map, locs) = parse_statuses_json(sample).expect("should parse statuses");
        assert_eq!(map.get("Старобільський район"), Some(&true));
        assert_eq!(map.get("Синельниківський район"), Some(&true));
        assert_eq!(map.get("Павлоградський район"), Some(&false));
        assert_eq!(locs.len(), 5);
    }

    #[test]
    fn fuzzy_search_finds_raions_in_uk_and_ru() {
        let locs = build_default_locations();
        assert_eq!(locs.len(), 153);
        let statuses = HashMap::new();

        let pav = search_in_locations(&locs, &statuses, "пав", 5);
        assert_eq!(pav[0].location.name, "Павлоградський район");

        let kiev = search_in_locations(&locs, &statuses, "киев", 5);
        assert_eq!(kiev[0].location.name, "м. Київ");

        let kryv = search_in_locations(&locs, &statuses, "крив", 5);
        assert!(kryv
            .iter()
            .any(|h| h.location.name == "Криворізький район"));

        let bc_uk = search_in_locations(&locs, &statuses, "білоцерк", 5);
        assert_eq!(bc_uk[0].location.name, "Білоцерківський район");

        let bc_ru = search_in_locations(&locs, &statuses, "белоцерк", 5);
        assert_eq!(bc_ru[0].location.name, "Білоцерківський район");

        let fuzzy = search_in_locations(&locs, &statuses, "пвл", 5);
        assert!(fuzzy
            .iter()
            .any(|h| h.location.name == "Павлоградський район"));
    }

    #[test]
    fn history_tracks_open_close_and_rollover() {
        let mut store = AlertHistoryStore::default();
        assert!(store.record_status("м. Київ", true, "2026-12-22", "10:05", 605));
        assert!(!store.record_status("м. Київ", true, "2026-12-22", "10:10", 610));
        let open = store.entries_for("м. Київ", "2026-12-22");
        assert_eq!(open.len(), 1);
        assert!(open[0].is_ongoing());
        assert_eq!(open[0].duration_minutes(620), 15);

        assert!(store.record_status("м. Київ", false, "2026-12-22", "10:34", 634));
        let closed = store.entries_for("м. Київ", "2026-12-22");
        assert_eq!(closed.len(), 1);
        assert_eq!(closed[0].end_hm.as_deref(), Some("10:34"));
        assert_eq!(closed[0].duration_minutes(700), 29);

        assert!(store.entries_for("м. Київ", "2026-12-23").is_empty());
        assert!(store.ensure_date("2026-12-23"));
        assert!(store.events.is_empty());
    }
}
