use std::mem::ManuallyDrop;
use std::time::Instant;
use windows::core::{Interface, PCWSTR};
use windows::Foundation::Numerics::Matrix3x2;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN, D2D1_GRADIENT_STOP, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1DeviceContext, ID2D1Factory, ID2D1Geometry, ID2D1GradientStopCollection,
    ID2D1LinearGradientBrush, ID2D1PathGeometry, ID2D1RadialGradientBrush, ID2D1RenderTarget,
    ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BRUSH_PROPERTIES,
    D2D1_CAP_STYLE_ROUND, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_EXTEND_MODE_CLAMP, D2D1_GAMMA_2_2,
    D2D1_LAYER_OPTIONS_NONE, D2D1_LAYER_PARAMETERS, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES,
};
use windows::Win32::Graphics::DirectWrite::{
    IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout, DWRITE_HIT_TEST_METRICS,
    DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

use crate::alerts::{local_minutes_now, AlertMonitor, AlertSearchHit, AlertStatus};
use crate::audio::{AudioController, VolumeState};
use crate::calc;
use crate::clipboard::ClipboardHistory;
use crate::config::{self, Config, WorldZone};
use crate::glass::GlassEngine;
use crate::i18n::{tr, Lang};
use crate::indexer::{self, FileIndexer, ItemKind, SearchHit};
use crate::media::{MediaController, MediaInfo};
use crate::physics::IslandMotion;
use crate::sysmon::SysMonitor;
use crate::theme::{self, DesignStyle, ThemeId, ThemePalette};
use crate::timer::{
    format_elapsed, format_utc_offset_time, StopwatchState, TimerPhase, TimerState,
};
use crate::updater::{AutoUpdater, UpdateStatus, APP_VERSION};

pub const CANVAS_W_DIP: f32 = 640.0;
pub const CANVAS_H_DIP: f32 = 450.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandMode {
    Collapsed,
    Expanded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Now = 0,
    Search = 1,
    System = 2,
    Time = 3,
    Clipboard = 4,
    Settings = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeSubTab {
    Timer = 0,
    Stopwatch = 1,
    WorldClock = 2,
}

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }

    fn d2d(self) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.x,
            top: self.y,
            right: self.x + self.w,
            bottom: self.y + self.h,
        }
    }
}

#[derive(Debug, Clone)]
pub struct QuickCmd {
    pub cmd: &'static str,
    pub desc_key: &'static str,
}

const QUICK_CMDS: &[QuickCmd] = &[
    QuickCmd {
        cmd: ">timer 25m",
        desc_key: "cmd_timer",
    },
    QuickCmd {
        cmd: ">clip",
        desc_key: "cmd_clip",
    },
    QuickCmd {
        cmd: ">center",
        desc_key: "cmd_center",
    },
    QuickCmd {
        cmd: ">autostart",
        desc_key: "cmd_autostart",
    },
    QuickCmd {
        cmd: ">reindex",
        desc_key: "cmd_reindex",
    },
    QuickCmd {
        cmd: ">lock",
        desc_key: "cmd_lock",
    },
    QuickCmd {
        cmd: ">sleep",
        desc_key: "cmd_sleep",
    },
    QuickCmd {
        cmd: ">exit",
        desc_key: "cmd_exit",
    },
];

pub enum SearchRow {
    Hit(SearchHit),
    Command(QuickCmd),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionTarget {
    None,
    Pill,
    CloseBtn,
    Tab(ActiveTab),
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    VolMute,
    VolSlider,
    TimerToggle,
    TimerReset,
    TimerPreset(u32),
    TimeSub(TimeSubTab),
    StopwatchToggle,
    StopwatchLap,
    StopwatchReset,
    ZoneRemove(usize),
    ZoneAddPreset(usize),
    ZoneCustomDec,
    ZoneCustomInc,
    ZoneCustomAdd,
    SearchCalcBanner,
    SearchRow(usize),
    ClipRow(usize),
    ClipPin(usize),
    ClipDelete(usize),
    ClipClear,
    ClipSearchBox,
    ClipSearchClear,
    SetLang(Lang),
    SetTheme(ThemeId),
    SetDesignStyle(DesignStyle),
    ToggleAutostart,
    ToggleSideDodge,
    ToggleAutoUpdate,
    CheckUpdatesNow,
    CenterIsland,
    OpenPatreon,
    OpenMonobank,
    CopyMonoCard,
    AlertSearchBox,
    AlertSearchClear,
    AlertPickRow(usize),
    AlertHistoryToggle,
}

const SEARCH_VISIBLE_ROWS: usize = 6;
const SEARCH_MAX_RESULTS: usize = 30;
const CLIP_VISIBLE_ROWS: usize = 4;
const MAX_RECENTS: usize = 6;

const ZONE_PRESETS: &[(&str, i32)] = &[
    ("Лондон", 0),
    ("Берлин", 60),
    ("Киев", 120),
    ("Дубай", 240),
    ("Токио", 540),
    ("Нью-Йорк", -300),
];

pub struct AppState {
    pub hwnd: HWND,
    pub config: Config,
    pub visible: bool,
    pub mode: IslandMode,
    pub active_tab: ActiveTab,
    pub time_sub: TimeSubTab,
    pub custom_tz_hours: i32,
    pub motion: IslandMotion,

    pub hovered: bool,
    pub cursor_x: f32,
    pub cursor_y: f32,
    pub dragging_volume: bool,

    pub query: String,
    pub calc_result: Option<String>,
    pub search_rows: Vec<SearchRow>,
    pub selected_idx: usize,
    pub search_scroll: usize,
    pub caret_epoch: Instant,

    pub clip_search_focused: bool,
    pub clip_query: String,
    pub clip_scroll: usize,

    pub alert_search_focused: bool,
    pub alert_query: String,
    pub alert_search_rows: Vec<AlertSearchHit>,
    pub alert_selected_idx: usize,
    pub alert_history_open: bool,
    pub alert_banner: Option<(bool, String, Instant)>,

    pub volume: VolumeState,
    pub volume_hud_until: Option<Instant>,
    pub toast: Option<(String, Instant)>,

    pub media_info: MediaInfo,
    pub last_media_poll: Instant,
    pub last_sys_poll: Instant,
    pub last_update_poll: Instant,
    pub start_time: Instant,

    pub indexer: FileIndexer,
    pub media: MediaController,
    pub audio: AudioController,
    pub sysmon: SysMonitor,
    pub clipboard: ClipboardHistory,
    pub timer: TimerState,
    pub stopwatch: StopwatchState,
    pub updater: AutoUpdater,
    pub alerts: AlertMonitor,

    pub hit_zones: Vec<(Rect, ActionTarget)>,
    pub pressed_target: Option<ActionTarget>,
    pub vol_track_rect: Option<Rect>,
    pub should_quit: bool,
}

impl AppState {
    pub fn new(hwnd: HWND, config: Config) -> Self {
        let mut audio = AudioController::new();
        let volume = audio.read();
        let indexer = FileIndexer::new(config.extra_dirs.clone());
        let mut motion = IslandMotion::new();
        motion.vol_fill.snap(volume.level);

        let updater = AutoUpdater::new();
        if config.auto_update && !config.update_url.trim().is_empty() {
            updater.check_now(config.update_url.clone(), false);
        }

        let alerts = AlertMonitor::new(
            config.lang == Lang::Uk,
            &config.alert_region,
        );

        let mut me = Self {
            hwnd,
            config,
            visible: true,
            mode: IslandMode::Collapsed,
            active_tab: ActiveTab::Now,
            time_sub: TimeSubTab::Timer,
            custom_tz_hours: 3,
            motion,
            hovered: false,
            cursor_x: CANVAS_W_DIP * 0.5,
            cursor_y: 25.0,
            dragging_volume: false,
            query: String::new(),
            calc_result: None,
            search_rows: Vec::new(),
            selected_idx: 0,
            search_scroll: 0,
            caret_epoch: Instant::now(),
            clip_search_focused: false,
            clip_query: String::new(),
            clip_scroll: 0,
            alert_search_focused: false,
            alert_query: String::new(),
            alert_search_rows: Vec::new(),
            alert_selected_idx: 0,
            alert_history_open: false,
            alert_banner: None,
            volume,
            volume_hud_until: None,
            toast: None,
            media_info: MediaInfo::default(),
            last_media_poll: Instant::now(),
            last_sys_poll: Instant::now(),
            last_update_poll: Instant::now(),
            start_time: Instant::now(),
            indexer,
            media: MediaController::new(),
            audio,
            sysmon: SysMonitor::new(),
            clipboard: ClipboardHistory::new(),
            timer: TimerState::new(),
            stopwatch: StopwatchState::new(),
            updater,
            alerts,
            hit_zones: Vec::new(),
            pressed_target: None,
            vol_track_rect: None,
            should_quit: false,
        };
        me.refresh_search();
        me.sync_targets();
        me
    }

    pub fn pal(&self) -> ThemePalette {
        theme::palette(self.config.theme)
    }

    pub fn current_pill_rect(&self) -> Rect {
        let w = (self.motion.width.value + self.motion.jelly_w.value).max(160.0);
        let h = (self.motion.height.value + self.motion.jelly_h.value).max(28.0);
        let x = (CANVAS_W_DIP - w) * 0.5;
        let y = self.motion.top_y.value;
        Rect { x, y, w, h }
    }

    pub fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn center_island(&mut self) {
        self.motion.pos_x.set_target(0.0);
        self.motion.pos_y.set_target(0.0);
        self.motion.trigger_jelly_impulse(1.0);
    }

    pub fn set_mode(&mut self, next: IslandMode) {
        self.mode = next;
        if next == IslandMode::Collapsed {
            self.alert_search_focused = false;
            self.alert_query.clear();
            self.alert_history_open = false;
        } else {
            self.alert_banner = None;
        }
        self.sysmon
            .set_gpu_polling(next == IslandMode::Expanded && self.active_tab == ActiveTab::System);
        self.sync_targets();
    }

    pub fn open_tab(&mut self, tab: ActiveTab) {
        self.mode = IslandMode::Expanded;
        self.active_tab = tab;
        if tab != ActiveTab::Settings {
            self.alert_search_focused = false;
            self.alert_query.clear();
            self.alert_history_open = false;
        }
        if tab != ActiveTab::Clipboard {
            self.clip_search_focused = false;
        }
        self.sysmon.set_gpu_polling(tab == ActiveTab::System);
        if tab == ActiveTab::Search {
            self.selected_idx = 0;
            self.search_scroll = 0;
            self.caret_epoch = Instant::now();
            self.refresh_search();
            self.motion.sel_y.snap(0.0);
        } else if tab == ActiveTab::Clipboard {
            self.clip_scroll = 0;
            self.caret_epoch = Instant::now();
        } else if tab == ActiveTab::System {
            self.sysmon.refresh_cache();
        }
        self.sync_targets();
    }

    pub fn open_alert_search(&mut self) {
        self.alert_history_open = false;
        self.alert_search_focused = true;
        self.alert_selected_idx = 0;
        self.caret_epoch = Instant::now();
        self.refresh_alert_search();
    }

    pub fn close_alert_search(&mut self) {
        self.alert_search_focused = false;
        self.alert_query.clear();
        self.alert_search_rows.clear();
        self.alert_selected_idx = 0;
    }

    pub fn toggle_alert_history(&mut self) {
        self.alert_search_focused = false;
        self.alert_query.clear();
        self.alert_history_open = !self.alert_history_open;
    }

    pub fn trigger_alert_banner(&mut self, is_active: bool) {
        self.alert_banner = Some((
            is_active,
            self.alerts.snapshot.region_short.clone(),
            Instant::now(),
        ));
        if self.mode == IslandMode::Collapsed {
            self.motion.trigger_jelly_impulse(0.95);
            self.sync_targets();
        }
    }

    pub fn refresh_alert_search(&mut self) {
        self.alert_search_rows = self.alerts.search_locations(&self.alert_query, 5);
        if self.alert_selected_idx >= self.alert_search_rows.len() {
            self.alert_selected_idx = 0;
        }
    }

    pub fn pick_alert_row(&mut self, idx: usize) {
        if let Some(hit) = self.alert_search_rows.get(idx).cloned() {
            self.alerts.set_region_by_key(&hit.location.name);
            self.config.alert_region = self.alerts.snapshot.api_key.clone();
            crate::config::save(&self.config);
            self.close_alert_search();
        }
    }

    pub fn sync_targets(&mut self) {
        let now = Instant::now();
        let hud_active = self.volume_hud_until.map(|t| now < t).unwrap_or(false);

        match self.mode {
            IslandMode::Collapsed => {
                self.motion.expand_alpha.set_target(0.0);
                self.motion.top_y.set_target(8.0);
                let uk = self.config.lang == Lang::Uk;
                let tok = theme::style_tokens(self.config.design_style);
                if uk && self.alert_banner.is_some() {
                    self.motion.width.set_target(444.0);
                    self.motion.height.set_target(54.0);
                    self.motion.radius.set_target(26.0);
                } else if hud_active {
                    self.motion.width.set_target(280.0);
                    self.motion.height.set_target(38.0);
                    self.motion.radius.set_target(tok.radius_collapsed_hover);
                } else if self.hovered {
                    let target_w = if self.media_info.has_session {
                        if uk { 352.0 } else { 286.0 }
                    } else if uk {
                        326.0
                    } else {
                        256.0
                    };
                    self.motion.width.set_target(target_w);
                    self.motion.height.set_target(38.0);
                    self.motion.radius.set_target(tok.radius_collapsed_hover);
                } else {
                    let target_w = if uk {
                        if self.media_info.has_session && self.media_info.is_playing {
                            336.0
                        } else {
                            304.0
                        }
                    } else if self.media_info.has_session && self.media_info.is_playing {
                        260.0
                    } else {
                        232.0
                    };
                    self.motion.width.set_target(target_w);
                    self.motion.height.set_target(34.0);
                    self.motion.radius.set_target(tok.radius_collapsed);
                }
            }
            IslandMode::Expanded => {
                self.motion.expand_alpha.set_target(1.0);
                self.motion.top_y.set_target(10.0);
                self.motion.width.set_target(604.0);
                let tok = theme::style_tokens(self.config.design_style);
                self.motion.radius.set_target(tok.radius_expanded);
                self.motion.tab_x.set_target((self.active_tab as usize) as f32);

                let target_h = match self.active_tab {
                    ActiveTab::Now => 218.0,
                    ActiveTab::Search => {
                        let rows = self.search_rows.len().clamp(1, 6) as f32;
                        let calc_h = if self.calc_result.is_some() {
                            46.0
                        } else {
                            0.0
                        };
                        (102.0 + calc_h + rows * 43.0 + 28.0).clamp(186.0, 422.0)
                    }
                    ActiveTab::System => 296.0,
                    ActiveTab::Time => match self.time_sub {
                        TimeSubTab::Timer => 232.0,
                        TimeSubTab::Stopwatch => 238.0,
                        TimeSubTab::WorldClock => 286.0,
                    },
                    ActiveTab::Clipboard => 286.0,
                    ActiveTab::Settings => {
                        if self.config.lang == Lang::Uk {
                            392.0
                        } else {
                            354.0
                        }
                    }
                };
                self.motion.height.set_target(target_h);
                if self.active_tab == ActiveTab::Search {
                    self.ensure_search_scroll();
                    let rel = self.selected_idx.saturating_sub(self.search_scroll);
                    self.motion.sel_y.set_target(rel as f32 * 43.0);
                }
            }
        }
    }

    pub fn ensure_search_scroll(&mut self) {
        let len = self.search_rows.len();
        if len <= SEARCH_VISIBLE_ROWS {
            self.search_scroll = 0;
            return;
        }
        let max_scroll = len - SEARCH_VISIBLE_ROWS;
        if self.selected_idx < self.search_scroll {
            self.search_scroll = self.selected_idx;
        } else if self.selected_idx >= self.search_scroll + SEARCH_VISIBLE_ROWS {
            self.search_scroll = self.selected_idx + 1 - SEARCH_VISIBLE_ROWS;
        }
        self.search_scroll = self.search_scroll.min(max_scroll);
    }

    pub fn scroll_search(&mut self, delta_rows: isize) {
        let len = self.search_rows.len();
        if len <= SEARCH_VISIBLE_ROWS {
            self.search_scroll = 0;
            return;
        }
        let max_scroll = (len - SEARCH_VISIBLE_ROWS) as isize;
        let next = (self.search_scroll as isize + delta_rows).clamp(0, max_scroll) as usize;
        self.search_scroll = next;
        // Keep selection inside visible viewport so keyboard navigation feels natural.
        if self.selected_idx < self.search_scroll {
            self.selected_idx = self.search_scroll;
        } else if self.selected_idx >= self.search_scroll + SEARCH_VISIBLE_ROWS {
            self.selected_idx = self.search_scroll + SEARCH_VISIBLE_ROWS - 1;
        }
        self.sync_targets();
    }

    pub fn scroll_clipboard(&mut self, delta_rows: isize) {
        let len = self.clipboard.filtered_indices(&self.clip_query).len();
        if len <= CLIP_VISIBLE_ROWS {
            self.clip_scroll = 0;
            return;
        }
        let max_scroll = (len - CLIP_VISIBLE_ROWS) as isize;
        self.clip_scroll = (self.clip_scroll as isize + delta_rows).clamp(0, max_scroll) as usize;
    }

    pub fn copy_search_selection(&mut self) -> bool {
        let text = if let Some(ref res) = self.calc_result {
            if self.search_rows.is_empty() {
                Some(res.clone())
            } else {
                match self.search_rows.get(self.selected_idx) {
                    Some(SearchRow::Hit(h)) => Some(h.full_path.clone()),
                    Some(SearchRow::Command(c)) => Some(c.cmd.to_string()),
                    None => Some(res.clone()),
                }
            }
        } else {
            match self.search_rows.get(self.selected_idx) {
                Some(SearchRow::Hit(h)) => Some(h.full_path.clone()),
                Some(SearchRow::Command(c)) => Some(c.cmd.to_string()),
                None => None,
            }
        };
        if let Some(val) = text {
            if self.clipboard.copy_to_clipboard(self.hwnd, &val) {
                self.show_toast(format!("{}: {}", tr(self.config.lang, "toast_copied"), val));
                return true;
            }
        }
        false
    }

    fn record_recent(&mut self, path: &str) {
        self.config
            .recent_paths
            .retain(|p| !p.eq_ignore_ascii_case(path));
        self.config.recent_paths.insert(0, path.to_string());
        self.config.recent_paths.truncate(MAX_RECENTS);
        config::save(&self.config);
    }

    pub fn refresh_search(&mut self) {
        self.calc_result = calc::evaluate(&self.query);
        let q = self.query.trim();
        if q.starts_with('>') {
            let needle = q.to_lowercase();
            self.search_rows = QUICK_CMDS
                .iter()
                .filter(|c| c.cmd.contains(&needle) || needle == ">")
                .cloned()
                .map(SearchRow::Command)
                .collect();
        } else {
            let mut rows = Vec::new();
            let mut seen_paths: Vec<String> = Vec::new();
            if q.is_empty() {
                for p in &self.config.recent_paths {
                    seen_paths.push(p.to_lowercase());
                    rows.push(SearchRow::Hit(hit_from_path(p)));
                }
            }
            let hits = self.indexer.search(q, SEARCH_MAX_RESULTS);
            for h in hits {
                if !seen_paths.iter().any(|s| s == &h.full_path.to_lowercase()) {
                    rows.push(SearchRow::Hit(h));
                }
            }
            self.search_rows = rows;
        }
        if self.selected_idx >= self.search_rows.len() {
            self.selected_idx = 0;
        }
        self.ensure_search_scroll();
        self.sync_targets();
    }

    pub fn execute_search_selection(&mut self, reveal_folder: bool) {
        if self.search_rows.is_empty() {
            if let Some(res) = self.calc_result.clone() {
                if self.clipboard.copy_to_clipboard(self.hwnd, &res) {
                    let msg = format!("{}: {}", tr(self.config.lang, "toast_copied"), res);
                    self.show_toast(msg);
                    self.set_mode(IslandMode::Collapsed);
                }
            }
            return;
        }

        let idx = self.selected_idx.min(self.search_rows.len() - 1);
        match &self.search_rows[idx] {
            SearchRow::Hit(hit) => {
                let path = hit.full_path.clone();
                if reveal_folder {
                    indexer::reveal_in_explorer(&path);
                } else {
                    self.record_recent(&path);
                    indexer::open_path(&path);
                }
                self.set_mode(IslandMode::Collapsed);
            }
            SearchRow::Command(cmd) => {
                let name = cmd.cmd;
                self.run_command_str(name);
            }
        }
    }

    pub fn run_command_str(&mut self, raw: &str) {
        let lower = raw.trim().to_lowercase();
        if lower.starts_with(">timer") {
            let mins = lower
                .split_whitespace()
                .nth(1)
                .and_then(|s| s.trim_end_matches('m').parse::<u32>().ok())
                .unwrap_or(25);
            self.timer.start_minutes(mins);
            self.time_sub = TimeSubTab::Timer;
            self.open_tab(ActiveTab::Time);
            self.show_toast(format!("{}: {}m", tr(self.config.lang, "time_timer"), mins));
        } else if lower == ">clip" {
            self.open_tab(ActiveTab::Clipboard);
        } else if lower == ">center" {
            self.center_island();
            self.set_mode(IslandMode::Collapsed);
        } else if lower == ">autostart" {
            self.toggle_autostart();
            self.set_mode(IslandMode::Collapsed);
        } else if lower == ">reindex" {
            self.indexer.reindex(self.config.extra_dirs.clone());
            self.show_toast(tr(self.config.lang, "toast_reindex"));
            self.set_mode(IslandMode::Collapsed);
        } else if lower == ">lock" {
            self.set_mode(IslandMode::Collapsed);
            unsafe {
                let _ = LockWorkStation();
            }
        } else if lower == ">sleep" {
            self.set_mode(IslandMode::Collapsed);
            let exe: Vec<u16> = "rundll32.exe\0".encode_utf16().collect();
            let args: Vec<u16> = "powrprof.dll,SetSuspendState 0,1,0\0"
                .encode_utf16()
                .collect();
            unsafe {
                ShellExecuteW(
                    None,
                    None,
                    PCWSTR(exe.as_ptr()),
                    PCWSTR(args.as_ptr()),
                    None,
                    SW_HIDE,
                );
            }
        } else if lower == ">exit" {
            self.should_quit = true;
        }
    }

    pub fn toggle_autostart(&mut self) {
        let next = !self.config.autostart;
        if config::set_autostart(next) {
            self.config.autostart = next;
            config::save(&self.config);
            let key = if next {
                "toast_autostart_on"
            } else {
                "toast_autostart_off"
            };
            self.show_toast(tr(self.config.lang, key));
        }
    }

    pub fn adjust_volume(&mut self, delta: f32) {
        self.volume = self.audio.step(delta);
        self.motion.vol_fill.set_target(self.volume.level);
        if self.mode == IslandMode::Collapsed {
            self.volume_hud_until = Some(Instant::now() + std::time::Duration::from_millis(1450));
            self.sync_targets();
        }
    }

    pub fn set_volume_at_x(&mut self, x: f32) {
        if let Some(track) = self.vol_track_rect {
            let frac = ((x - track.x) / track.w).clamp(0.0, 1.0);
            self.volume = self.audio.set_level(frac);
            self.motion.vol_fill.set_target(self.volume.level);
        }
    }

    pub fn hit_test(&self, px: f32, py: f32) -> ActionTarget {
        for (rect, target) in self.hit_zones.iter().rev() {
            if rect.contains(px, py) {
                return *target;
            }
        }
        if self.current_pill_rect().contains(px, py) {
            ActionTarget::Pill
        } else {
            ActionTarget::None
        }
    }

    pub fn update_periodic(&mut self, dt: f32) -> bool {
        let mut needs_redraw = self.motion.step_all(dt);
        let now = Instant::now();

        if self
            .updater
            .restart_requested
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            self.should_quit = true;
            return true;
        }

        if let Some(until) = self.volume_hud_until {
            if now >= until {
                self.volume_hud_until = None;
                self.sync_targets();
                needs_redraw = true;
            }
        }

        if let Some((_, t0)) = self.toast {
            if now.duration_since(t0).as_secs_f32() > 2.2 {
                self.toast = None;
                needs_redraw = true;
            }
        }

        if self.timer.tick() {
            needs_redraw = true;
        }
        if self.stopwatch.tick() {
            needs_redraw = true;
        }

        let media_interval = match self.mode {
            IslandMode::Collapsed => 1.0,
            _ => 0.45,
        };
        if now.duration_since(self.last_media_poll).as_secs_f32() >= media_interval {
            self.last_media_poll = now;
            if let Some(next_media) = self.media.snapshot() {
                if next_media.has_session != self.media_info.has_session
                    || next_media.is_playing != self.media_info.is_playing
                    || next_media.title != self.media_info.title
                    || next_media.artist != self.media_info.artist
                    || (next_media.position_sec - self.media_info.position_sec).abs() > 0.5
                    || (next_media.duration_sec - self.media_info.duration_sec).abs() > 0.5
                {
                    self.media_info = next_media;
                    self.sync_targets();
                    needs_redraw = true;
                }
            }
        }

        let sys_interval =
            if self.mode == IslandMode::Expanded && self.active_tab == ActiveTab::System {
                1.0
            } else if self.mode == IslandMode::Expanded && self.active_tab == ActiveTab::Now {
                1.2
            } else {
                2.5
            };
        if now.duration_since(self.last_sys_poll).as_secs_f32() >= sys_interval {
            self.last_sys_poll = now;
            if self.sysmon.refresh_cache()
                && (self.mode == IslandMode::Expanded || self.mode == IslandMode::Collapsed)
            {
                needs_redraw = true;
            }
        }

        if self.config.auto_update
            && !self.config.update_url.trim().is_empty()
            && now.duration_since(self.last_update_poll).as_secs_f32() >= 1800.0
        {
            self.last_update_poll = now;
            self.updater.check_now(self.config.update_url.clone(), false);
        }

        if let Some((_, _, started)) = &self.alert_banner {
            if now.duration_since(*started).as_secs_f32() >= 6.5 {
                self.alert_banner = None;
                self.sync_targets();
                needs_redraw = true;
            }
        }

        if self.config.lang == Lang::Uk {
            let prev_status = self.alerts.snapshot.status;
            let prev_key = self.alerts.snapshot.api_key.clone();
            if self.alerts.refresh_cache() {
                let next_status = self.alerts.snapshot.status;
                if self.alerts.snapshot.api_key == prev_key
                    && ((prev_status == AlertStatus::Clear && next_status == AlertStatus::Active)
                        || (prev_status == AlertStatus::Active && next_status == AlertStatus::Clear))
                {
                    self.trigger_alert_banner(next_status == AlertStatus::Active);
                }
                needs_redraw = true;
            }
        }

        if (self.media_info.has_session && self.media_info.is_playing)
            || (self.config.lang == Lang::Uk && self.alerts.snapshot.status == AlertStatus::Active)
            || self.alert_banner.is_some()
            || (self.mode == IslandMode::Expanded && self.active_tab == ActiveTab::Search)
            || (self.mode == IslandMode::Expanded
                && self.active_tab == ActiveTab::Clipboard
                && self.clip_search_focused)
            || (self.mode == IslandMode::Expanded
                && self.active_tab == ActiveTab::Settings
                && self.alert_search_focused)
            || self.stopwatch.running
            || self.toast.is_some()
        {
            needs_redraw = true;
        }

        needs_redraw
    }

    pub fn render(&mut self, glass: &mut GlassEngine) -> windows::core::Result<()> {
        self.hit_zones.clear();
        self.vol_track_rect = None;

        let pill = self.current_pill_rect();
        let radius = self.motion.radius.value.min(pill.h * 0.5);
        let pal = self.pal();
        glass.set_backdrop_clear(self.config.design_style == DesignStyle::LiquidGlass);
        glass.update_pill_geometry(pill.x, pill.y, pill.w, pill.h, radius);
        glass.begin_draw();

        let ctx = &glass.d2d_ctx;
        let factory = unsafe { ctx.GetFactory()? };
        draw_pill_shell(ctx, pill, radius, self, &pal, glass.has_live_backdrop)?;

        // Clip all interior UI content to the spring-animated glass shape.
        let clip_geo = unsafe {
            factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT {
                rect: pill.d2d(),
                radiusX: radius,
                radiusY: radius,
            })?
        };
        let mask_geom: ID2D1Geometry = clip_geo.cast()?;
        let layer_params = D2D1_LAYER_PARAMETERS {
            contentBounds: pill.d2d(),
            geometricMask: ManuallyDrop::new(Some(mask_geom)),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: Matrix3x2::identity(),
            opacity: 1.0,
            opacityBrush: ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS_NONE,
        };
        unsafe {
            ID2D1RenderTarget::PushLayer(ctx, &layer_params, None);
        }

        let draw_res = match self.mode {
            IslandMode::Collapsed => self.draw_collapsed(ctx, &factory, glass, pill, &pal),
            IslandMode::Expanded => self.draw_expanded(ctx, &factory, glass, pill, &pal),
        };

        unsafe {
            ctx.PopLayer();
            let _ = ManuallyDrop::into_inner(layer_params.geometricMask);
            let _ = ManuallyDrop::into_inner(layer_params.opacityBrush);
        }
        draw_res?;
        glass.end_draw(1)?;
        Ok(())
    }

    fn draw_collapsed(
        &mut self,
        ctx: &ID2D1DeviceContext,
        factory: &ID2D1Factory,
        glass: &GlassEngine,
        pill: Rect,
        pal: &ThemePalette,
    ) -> windows::core::Result<()> {
        let hud_active = self
            .volume_hud_until
            .map(|t| Instant::now() < t)
            .unwrap_or(false);

        if hud_active {
            let icon_x = pill.x + 16.0;
            let icon_cy = pill.y + pill.h * 0.5;
            draw_speaker_icon(ctx, factory, icon_x, icon_cy, self.volume.muted, pal)?;

            let track_x = icon_x + 22.0;
            let track_w = pill.w - 96.0;
            let track_y = icon_cy - 3.0;
            let bg_brush = solid_brush(ctx, pal.chip_bg)?;
            let fill_brush = solid_brush(
                ctx,
                if self.volume.muted {
                    pal.ink_secondary
                } else {
                    pal.accent
                },
            )?;
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: track_x,
                            top: track_y,
                            right: track_x + track_w,
                            bottom: track_y + 6.0,
                        },
                        radiusX: 3.0,
                        radiusY: 3.0,
                    },
                    &bg_brush,
                );
                let fill_w = (track_w * self.motion.vol_fill.value).max(4.0);
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: track_x,
                            top: track_y,
                            right: track_x + fill_w,
                            bottom: track_y + 6.0,
                        },
                        radiusX: 3.0,
                        radiusY: 3.0,
                    },
                    &fill_brush,
                );
            }
            let pct_txt = if self.volume.muted {
                tr(self.config.lang, "muted").to_string()
            } else {
                format!("{}%", (self.volume.level * 100.0).round() as u32)
            };
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_secondary,
                &pct_txt,
                Rect {
                    x: track_x + track_w + 6.0,
                    y: pill.y,
                    w: 48.0,
                    h: pill.h,
                },
                pal.ink_primary,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            )?;
            return Ok(());
        }

        if let Some((is_active, ref region, _)) = self.alert_banner {
            if self.config.lang == Lang::Uk {
                let t = self.start_time.elapsed().as_secs_f32();
                let st = if is_active {
                    AlertStatus::Active
                } else {
                    AlertStatus::Clear
                };
                let ac = alert_palette(self.config.theme, st, pal);
                let cy = pill.y + pill.h * 0.5;
                let icon_cx = pill.x + 26.0;
                if is_active {
                    draw_alert_radar_dot(ctx, icon_cx, cy, t, ac.dot)?;
                } else {
                    let halo_b = solid_brush(ctx, theme::with_alpha(ac.dot, 0.20))?;
                    unsafe {
                        ctx.FillEllipse(
                            &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                                point: D2D_POINT_2F { x: icon_cx, y: cy },
                                radiusX: 11.0,
                                radiusY: 11.0,
                            },
                            &halo_b,
                        );
                    }
                    draw_alert_shield_icon(ctx, factory, icon_cx, cy, ac.dot)?;
                }
                let title_key = if is_active {
                    "alert_banner_on"
                } else {
                    "alert_banner_off"
                };
                let text_x = pill.x + 48.0;
                let text_w = (pill.w - 116.0).max(120.0);
                draw_text_aligned(
                    ctx,
                    &glass.dwrite,
                    &glass.formats.pill_primary,
                    tr(self.config.lang, title_key),
                    Rect {
                        x: text_x,
                        y: pill.y + 8.0,
                        w: text_w,
                        h: 21.0,
                    },
                    if is_active { ac.text } else { ac.dot },
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )?;
                draw_text_aligned(
                    ctx,
                    &glass.dwrite,
                    &glass.formats.pill_secondary,
                    region,
                    Rect {
                        x: text_x,
                        y: pill.y + 27.0,
                        w: text_w,
                        h: 19.0,
                    },
                    pal.ink_secondary,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )?;
                let clock = local_clock_string();
                draw_text_aligned(
                    ctx,
                    &glass.dwrite,
                    &glass.formats.pill_secondary,
                    &clock,
                    Rect {
                        x: pill.x + pill.w - 64.0,
                        y: pill.y,
                        w: 48.0,
                        h: pill.h,
                    },
                    pal.ink_secondary,
                    DWRITE_TEXT_ALIGNMENT_TRAILING,
                )?;
                return Ok(());
            }
        }

        if let Some((ref msg, _)) = self.toast {
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_primary,
                msg,
                pill,
                pal.accent,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            return Ok(());
        }

        let left_x = pill.x + 14.0;
        let cy = pill.y + pill.h * 0.5;
        let t = self.start_time.elapsed().as_secs_f32();
        let uk_alerts = self.config.lang == Lang::Uk;
        let show_mini_media = self.hovered && self.media_info.has_session;
        let track_max_w = {
            let right_reserve = if show_mini_media { 126.0 } else { 110.0 };
            let alert_reserve = if uk_alerts { 22.0 } else { 0.0 };
            (pill.w - right_reserve - alert_reserve).max(48.0)
        };

        if self.media_info.has_session && self.media_info.is_playing {
            draw_equalizer(ctx, left_x, cy, t, true, pal.status_ok)?;
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_primary,
                &self.media_info.title,
                Rect {
                    x: left_x + 20.0,
                    y: pill.y,
                    w: track_max_w,
                    h: pill.h,
                },
                pal.ink_primary,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
        } else {
            let clock = local_clock_string();
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_primary,
                &clock,
                Rect {
                    x: left_x,
                    y: pill.y,
                    w: 52.0,
                    h: pill.h,
                },
                pal.ink_primary,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
        }

        if uk_alerts {
            let ac = alert_palette(self.config.theme, self.alerts.snapshot.status, pal);
            let right_cluster_w = if show_mini_media { 82.0 } else { 78.0 };
            let sx = pill.x + pill.w - right_cluster_w - 8.0;
            if self.alerts.snapshot.status == AlertStatus::Active {
                draw_alert_radar_dot(ctx, sx, cy, t, ac.dot)?;
            } else {
                draw_alert_shield_icon(ctx, factory, sx, cy, ac.dot)?;
            }
        }

        if show_mini_media {
            let btn_size = 22.0f32;
            let btn_y = pill.y + (pill.h - btn_size) * 0.5;
            let right_edge = pill.x + pill.w - 10.0;
            let next_r = Rect {
                x: right_edge - btn_size,
                y: btn_y,
                w: btn_size,
                h: btn_size,
            };
            let play_r = Rect {
                x: next_r.x - btn_size - 2.0,
                y: btn_y,
                w: btn_size,
                h: btn_size,
            };
            let prev_r = Rect {
                x: play_r.x - btn_size - 2.0,
                y: btn_y,
                w: btn_size,
                h: btn_size,
            };
            let hover_bg = solid_brush(ctx, pal.chip_bg)?;
            for (r, target, icon) in [
                (prev_r, ActionTarget::MediaPrev, MediaIcon::Prev),
                (
                    play_r,
                    ActionTarget::MediaPlayPause,
                    if self.media_info.is_playing {
                        MediaIcon::Pause
                    } else {
                        MediaIcon::Play
                    },
                ),
                (next_r, ActionTarget::MediaNext, MediaIcon::Next),
            ] {
                let over = r.contains(self.cursor_x, self.cursor_y);
                if over {
                    unsafe {
                        ctx.FillRoundedRectangle(
                            &D2D1_ROUNDED_RECT {
                                rect: r.d2d(),
                                radiusX: 6.0,
                                radiusY: 6.0,
                            },
                            &hover_bg,
                        );
                    }
                }
                let col = if over {
                    pal.accent
                } else {
                    pal.ink_primary
                };
                draw_media_icon(ctx, factory, r, icon, col)?;
                self.hit_zones.push((r, target));
            }
        } else {
            let (right_txt, right_color) =
                if self.timer.phase == TimerPhase::Running || self.timer.phase == TimerPhase::Paused
                {
                    let col = if self.timer.phase == TimerPhase::Running {
                        pal.status_ok
                    } else {
                        pal.status_warn
                    };
                    (self.timer.formatted(), col)
                } else if self.stopwatch.running {
                    (self.stopwatch.formatted_short(), pal.accent)
                } else {
                    (
                        format!("CPU {}%", self.sysmon.stats.cpu_pct),
                        pal.ink_secondary,
                    )
                };

            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_secondary,
                &right_txt,
                Rect {
                    x: pill.x + pill.w - 86.0,
                    y: pill.y,
                    w: 72.0,
                    h: pill.h,
                },
                right_color,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            )?;
        }

        if self.media_info.has_session && self.media_info.duration_sec > 0.0 {
            let frac = (self.media_info.position_sec / self.media_info.duration_sec)
                .clamp(0.0, 1.0) as f32;
            let bar_w = (pill.w - 28.0) * frac;
            if bar_w > 1.0 {
                let bar_bg = solid_brush(ctx, theme::with_alpha(pal.accent, 0.72))?;
                unsafe {
                    ctx.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: pill.x + 14.0,
                                top: pill.y + pill.h - 2.5,
                                right: pill.x + 14.0 + bar_w,
                                bottom: pill.y + pill.h - 0.5,
                            },
                            radiusX: 1.0,
                            radiusY: 1.0,
                        },
                        &bar_bg,
                    );
                }
            }
        }
        Ok(())
    }

    fn draw_expanded(
        &mut self,
        ctx: &ID2D1DeviceContext,
        factory: &ID2D1Factory,
        glass: &GlassEngine,
        pill: Rect,
        pal: &ThemePalette,
    ) -> windows::core::Result<()> {
        let lang = self.config.lang;
        let tabs = [
            (tr(lang, "tab_now"), ActiveTab::Now),
            (tr(lang, "tab_search"), ActiveTab::Search),
            (tr(lang, "tab_system"), ActiveTab::System),
            (tr(lang, "tab_time"), ActiveTab::Time),
            (tr(lang, "tab_clip"), ActiveTab::Clipboard),
            (tr(lang, "tab_settings"), ActiveTab::Settings),
        ];
        let tab_w = 88.0;
        let tab_y = pill.y + 9.0;
        let tab_x0 = pill.x + 14.0;

        let tok = theme::style_tokens(self.config.design_style);
        let active_capsule = Rect {
            x: tab_x0 + self.motion.tab_x.value * tab_w,
            y: tab_y,
            w: tab_w - 4.0,
            h: 27.0,
        };
        let cap_color = match self.config.design_style {
            DesignStyle::Material => theme::with_alpha(pal.accent, 0.24),
            DesignStyle::Spatial => theme::with_alpha(pal.accent, 0.20),
            DesignStyle::LiquidGlass => pal.accent_soft,
        };
        let cap_brush = solid_brush(ctx, cap_color)?;
        let cap_rr = D2D1_ROUNDED_RECT {
            rect: active_capsule.d2d(),
            radiusX: tok.radius_tab,
            radiusY: tok.radius_tab,
        };
        unsafe {
            ctx.FillRoundedRectangle(&cap_rr, &cap_brush);
            if tok.tab_border {
                let rim_col = match self.config.design_style {
                    DesignStyle::Spatial => theme::c(1.0, 1.0, 1.0, 0.28),
                    _ => theme::with_alpha(pal.accent, 0.34),
                };
                let rim_b = solid_brush(ctx, rim_col)?;
                ctx.DrawRoundedRectangle(&cap_rr, &rim_b, 0.85, None);
            }
        }

        for (i, (label, tab)) in tabs.iter().enumerate() {
            let r = Rect {
                x: tab_x0 + i as f32 * tab_w,
                y: tab_y,
                w: tab_w - 4.0,
                h: 27.0,
            };
            let is_active = self.active_tab == *tab;
            let is_hover = r.contains(self.cursor_x, self.cursor_y);
            let is_press = self.pressed_target == Some(ActionTarget::Tab(*tab));
            if !is_active && (is_hover || is_press) {
                let is_light = self.config.theme == ThemeId::Frost;
                let fill = theme::interactive_fill(pal, is_light, is_hover, is_press);
                let fb = solid_brush(ctx, fill)?;
                unsafe {
                    ctx.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: r.d2d(),
                            radiusX: tok.radius_tab,
                            radiusY: tok.radius_tab,
                        },
                        &fb,
                    );
                }
            }
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_primary,
                label,
                r,
                if is_active {
                    pal.accent
                } else if is_hover {
                    pal.ink_primary
                } else {
                    pal.ink_secondary
                },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            self.hit_zones.push((r, ActionTarget::Tab(*tab)));
        }

        let close_rect = Rect {
            x: pill.x + pill.w - 40.0,
            y: tab_y,
            w: 27.0,
            h: 27.0,
        };
        let close_hover = close_rect.contains(self.cursor_x, self.cursor_y);
        let close_press = self.pressed_target == Some(ActionTarget::CloseBtn);
        if close_hover || close_press {
            let is_light = self.config.theme == ThemeId::Frost;
            let fill = theme::interactive_fill(pal, is_light, close_hover, close_press);
            let fb = solid_brush(ctx, fill)?;
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: close_rect.d2d(),
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    &fb,
                );
            }
        }
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.row_title,
            "×",
            close_rect,
            if close_hover {
                pal.ink_primary
            } else {
                pal.ink_secondary
            },
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        self.hit_zones.push((close_rect, ActionTarget::CloseBtn));

        draw_hairline(ctx, pill.x + 14.0, pill.y + 42.0, pill.x + pill.w - 14.0, pal.hairline)?;

        match self.active_tab {
            ActiveTab::Now => self.draw_tab_now(ctx, factory, glass, pill, pal),
            ActiveTab::Search => self.draw_tab_search(ctx, factory, glass, pill, pal),
            ActiveTab::System => self.draw_tab_system(ctx, glass, pill, pal),
            ActiveTab::Time => self.draw_tab_time(ctx, glass, pill, pal),
            ActiveTab::Clipboard => self.draw_tab_clipboard(ctx, glass, pill, pal),
            ActiveTab::Settings => self.draw_tab_settings(ctx, glass, pill, pal),
        }
    }

    fn draw_tab_now(
        &mut self,
        ctx: &ID2D1DeviceContext,
        factory: &ID2D1Factory,
        glass: &GlassEngine,
        pill: Rect,
        pal: &ThemePalette,
    ) -> windows::core::Result<()> {
        let lang = self.config.lang;
        let body_x = pill.x + 20.0;
        let body_w = pill.w - 40.0;
        let media_y = pill.y + 56.0;
        let t = self.start_time.elapsed().as_secs_f32();

        if self.media_info.has_session {
            draw_equalizer(
                ctx,
                body_x + 4.0,
                media_y + 20.0,
                t,
                self.media_info.is_playing,
                pal.status_ok,
            )?;
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.input_query,
                &self.media_info.title,
                Rect {
                    x: body_x + 24.0,
                    y: media_y,
                    w: body_w - 154.0,
                    h: 24.0,
                },
                pal.ink_primary,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
            let artist_txt = if self.media_info.artist.is_empty() {
                tr(lang, "media_playing")
            } else {
                &self.media_info.artist
            };
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.row_sub,
                artist_txt,
                Rect {
                    x: body_x + 24.0,
                    y: media_y + 23.0,
                    w: body_w - 154.0,
                    h: 18.0,
                },
                pal.ink_secondary,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
        } else {
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.row_title,
                tr(lang, "media_none"),
                Rect {
                    x: body_x,
                    y: media_y + 8.0,
                    w: body_w - 130.0,
                    h: 24.0,
                },
                pal.ink_secondary,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
        }

        let btn_y = media_y + 4.0;
        let btns = [
            (body_x + body_w - 114.0, MediaIcon::Prev, ActionTarget::MediaPrev),
            (
                body_x + body_w - 76.0,
                if self.media_info.is_playing {
                    MediaIcon::Pause
                } else {
                    MediaIcon::Play
                },
                ActionTarget::MediaPlayPause,
            ),
            (body_x + body_w - 38.0, MediaIcon::Next, ActionTarget::MediaNext),
        ];
        let media_enabled = self.media_info.has_session;
        let is_light = self.config.theme == ThemeId::Frost;
        for (bx, icon, target) in btns {
            let r = Rect {
                x: bx,
                y: btn_y,
                w: 32.0,
                h: 32.0,
            };
            let is_hover = media_enabled && r.contains(self.cursor_x, self.cursor_y);
            let is_press = media_enabled && self.pressed_target == Some(target);
            let bg_col = if !media_enabled {
                theme::with_alpha(pal.chip_bg, pal.chip_bg.a * 0.45)
            } else {
                theme::interactive_fill(pal, is_light, is_hover, is_press)
            };
            let btn_bg = solid_brush(ctx, bg_col)?;
            let draw_r = if is_press {
                Rect {
                    x: r.x + 1.0,
                    y: r.y + 1.0,
                    w: r.w - 2.0,
                    h: r.h - 2.0,
                }
            } else {
                r
            };
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: draw_r.d2d(),
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    &btn_bg,
                );
                if is_hover || is_press {
                    let bdr = solid_brush(ctx, theme::with_alpha(pal.chip_border, 0.72))?;
                    ctx.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: draw_r.d2d(),
                            radiusX: 8.0,
                            radiusY: 8.0,
                        },
                        &bdr,
                        0.85,
                        None,
                    );
                }
            }
            let icon_col = if !media_enabled {
                theme::with_alpha(pal.ink_secondary, 0.38)
            } else if is_press || is_hover {
                pal.accent
            } else {
                pal.ink_primary
            };
            draw_media_icon(ctx, factory, draw_r, icon, icon_col)?;
            if media_enabled {
                self.hit_zones.push((r, target));
            }
        }

        let vol_y = pill.y + 118.0;
        let mute_rect = Rect {
            x: body_x - 4.0,
            y: vol_y - 4.0,
            w: 28.0,
            h: 28.0,
        };
        draw_speaker_icon(ctx, factory, body_x + 4.0, vol_y + 10.0, self.volume.muted, pal)?;
        self.hit_zones.push((mute_rect, ActionTarget::VolMute));

        let track = Rect {
            x: body_x + 32.0,
            y: vol_y + 7.0,
            w: body_w - 94.0,
            h: 6.0,
        };
        let track_hit = Rect {
            x: track.x - 4.0,
            y: vol_y - 4.0,
            w: track.w + 8.0,
            h: 28.0,
        };
        self.vol_track_rect = Some(track);
        self.hit_zones.push((track_hit, ActionTarget::VolSlider));

        let t_bg = solid_brush(ctx, pal.chip_bg)?;
        let t_fill = solid_brush(
            ctx,
            if self.volume.muted {
                pal.ink_secondary
            } else {
                pal.accent
            },
        )?;
        unsafe {
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: track.d2d(),
                    radiusX: 3.0,
                    radiusY: 3.0,
                },
                &t_bg,
            );
            let fill_w = (track.w * self.motion.vol_fill.value).max(4.0);
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: track.x,
                        top: track.y,
                        right: track.x + fill_w,
                        bottom: track.y + track.h,
                    },
                    radiusX: 3.0,
                    radiusY: 3.0,
                },
                &t_fill,
            );
        }
        let vol_lbl = if self.volume.muted {
            tr(lang, "muted").to_string()
        } else {
            format!("{}%", (self.volume.level * 100.0).round() as u32)
        };
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.pill_secondary,
            &vol_lbl,
            Rect {
                x: track.x + track.w + 6.0,
                y: vol_y - 2.0,
                w: 56.0,
                h: 24.0,
            },
            pal.ink_primary,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        )?;

        draw_hairline(ctx, pill.x + 14.0, pill.y + 162.0, pill.x + pill.w - 14.0, pal.hairline)?;

        let s = &self.sysmon.stats;
        let bat_str = match s.battery_pct {
            Some(p) if s.ac_online => format!("{} {}% AC", tr(lang, "bat"), p),
            Some(p) => format!("{} {}%", tr(lang, "bat"), p),
            None => tr(lang, "desktop_ac").to_string(),
        };
        let sys_line = if lang == Lang::Uk {
            let alert_word = match self.alerts.snapshot.status {
                AlertStatus::Active => tr(lang, "alert_active"),
                AlertStatus::Clear => tr(lang, "alert_clear"),
                AlertStatus::Loading => tr(lang, "alert_loading"),
                AlertStatus::Error => tr(lang, "alert_error"),
            };
            format!(
                "CPU {}%   ·   RAM {:.1}/{:.0} GB ({}%)   ·   {}   ·   {}: {}",
                s.cpu_pct,
                s.ram_used_gb,
                s.ram_total_gb,
                s.ram_pct,
                bat_str,
                self.alerts.snapshot.region_short,
                alert_word
            )
        } else {
            format!(
                "CPU {}%   ·   RAM {:.1}/{:.0} GB ({}%)   ·   {}",
                s.cpu_pct, s.ram_used_gb, s.ram_total_gb, s.ram_pct, bat_str
            )
        };
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.pill_secondary,
            &sys_line,
            Rect {
                x: body_x,
                y: pill.y + 174.0,
                w: body_w,
                h: 26.0,
            },
            pal.ink_secondary,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        Ok(())
    }

    fn draw_tab_search(
        &mut self,
        ctx: &ID2D1DeviceContext,
        _factory: &ID2D1Factory,
        glass: &GlassEngine,
        pill: Rect,
        pal: &ThemePalette,
    ) -> windows::core::Result<()> {
        let lang = self.config.lang;
        let pad_x = 18.0;
        let input_rect = Rect {
            x: pill.x + pad_x,
            y: pill.y + 50.0,
            w: pill.w - pad_x * 2.0,
            h: 42.0,
        };

        draw_search_icon(
            ctx,
            pill.x + pad_x + 8.0,
            input_rect.y + input_rect.h * 0.5,
            pal.ink_secondary,
        )?;

        let text_x = pill.x + pad_x + 28.0;
        let text_rect = Rect {
            x: text_x,
            y: input_rect.y,
            w: input_rect.w - 134.0,
            h: input_rect.h,
        };

        if self.query.is_empty() {
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.input_query,
                tr(lang, "search_placeholder"),
                text_rect,
                theme::with_alpha(pal.ink_secondary, 0.72),
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
            draw_caret(ctx, text_x, input_rect.y + 10.0, self.caret_epoch, pal.accent)?;
        } else {
            let layout = make_text_layout_opts(
                &glass.dwrite,
                &glass.formats.input_query,
                &self.query,
                text_rect.w,
                text_rect.h,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                false,
            )?;
            let brush = solid_brush(ctx, pal.ink_primary)?;
            unsafe {
                ctx.DrawTextLayout(
                    D2D_POINT_2F {
                        x: text_rect.x,
                        y: text_rect.y,
                    },
                    &layout,
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
            let caret_dx = caret_x_at_end(&layout, &self.query);
            draw_caret(
                ctx,
                (text_x + caret_dx).min(text_rect.x + text_rect.w),
                input_rect.y + 10.0,
                self.caret_epoch,
                pal.accent,
            )?;
        }

        let status_label = if self.indexer.is_indexing() {
            tr(lang, "indexing").to_string()
        } else {
            format!("{} {}", self.indexer.count(), tr(lang, "items_suffix"))
        };
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.badge,
            &status_label,
            Rect {
                x: pill.x + pill.w - 114.0,
                y: input_rect.y,
                w: 96.0,
                h: input_rect.h,
            },
            pal.ink_secondary,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        )?;

        draw_hairline(ctx, pill.x + 14.0, pill.y + 96.0, pill.x + pill.w - 14.0, pal.hairline)?;

        let mut cursor_top = pill.y + 102.0;

        if let Some(ref res) = self.calc_result.clone() {
            let banner = Rect {
                x: pill.x + 12.0,
                y: cursor_top,
                w: pill.w - 24.0,
                h: 38.0,
            };
            let bg = solid_brush(ctx, pal.accent_soft)?;
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: banner.d2d(),
                        radiusX: 10.0,
                        radiusY: 10.0,
                    },
                    &bg,
                );
            }
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.input_query,
                &format!("= {}", res),
                Rect {
                    x: banner.x + 14.0,
                    y: banner.y,
                    w: banner.w - 170.0,
                    h: banner.h,
                },
                pal.accent,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.badge,
                tr(lang, "calc_copy_hint"),
                Rect {
                    x: banner.x + banner.w - 176.0,
                    y: banner.y,
                    w: 162.0,
                    h: banner.h,
                },
                pal.ink_secondary,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            )?;
            self.hit_zones.push((banner, ActionTarget::SearchCalcBanner));
            cursor_top += 46.0;
        }

        if self.search_rows.is_empty() {
            let empty_msg = if self.indexer.is_indexing() {
                tr(lang, "search_empty_indexing")
            } else {
                tr(lang, "search_empty_none")
            };
            draw_text_wrapped(
                ctx,
                &glass.dwrite,
                &glass.formats.row_sub,
                empty_msg,
                Rect {
                    x: pill.x + 20.0,
                    y: cursor_top + 4.0,
                    w: pill.w - 40.0,
                    h: 34.0,
                },
                pal.ink_secondary,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
        } else {
            let total = self.search_rows.len();
            let has_scroll = total > SEARCH_VISIBLE_ROWS;
            let row_w = if has_scroll {
                pill.w - 28.0
            } else {
                pill.w - 20.0
            };

            let tok_s = theme::style_tokens(self.config.design_style);
            let sel_rect = Rect {
                x: pill.x + 10.0,
                y: cursor_top + self.motion.sel_y.value,
                w: row_w,
                h: 39.0,
            };
            let sel_brush = solid_brush(ctx, pal.chip_bg)?;
            let sel_stroke = solid_brush(ctx, pal.chip_border)?;
            unsafe {
                let rr = D2D1_ROUNDED_RECT {
                    rect: sel_rect.d2d(),
                    radiusX: tok_s.radius_row,
                    radiusY: tok_s.radius_row,
                };
                ctx.FillRoundedRectangle(&rr, &sel_brush);
                if tok_s.tab_border {
                    ctx.DrawRoundedRectangle(&rr, &sel_stroke, 1.0, None);
                }
            }

            let visible_count = total
                .saturating_sub(self.search_scroll)
                .min(SEARCH_VISIBLE_ROWS);
            for slot in 0..visible_count {
                let real_idx = self.search_scroll + slot;
                let ry = cursor_top + slot as f32 * 43.0;
                let row_rect = Rect {
                    x: pill.x + 10.0,
                    y: ry,
                    w: row_w,
                    h: 39.0,
                };
                self.hit_zones
                    .push((row_rect, ActionTarget::SearchRow(real_idx)));
                let is_sel = real_idx == self.selected_idx;

                let (title, sub, kind) = match &self.search_rows[real_idx] {
                    SearchRow::Hit(h) => (h.name.as_str(), h.dir.as_str(), Some(h.kind)),
                    SearchRow::Command(c) => (c.cmd, tr(lang, c.desc_key), None),
                };

                draw_item_badge(ctx, row_rect.x + 16.0, row_rect.y + 19.5, kind, pal)?;

                draw_text_aligned(
                    ctx,
                    &glass.dwrite,
                    &glass.formats.row_title,
                    title,
                    Rect {
                        x: row_rect.x + 36.0,
                        y: row_rect.y + 2.0,
                        w: row_rect.w - 210.0,
                        h: 19.0,
                    },
                    if is_sel {
                        pal.ink_primary
                    } else {
                        theme::with_alpha(pal.ink_primary, 0.88)
                    },
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )?;
                draw_text_aligned(
                    ctx,
                    &glass.dwrite,
                    &glass.formats.row_sub,
                    sub,
                    Rect {
                        x: row_rect.x + 36.0,
                        y: row_rect.y + 19.0,
                        w: row_rect.w - 210.0,
                        h: 16.0,
                    },
                    pal.ink_secondary,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )?;

                if is_sel {
                    let hint = match kind {
                        Some(_) => tr(lang, "hint_open_folder"),
                        None => tr(lang, "hint_run"),
                    };
                    draw_text_aligned(
                        ctx,
                        &glass.dwrite,
                        &glass.formats.badge,
                        hint,
                        Rect {
                            x: row_rect.x + row_rect.w - 186.0,
                            y: row_rect.y,
                            w: 176.0,
                            h: row_rect.h,
                        },
                        pal.accent,
                        DWRITE_TEXT_ALIGNMENT_TRAILING,
                    )?;
                }
            }

            if has_scroll {
                let track_h = SEARCH_VISIBLE_ROWS as f32 * 43.0 - 4.0;
                draw_scrollbar(
                    ctx,
                    pill.x + pill.w - 12.0,
                    cursor_top,
                    track_h,
                    total,
                    SEARCH_VISIBLE_ROWS,
                    self.search_scroll,
                    pal,
                )?;
            }
        }

        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.badge,
            tr(lang, "search_footer"),
            Rect {
                x: pill.x + 18.0,
                y: pill.y + pill.h - 24.0,
                w: pill.w - 36.0,
                h: 18.0,
            },
            theme::with_alpha(pal.ink_secondary, 0.76),
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        Ok(())
    }

    fn draw_tab_system(
        &mut self,
        ctx: &ID2D1DeviceContext,
        glass: &GlassEngine,
        pill: Rect,
        pal: &ThemePalette,
    ) -> windows::core::Result<()> {
        let lang = self.config.lang;
        let x = pill.x + 20.0;
        let w = pill.w - 40.0;
        let s = &self.sysmon.stats;

        let mut y = pill.y + 54.0;

        // CPU block
        let cpu_meta = format!("{} {}  ·  {}%", s.cpu_threads, tr(lang, "sys_threads"), s.cpu_pct);
        draw_sys_row(
            ctx,
            glass,
            pal,
            x,
            y,
            w,
            "CPU",
            &s.cpu_name,
            &cpu_meta,
            s.cpu_pct as f32 / 100.0,
            pal.accent,
        )?;
        y += 56.0;

        // GPU 1 & GPU 2 blocks
        if s.gpus.is_empty() {
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.row_sub,
                tr(lang, "sys_no_gpu"),
                Rect { x, y, w, h: 24.0 },
                pal.ink_secondary,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
            y += 112.0;
        } else {
            for idx in 0..2 {
                let tag = if idx == 0 { "GPU 1" } else { "GPU 2" };
                if let Some(gpu) = s.gpus.get(idx) {
                    let meta = if gpu.vram_total_mb > 0 {
                        format!(
                            "{} {} / {} MB ({}%)",
                            tr(lang, "sys_vram"),
                            gpu.vram_used_mb,
                            gpu.vram_total_mb,
                            gpu.vram_pct
                        )
                    } else {
                        format!("{} {} MB", tr(lang, "sys_vram"), gpu.vram_used_mb)
                    };
                    draw_sys_row(
                        ctx,
                        glass,
                        pal,
                        x,
                        y,
                        w,
                        tag,
                        &gpu.name,
                        &meta,
                        gpu.vram_pct as f32 / 100.0,
                        if idx == 0 { pal.status_ok } else { pal.accent },
                    )?;
                } else {
                    draw_sys_row(
                        ctx,
                        glass,
                        pal,
                        x,
                        y,
                        w,
                        tag,
                        "-",
                        "",
                        0.0,
                        pal.ink_secondary,
                    )?;
                }
                y += 56.0;
            }
        }

        // RAM block
        let ram_model = format!("{:.1} / {:.0} GB", s.ram_used_gb, s.ram_total_gb);
        let ram_meta = format!("{}%", s.ram_pct);
        draw_sys_row(
            ctx,
            glass,
            pal,
            x,
            y,
            w,
            "RAM",
            &ram_model,
            &ram_meta,
            s.ram_pct as f32 / 100.0,
            pal.status_warn,
        )?;
        Ok(())
    }

    fn draw_tab_time(
        &mut self,
        ctx: &ID2D1DeviceContext,
        glass: &GlassEngine,
        pill: Rect,
        pal: &ThemePalette,
    ) -> windows::core::Result<()> {
        let lang = self.config.lang;
        let sub_tabs = [
            (tr(lang, "time_timer"), TimeSubTab::Timer),
            (tr(lang, "time_stopwatch"), TimeSubTab::Stopwatch),
            (tr(lang, "time_zones"), TimeSubTab::WorldClock),
        ];
        let x0 = pill.x + 20.0;
        let sub_y = pill.y + 52.0;
        let chip_bg = solid_brush(ctx, pal.chip_bg)?;
        let active_bg = solid_brush(ctx, pal.accent_soft)?;

        for (i, (lbl, st)) in sub_tabs.iter().enumerate() {
            let r = Rect {
                x: x0 + i as f32 * 130.0,
                y: sub_y,
                w: 122.0,
                h: 26.0,
            };
            let act = self.time_sub == *st;
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r.d2d(),
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    if act { &active_bg } else { &chip_bg },
                );
            }
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_secondary,
                lbl,
                r,
                if act { pal.accent } else { pal.ink_secondary },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            self.hit_zones.push((r, ActionTarget::TimeSub(*st)));
        }

        match self.time_sub {
            TimeSubTab::Timer => self.draw_time_timer(ctx, glass, pill, pal),
            TimeSubTab::Stopwatch => self.draw_time_stopwatch(ctx, glass, pill, pal),
            TimeSubTab::WorldClock => self.draw_time_zones(ctx, glass, pill, pal),
        }
    }

    fn draw_time_timer(
        &mut self,
        ctx: &ID2D1DeviceContext,
        glass: &GlassEngine,
        pill: Rect,
        pal: &ThemePalette,
    ) -> windows::core::Result<()> {
        let lang = self.config.lang;
        let phase_col = match self.timer.phase {
            TimerPhase::Running => pal.status_ok,
            TimerPhase::Paused => pal.status_warn,
            TimerPhase::Finished => pal.accent,
            TimerPhase::Idle => pal.ink_primary,
        };
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.timer_big,
            &self.timer.formatted(),
            Rect {
                x: pill.x + 24.0,
                y: pill.y + 88.0,
                w: 180.0,
                h: 48.0,
            },
            phase_col,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;

        let primary_lbl = match self.timer.phase {
            TimerPhase::Running => tr(lang, "pause"),
            TimerPhase::Paused => tr(lang, "resume"),
            TimerPhase::Idle | TimerPhase::Finished => tr(lang, "start"),
        };
        let start_btn = Rect {
            x: pill.x + pill.w - 196.0,
            y: pill.y + 96.0,
            w: 88.0,
            h: 32.0,
        };
        let reset_btn = Rect {
            x: pill.x + pill.w - 100.0,
            y: pill.y + 96.0,
            w: 76.0,
            h: 32.0,
        };
        let accent_bg = solid_brush(ctx, pal.accent_soft)?;
        let subtle_bg = solid_brush(ctx, pal.chip_bg)?;
        unsafe {
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: start_btn.d2d(),
                    radiusX: 8.0,
                    radiusY: 8.0,
                },
                &accent_bg,
            );
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: reset_btn.d2d(),
                    radiusX: 8.0,
                    radiusY: 8.0,
                },
                &subtle_bg,
            );
        }
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.pill_primary,
            primary_lbl,
            start_btn,
            pal.accent,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.pill_primary,
            tr(lang, "reset"),
            reset_btn,
            pal.ink_primary,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        self.hit_zones.push((start_btn, ActionTarget::TimerToggle));
        self.hit_zones.push((reset_btn, ActionTarget::TimerReset));

        let bar_bg = solid_brush(ctx, pal.chip_bg)?;
        let bar_fill = solid_brush(ctx, phase_col)?;
        let bar = Rect {
            x: pill.x + 24.0,
            y: pill.y + 148.0,
            w: pill.w - 48.0,
            h: 5.0,
        };
        unsafe {
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: bar.d2d(),
                    radiusX: 2.5,
                    radiusY: 2.5,
                },
                &bar_bg,
            );
            let fw = bar.w * self.timer.progress();
            if fw > 1.0 {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: bar.x,
                            top: bar.y,
                            right: bar.x + fw,
                            bottom: bar.y + bar.h,
                        },
                        radiusX: 2.5,
                        radiusY: 2.5,
                    },
                    &bar_fill,
                );
            }
        }

        for (i, mins) in [5u32, 15, 25, 45].iter().enumerate() {
            let chip = Rect {
                x: pill.x + 24.0 + i as f32 * 80.0,
                y: pill.y + 174.0,
                w: 70.0,
                h: 32.0,
            };
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: chip.d2d(),
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    &subtle_bg,
                );
            }
            let suffix = if lang == Lang::En { "m" } else { "м" };
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_secondary,
                &format!("{}{}", mins, suffix),
                chip,
                pal.ink_primary,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            self.hit_zones.push((chip, ActionTarget::TimerPreset(*mins)));
        }
        Ok(())
    }

    fn draw_time_stopwatch(
        &mut self,
        ctx: &ID2D1DeviceContext,
        glass: &GlassEngine,
        pill: Rect,
        pal: &ThemePalette,
    ) -> windows::core::Result<()> {
        let lang = self.config.lang;
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.timer_big,
            &self.stopwatch.formatted(),
            Rect {
                x: pill.x + 24.0,
                y: pill.y + 88.0,
                w: 240.0,
                h: 48.0,
            },
            if self.stopwatch.running {
                pal.status_ok
            } else {
                pal.ink_primary
            },
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;

        let accent_bg = solid_brush(ctx, pal.accent_soft)?;
        let subtle_bg = solid_brush(ctx, pal.chip_bg)?;
        let btn_toggle = Rect {
            x: pill.x + pill.w - 278.0,
            y: pill.y + 96.0,
            w: 84.0,
            h: 32.0,
        };
        let btn_lap = Rect {
            x: pill.x + pill.w - 186.0,
            y: pill.y + 96.0,
            w: 76.0,
            h: 32.0,
        };
        let btn_reset = Rect {
            x: pill.x + pill.w - 102.0,
            y: pill.y + 96.0,
            w: 78.0,
            h: 32.0,
        };

        unsafe {
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: btn_toggle.d2d(),
                    radiusX: 8.0,
                    radiusY: 8.0,
                },
                &accent_bg,
            );
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: btn_lap.d2d(),
                    radiusX: 8.0,
                    radiusY: 8.0,
                },
                &subtle_bg,
            );
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: btn_reset.d2d(),
                    radiusX: 8.0,
                    radiusY: 8.0,
                },
                &subtle_bg,
            );
        }
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.pill_primary,
            if self.stopwatch.running {
                tr(lang, "pause")
            } else {
                tr(lang, "start")
            },
            btn_toggle,
            pal.accent,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.pill_primary,
            tr(lang, "lap"),
            btn_lap,
            pal.ink_primary,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.pill_primary,
            tr(lang, "reset"),
            btn_reset,
            pal.ink_primary,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        self.hit_zones.push((btn_toggle, ActionTarget::StopwatchToggle));
        self.hit_zones.push((btn_lap, ActionTarget::StopwatchLap));
        self.hit_zones.push((btn_reset, ActionTarget::StopwatchReset));

        draw_hairline(ctx, pill.x + 20.0, pill.y + 146.0, pill.x + pill.w - 20.0, pal.hairline)?;

        for (i, lap_sec) in self.stopwatch.laps.iter().take(3).enumerate() {
            let ly = pill.y + 154.0 + i as f32 * 24.0;
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.row_sub,
                &format!("{} #{}", tr(lang, "lap"), self.stopwatch.laps.len() - i),
                Rect {
                    x: pill.x + 24.0,
                    y: ly,
                    w: 160.0,
                    h: 22.0,
                },
                pal.ink_secondary,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_primary,
                &format_elapsed(*lap_sec),
                Rect {
                    x: pill.x + pill.w - 160.0,
                    y: ly,
                    w: 136.0,
                    h: 22.0,
                },
                pal.ink_primary,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            )?;
        }
        Ok(())
    }

    fn draw_time_zones(
        &mut self,
        ctx: &ID2D1DeviceContext,
        glass: &GlassEngine,
        pill: Rect,
        pal: &ThemePalette,
    ) -> windows::core::Result<()> {
        let lang = self.config.lang;
        let x0 = pill.x + 20.0;
        let w = pill.w - 40.0;
        let chip_bg = solid_brush(ctx, pal.chip_bg)?;
        let accent_bg = solid_brush(ctx, pal.accent_soft)?;

        // Local clock row
        let local_r = Rect {
            x: x0,
            y: pill.y + 88.0,
            w,
            h: 28.0,
        };
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.row_title,
            tr(lang, "local_time"),
            Rect {
                x: local_r.x,
                y: local_r.y,
                w: 220.0,
                h: 28.0,
            },
            pal.ink_secondary,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.input_query,
            &local_clock_string(),
            Rect {
                x: local_r.x + w - 110.0,
                y: local_r.y,
                w: 110.0,
                h: 28.0,
            },
            pal.accent,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
        )?;

        // Extra configured zones (up to 3)
        let zone_count = self.config.extra_timezones.len().min(3);
        for i in 0..zone_count {
            let z = &self.config.extra_timezones[i];
            let zy = pill.y + 120.0 + i as f32 * 30.0;
            let row = Rect {
                x: x0,
                y: zy,
                w,
                h: 26.0,
            };
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: row.d2d(),
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    &chip_bg,
                );
            }
            let (t_str, utc_str) = format_utc_offset_time(z.offset_minutes);
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_primary,
                &format!("{}  ({})", z.label, utc_str),
                Rect {
                    x: row.x + 10.0,
                    y: row.y,
                    w: row.w - 130.0,
                    h: row.h,
                },
                pal.ink_primary,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_primary,
                &t_str,
                Rect {
                    x: row.x + row.w - 116.0,
                    y: row.y,
                    w: 76.0,
                    h: row.h,
                },
                pal.ink_primary,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            )?;
            let rm_r = Rect {
                x: row.x + row.w - 30.0,
                y: row.y,
                w: 26.0,
                h: row.h,
            };
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_secondary,
                "×",
                rm_r,
                pal.ink_secondary,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            self.hit_zones.push((rm_r, ActionTarget::ZoneRemove(i)));
        }

        // Quick city presets + custom UTC offset control
        let py = pill.y + 218.0;
        for (idx, (city, off)) in ZONE_PRESETS.iter().take(4).enumerate() {
            let chip = Rect {
                x: x0 + idx as f32 * 86.0,
                y: py,
                w: 80.0,
                h: 24.0,
            };
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: chip.d2d(),
                        radiusX: 7.0,
                        radiusY: 7.0,
                    },
                    &chip_bg,
                );
            }
            let sign = if *off >= 0 { "+" } else { "" };
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.badge,
                &format!("{} {}{}", city, sign, off / 60),
                chip,
                pal.ink_secondary,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            self.hit_zones.push((chip, ActionTarget::ZoneAddPreset(idx)));
        }

        // Custom UTC+/-h adder on right of preset row
        let dec_r = Rect {
            x: x0 + 362.0,
            y: py,
            w: 26.0,
            h: 24.0,
        };
        let lbl_r = Rect {
            x: x0 + 390.0,
            y: py,
            w: 62.0,
            h: 24.0,
        };
        let inc_r = Rect {
            x: x0 + 454.0,
            y: py,
            w: 26.0,
            h: 24.0,
        };
        let add_r = Rect {
            x: x0 + 486.0,
            y: py,
            w: 78.0,
            h: 24.0,
        };
        for r in [dec_r, inc_r] {
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r.d2d(),
                        radiusX: 7.0,
                        radiusY: 7.0,
                    },
                    &chip_bg,
                );
            }
        }
        unsafe {
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: add_r.d2d(),
                    radiusX: 7.0,
                    radiusY: 7.0,
                },
                &accent_bg,
            );
        }
        let custom_lbl = if self.custom_tz_hours >= 0 {
            format!("UTC+{}", self.custom_tz_hours)
        } else {
            format!("UTC{}", self.custom_tz_hours)
        };
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.pill_secondary,
            "-",
            dec_r,
            pal.ink_primary,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.badge,
            &custom_lbl,
            lbl_r,
            pal.ink_primary,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.pill_secondary,
            "+",
            inc_r,
            pal.ink_primary,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.badge,
            if lang == Lang::En { "+ Add" } else { "+ Пояс" },
            add_r,
            pal.accent,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        self.hit_zones.push((dec_r, ActionTarget::ZoneCustomDec));
        self.hit_zones.push((inc_r, ActionTarget::ZoneCustomInc));
        self.hit_zones.push((add_r, ActionTarget::ZoneCustomAdd));

        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.badge,
            tr(lang, "add_zone"),
            Rect {
                x: x0,
                y: py + 28.0,
                w: 180.0,
                h: 18.0,
            },
            theme::with_alpha(pal.ink_secondary, 0.72),
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        Ok(())
    }

    fn draw_tab_clipboard(
        &mut self,
        ctx: &ID2D1DeviceContext,
        glass: &GlassEngine,
        pill: Rect,
        pal: &ThemePalette,
    ) -> windows::core::Result<()> {
        let lang = self.config.lang;
        let pad_x = 16.0;
        let clear_w = 82.0;
        let filter_rect = Rect {
            x: pill.x + pad_x,
            y: pill.y + 52.0,
            w: pill.w - pad_x * 2.0 - clear_w - 8.0,
            h: 32.0,
        };
        let clear_rect = Rect {
            x: filter_rect.x + filter_rect.w + 8.0,
            y: filter_rect.y,
            w: clear_w,
            h: 32.0,
        };

        let box_bg = solid_brush(
            ctx,
            if self.clip_search_focused {
                pal.accent_soft
            } else {
                pal.chip_bg
            },
        )?;
        let box_border = solid_brush(
            ctx,
            if self.clip_search_focused {
                pal.accent
            } else {
                pal.chip_border
            },
        )?;
        unsafe {
            let rr = D2D1_ROUNDED_RECT {
                rect: filter_rect.d2d(),
                radiusX: 8.0,
                radiusY: 8.0,
            };
            ctx.FillRoundedRectangle(&rr, &box_bg);
            ctx.DrawRoundedRectangle(&rr, &box_border, 1.0, None);
        }

        draw_search_icon(
            ctx,
            filter_rect.x + 12.0,
            filter_rect.y + filter_rect.h * 0.5,
            pal.ink_secondary,
        )?;
        let text_x = filter_rect.x + 28.0;
        let text_w = filter_rect.w - 58.0;
        if self.clip_query.is_empty() {
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.row_sub,
                tr(lang, "clip_search_placeholder"),
                Rect {
                    x: text_x,
                    y: filter_rect.y,
                    w: text_w,
                    h: filter_rect.h,
                },
                theme::with_alpha(pal.ink_secondary, 0.78),
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
            if self.clip_search_focused {
                draw_caret(ctx, text_x, filter_rect.y + 7.0, self.caret_epoch, pal.accent)?;
            }
        } else {
            let layout = make_text_layout_opts(
                &glass.dwrite,
                &glass.formats.row_sub,
                &self.clip_query,
                text_w,
                filter_rect.h,
                DWRITE_TEXT_ALIGNMENT_LEADING,
                false,
            )?;
            let brush = solid_brush(ctx, pal.ink_primary)?;
            unsafe {
                ctx.DrawTextLayout(
                    D2D_POINT_2F {
                        x: text_x,
                        y: filter_rect.y,
                    },
                    &layout,
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
            if self.clip_search_focused {
                let caret_dx = caret_x_at_end(&layout, &self.clip_query);
                draw_caret(
                    ctx,
                    (text_x + caret_dx).min(text_x + text_w),
                    filter_rect.y + 7.0,
                    self.caret_epoch,
                    pal.accent,
                )?;
            }
            let x_rect = Rect {
                x: filter_rect.x + filter_rect.w - 26.0,
                y: filter_rect.y + 4.0,
                w: 24.0,
                h: 24.0,
            };
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.row_sub,
                "×",
                x_rect,
                pal.ink_secondary,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            self.hit_zones.push((x_rect, ActionTarget::ClipSearchClear));
        }
        self.hit_zones
            .push((filter_rect, ActionTarget::ClipSearchBox));

        let clear_bg = solid_brush(ctx, pal.chip_bg)?;
        let clear_enabled = !self.clipboard.items.is_empty();
        unsafe {
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: clear_rect.d2d(),
                    radiusX: 8.0,
                    radiusY: 8.0,
                },
                &clear_bg,
            );
        }
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.badge,
            tr(lang, "clip_clear"),
            clear_rect,
            if clear_enabled {
                pal.ink_primary
            } else {
                theme::with_alpha(pal.ink_secondary, 0.5)
            },
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        if clear_enabled {
            self.hit_zones.push((clear_rect, ActionTarget::ClipClear));
        }

        if self.clipboard.items.is_empty() {
            draw_text_wrapped(
                ctx,
                &glass.dwrite,
                &glass.formats.row_sub,
                tr(lang, "clip_empty"),
                Rect {
                    x: pill.x + 24.0,
                    y: pill.y + 122.0,
                    w: pill.w - 48.0,
                    h: 48.0,
                },
                pal.ink_secondary,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            return Ok(());
        }

        let filtered = self.clipboard.filtered_indices(&self.clip_query);
        if filtered.is_empty() {
            draw_text_wrapped(
                ctx,
                &glass.dwrite,
                &glass.formats.row_sub,
                tr(lang, "clip_no_matches"),
                Rect {
                    x: pill.x + 24.0,
                    y: pill.y + 122.0,
                    w: pill.w - 48.0,
                    h: 48.0,
                },
                pal.ink_secondary,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            return Ok(());
        }

        let max_scroll = filtered.len().saturating_sub(CLIP_VISIBLE_ROWS);
        if self.clip_scroll > max_scroll {
            self.clip_scroll = max_scroll;
        }
        let has_scroll = filtered.len() > CLIP_VISIBLE_ROWS;
        let row_w = if has_scroll {
            pill.w - 40.0
        } else {
            pill.w - 32.0
        };
        let list_top = pill.y + 96.0;
        let row_bg = solid_brush(ctx, pal.chip_bg)?;
        let pin_border = solid_brush(ctx, theme::with_alpha(pal.accent, 0.55))?;
        let visible_count = filtered
            .len()
            .saturating_sub(self.clip_scroll)
            .min(CLIP_VISIBLE_ROWS);

        let tok_c = theme::style_tokens(self.config.design_style);
        for slot in 0..visible_count {
            let real_idx = filtered[self.clip_scroll + slot];
            let item = &self.clipboard.items[real_idx];
            let r = Rect {
                x: pill.x + 16.0,
                y: list_top + slot as f32 * 44.0,
                w: row_w,
                h: 37.0,
            };
            unsafe {
                let rr = D2D1_ROUNDED_RECT {
                    rect: r.d2d(),
                    radiusX: tok_c.radius_row,
                    radiusY: tok_c.radius_row,
                };
                ctx.FillRoundedRectangle(&rr, &row_bg);
                if item.pinned {
                    ctx.DrawRoundedRectangle(&rr, &pin_border, 1.0, None);
                }
            }

            let pin_r = Rect {
                x: r.x + 4.0,
                y: r.y + 4.0,
                w: 28.0,
                h: 29.0,
            };
            let pin_col = if item.pinned {
                pal.accent
            } else {
                theme::with_alpha(pal.ink_secondary, 0.65)
            };
            draw_pin_dot(ctx, pin_r.x + 14.0, pin_r.y + 14.5, item.pinned, pin_col)?;
            self.hit_zones.push((pin_r, ActionTarget::ClipPin(real_idx)));

            let del_r = Rect {
                x: r.x + r.w - 30.0,
                y: r.y + 4.0,
                w: 26.0,
                h: 29.0,
            };
            let row_hover = r.contains(self.cursor_x, self.cursor_y);
            let del_col = if del_r.contains(self.cursor_x, self.cursor_y) {
                pal.status_warn
            } else if row_hover {
                pal.ink_secondary
            } else {
                theme::with_alpha(pal.ink_secondary, 0.45)
            };

            let single_line = item.text.replace(['\r', '\n', '\t'], " ");
            let copy_r = Rect {
                x: r.x + 34.0,
                y: r.y,
                w: r.w - 66.0,
                h: r.h,
            };
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.row_title,
                &single_line,
                Rect {
                    x: copy_r.x,
                    y: copy_r.y,
                    w: copy_r.w - 52.0,
                    h: copy_r.h,
                },
                pal.ink_primary,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.badge,
                tr(lang, "copy"),
                Rect {
                    x: copy_r.x + copy_r.w - 54.0,
                    y: copy_r.y,
                    w: 50.0,
                    h: copy_r.h,
                },
                if row_hover {
                    pal.accent
                } else {
                    theme::with_alpha(pal.accent, 0.72)
                },
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            )?;
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.row_title,
                "×",
                del_r,
                del_col,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            self.hit_zones.push((copy_r, ActionTarget::ClipRow(real_idx)));
            self.hit_zones
                .push((del_r, ActionTarget::ClipDelete(real_idx)));
        }

        if has_scroll {
            let track_h = CLIP_VISIBLE_ROWS as f32 * 44.0 - 7.0;
            draw_scrollbar(
                ctx,
                pill.x + pill.w - 16.0,
                list_top,
                track_h,
                filtered.len(),
                CLIP_VISIBLE_ROWS,
                self.clip_scroll,
                pal,
            )?;
        }
        Ok(())
    }

    fn draw_tab_settings(
        &mut self,
        ctx: &ID2D1DeviceContext,
        glass: &GlassEngine,
        pill: Rect,
        pal: &ThemePalette,
    ) -> windows::core::Result<()> {
        let lang = self.config.lang;
        let x0 = pill.x + 20.0;
        let chip_bg = solid_brush(ctx, pal.chip_bg)?;
        let active_bg = solid_brush(ctx, pal.accent_soft)?;

        // Row 1: Language selector
        let r1_y = pill.y + 54.0;
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.pill_secondary,
            tr(lang, "set_lang"),
            Rect {
                x: x0,
                y: r1_y,
                w: 110.0,
                h: 28.0,
            },
            pal.ink_secondary,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        for (i, l) in [Lang::Ru, Lang::En, Lang::Uk].iter().enumerate() {
            let r = Rect {
                x: x0 + 116.0 + i as f32 * 102.0,
                y: r1_y,
                w: 94.0,
                h: 28.0,
            };
            let act = self.config.lang == *l;
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r.d2d(),
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    if act { &active_bg } else { &chip_bg },
                );
            }
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_secondary,
                l.label(),
                r,
                if act { pal.accent } else { pal.ink_primary },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            self.hit_zones.push((r, ActionTarget::SetLang(*l)));
        }

        // Row 1b (Ukrainian only): Live-searchable raion & oblast picker
        let extra_y = if lang == Lang::Uk {
            let ry = pill.y + 92.0;
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_secondary,
                tr(lang, "set_alert_city"),
                Rect {
                    x: x0,
                    y: ry,
                    w: 110.0,
                    h: 30.0,
                },
                pal.ink_secondary,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;

            let box_r = Rect {
                x: x0 + 116.0,
                y: ry,
                w: pill.w - 156.0,
                h: 30.0,
            };

            if self.alert_search_focused {
                let focus_stroke = solid_brush(ctx, pal.accent)?;
                unsafe {
                    let rr = D2D1_ROUNDED_RECT {
                        rect: box_r.d2d(),
                        radiusX: 9.0,
                        radiusY: 9.0,
                    };
                    ctx.FillRoundedRectangle(&rr, &chip_bg);
                    ctx.DrawRoundedRectangle(&rr, &focus_stroke, 1.25, None);
                }
                draw_search_icon(ctx, box_r.x + 14.0, box_r.y + 15.0, pal.accent)?;

                let txt_r = Rect {
                    x: box_r.x + 28.0,
                    y: box_r.y,
                    w: box_r.w - 60.0,
                    h: box_r.h,
                };
                if self.alert_query.is_empty() {
                    draw_text_aligned(
                        ctx,
                        &glass.dwrite,
                        &glass.formats.pill_secondary,
                        tr(lang, "alert_search_placeholder"),
                        txt_r,
                        theme::with_alpha(pal.ink_secondary, 0.72),
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                    )?;
                    draw_caret(ctx, txt_r.x, box_r.y + 7.0, self.caret_epoch, pal.accent)?;
                } else {
                    let layout = make_text_layout_opts(
                        &glass.dwrite,
                        &glass.formats.pill_secondary,
                        &self.alert_query,
                        txt_r.w,
                        txt_r.h,
                        DWRITE_TEXT_ALIGNMENT_LEADING,
                        false,
                    )?;
                    let txt_brush = solid_brush(ctx, pal.ink_primary)?;
                    unsafe {
                        ctx.DrawTextLayout(
                            D2D_POINT_2F {
                                x: txt_r.x,
                                y: txt_r.y,
                            },
                            &layout,
                            &txt_brush,
                            D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        );
                    }
                    let dx = caret_x_at_end(&layout, &self.alert_query);
                    draw_caret(
                        ctx,
                        (txt_r.x + dx).min(txt_r.x + txt_r.w),
                        box_r.y + 7.0,
                        self.caret_epoch,
                        pal.accent,
                    )?;
                }

                let clr_r = Rect {
                    x: box_r.x + box_r.w - 28.0,
                    y: box_r.y,
                    w: 28.0,
                    h: box_r.h,
                };
                draw_text_aligned(
                    ctx,
                    &glass.dwrite,
                    &glass.formats.pill_primary,
                    "×",
                    clr_r,
                    pal.ink_secondary,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                )?;
                self.hit_zones.push((clr_r, ActionTarget::AlertSearchClear));

                draw_hairline(
                    ctx,
                    pill.x + 14.0,
                    pill.y + 128.0,
                    pill.x + pill.w - 14.0,
                    pal.hairline,
                )?;

                let list_y = pill.y + 132.0;
                if self.alert_search_rows.is_empty() {
                    draw_text_aligned(
                        ctx,
                        &glass.dwrite,
                        &glass.formats.row_sub,
                        tr(lang, "alert_no_match"),
                        Rect {
                            x: x0,
                            y: list_y + 24.0,
                            w: pill.w - 40.0,
                            h: 30.0,
                        },
                        pal.ink_secondary,
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                    )?;
                } else {
                    let row_w = pill.w - 40.0;
                    for (i, hit) in self.alert_search_rows.iter().take(5).enumerate() {
                        let rr_rect = Rect {
                            x: x0,
                            y: list_y + i as f32 * 38.0,
                            w: row_w,
                            h: 34.0,
                        };
                        let is_sel = i == self.alert_selected_idx;
                        unsafe {
                            ctx.FillRoundedRectangle(
                                &D2D1_ROUNDED_RECT {
                                    rect: rr_rect.d2d(),
                                    radiusX: 9.0,
                                    radiusY: 9.0,
                                },
                                if is_sel { &active_bg } else { &chip_bg },
                            );
                        }
                        let (dot_col, st_key, st_col) = match hit.alert {
                            Some(true) => (
                                theme::c(0.95, 0.30, 0.30, 1.0),
                                "alert_active",
                                theme::c(0.98, 0.58, 0.58, 1.0),
                            ),
                            Some(false) => (
                                theme::c(0.24, 0.82, 0.52, 1.0),
                                "alert_clear",
                                pal.ink_secondary,
                            ),
                            None => (pal.ink_secondary, "alert_loading", pal.ink_secondary),
                        };
                        let dot_brush = solid_brush(ctx, dot_col)?;
                        unsafe {
                            ctx.FillEllipse(
                                &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                                    point: D2D_POINT_2F {
                                        x: rr_rect.x + 14.0,
                                        y: rr_rect.y + 17.0,
                                    },
                                    radiusX: 3.4,
                                    radiusY: 3.4,
                                },
                                &dot_brush,
                            );
                        }
                        draw_text_aligned(
                            ctx,
                            &glass.dwrite,
                            &glass.formats.pill_secondary,
                            &hit.location.name,
                            Rect {
                                x: rr_rect.x + 26.0,
                                y: rr_rect.y,
                                w: 280.0,
                                h: rr_rect.h,
                            },
                            if is_sel { pal.accent } else { pal.ink_primary },
                            DWRITE_TEXT_ALIGNMENT_LEADING,
                        )?;
                        let scope_lbl = if hit.location.oblast.is_empty() {
                            tr(lang, "alert_type_oblast").to_string()
                        } else {
                            hit.location.oblast.replace(" область", " обл.")
                        };
                        let right_lbl = format!("{} · {}", scope_lbl, tr(lang, st_key));
                        draw_text_aligned(
                            ctx,
                            &glass.dwrite,
                            &glass.formats.badge,
                            &right_lbl,
                            Rect {
                                x: rr_rect.x + 308.0,
                                y: rr_rect.y,
                                w: rr_rect.w - 320.0,
                                h: rr_rect.h,
                            },
                            st_col,
                            DWRITE_TEXT_ALIGNMENT_TRAILING,
                        )?;
                        self.hit_zones.push((rr_rect, ActionTarget::AlertPickRow(i)));
                    }
                }

                draw_text_aligned(
                    ctx,
                    &glass.dwrite,
                    &glass.formats.badge,
                    tr(lang, "alert_search_hint"),
                    Rect {
                        x: pill.x + 18.0,
                        y: pill.y + pill.h - 24.0,
                        w: pill.w - 36.0,
                        h: 18.0,
                    },
                    theme::with_alpha(pal.ink_secondary, 0.8),
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                )?;
                return Ok(());
            }

            if self.alert_history_open {
                let hist_r = Rect {
                    x: box_r.x,
                    y: box_r.y + 36.0,
                    w: box_r.w,
                    h: (pill.y + pill.h - box_r.y - 68.0).max(110.0),
                };
                let hist_bg = solid_brush(ctx, pal.chip_bg)?;
                let hist_border = solid_brush(ctx, pal.chip_border)?;
                unsafe {
                    ctx.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: hist_r.d2d(),
                            radiusX: 10.0,
                            radiusY: 10.0,
                        },
                        &hist_bg,
                    );
                    ctx.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: hist_r.d2d(),
                            radiusX: 10.0,
                            radiusY: 10.0,
                        },
                        &hist_border,
                        0.85,
                        None,
                    );
                }
                let entries = &self.alerts.snapshot.today_history;
                let now_min = local_minutes_now();
                let hdr_txt = format!(
                    "{} · {} ({})",
                    tr(lang, "alert_history_title"),
                    self.alerts.snapshot.region_short,
                    entries.len()
                );
                draw_text_aligned(
                    ctx,
                    &glass.dwrite,
                    &glass.formats.badge,
                    &hdr_txt,
                    Rect {
                        x: hist_r.x + 12.0,
                        y: hist_r.y + 6.0,
                        w: hist_r.w - 24.0,
                        h: 18.0,
                    },
                    pal.ink_secondary,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )?;
                if entries.is_empty() {
                    let ac_clear = alert_palette(self.config.theme, AlertStatus::Clear, pal);
                    draw_alert_shield_icon(
                        ctx,
                        &unsafe { ctx.GetFactory()? },
                        hist_r.x + hist_r.w * 0.5 - 80.0,
                        hist_r.y + hist_r.h * 0.5 + 8.0,
                        ac_clear.dot,
                    )?;
                    draw_text_aligned(
                        ctx,
                        &glass.dwrite,
                        &glass.formats.pill_secondary,
                        tr(lang, "alert_history_empty"),
                        Rect {
                            x: hist_r.x + 12.0,
                            y: hist_r.y + 26.0,
                            w: hist_r.w - 24.0,
                            h: hist_r.h - 32.0,
                        },
                        pal.ink_secondary,
                        DWRITE_TEXT_ALIGNMENT_CENTER,
                    )?;
                } else {
                    let ac_act = alert_palette(self.config.theme, AlertStatus::Active, pal);
                    let row_h = 26.0f32;
                    let max_rows = ((hist_r.h - 30.0) / row_h).floor().max(1.0) as usize;
                    for (i, entry) in entries.iter().take(max_rows).enumerate() {
                        let rr_rect = Rect {
                            x: hist_r.x + 6.0,
                            y: hist_r.y + 26.0 + i as f32 * row_h,
                            w: hist_r.w - 12.0,
                            h: row_h - 2.0,
                        };
                        if entry.is_ongoing() {
                            let row_bg = solid_brush(ctx, ac_act.bg)?;
                            unsafe {
                                ctx.FillRoundedRectangle(
                                    &D2D1_ROUNDED_RECT {
                                        rect: rr_rect.d2d(),
                                        radiusX: 6.0,
                                        radiusY: 6.0,
                                    },
                                    &row_bg,
                                );
                            }
                            draw_alert_radar_dot(
                                ctx,
                                rr_rect.x + 10.0,
                                rr_rect.y + rr_rect.h * 0.5,
                                self.start_time.elapsed().as_secs_f32(),
                                ac_act.dot,
                            )?;
                        } else {
                            let dot_b = solid_brush(ctx, theme::with_alpha(ac_act.dot, 0.72))?;
                            unsafe {
                                ctx.FillEllipse(
                                    &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                                        point: D2D_POINT_2F {
                                            x: rr_rect.x + 10.0,
                                            y: rr_rect.y + rr_rect.h * 0.5,
                                        },
                                        radiusX: 3.0,
                                        radiusY: 3.0,
                                    },
                                    &dot_b,
                                );
                            }
                        }
                        let end_txt = entry
                            .end_hm
                            .as_deref()
                            .unwrap_or_else(|| tr(lang, "alert_now"));
                        let range_txt = format!("{} - {}", entry.start_hm, end_txt);
                        draw_text_aligned(
                            ctx,
                            &glass.dwrite,
                            &glass.formats.pill_secondary,
                            &range_txt,
                            Rect {
                                x: rr_rect.x + 22.0,
                                y: rr_rect.y,
                                w: rr_rect.w - 110.0,
                                h: rr_rect.h,
                            },
                            if entry.is_ongoing() {
                                ac_act.text
                            } else {
                                pal.ink_primary
                            },
                            DWRITE_TEXT_ALIGNMENT_LEADING,
                        )?;
                        let dur_txt = format_alert_duration(lang, entry.duration_minutes(now_min));
                        draw_text_aligned(
                            ctx,
                            &glass.dwrite,
                            &glass.formats.badge,
                            &dur_txt,
                            Rect {
                                x: rr_rect.x + rr_rect.w - 86.0,
                                y: rr_rect.y,
                                w: 78.0,
                                h: rr_rect.h,
                            },
                            if entry.is_ongoing() {
                                ac_act.text
                            } else {
                                pal.ink_secondary
                            },
                            DWRITE_TEXT_ALIGNMENT_TRAILING,
                        )?;
                    }
                }
                draw_text_aligned(
                    ctx,
                    &glass.dwrite,
                    &glass.formats.badge,
                    tr(lang, "alert_history_hint"),
                    Rect {
                        x: pill.x + 18.0,
                        y: pill.y + pill.h - 24.0,
                        w: pill.w - 36.0,
                        h: 18.0,
                    },
                    theme::with_alpha(pal.ink_secondary, 0.8),
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                )?;
                let hist_btn = Rect {
                    x: box_r.x + box_r.w - 76.0,
                    y: box_r.y + 4.0,
                    w: 70.0,
                    h: box_r.h - 8.0,
                };
                let ac_cur = alert_palette(self.config.theme, self.alerts.snapshot.status, pal);
                let box_bg = linear_brush(
                    ctx,
                    D2D_POINT_2F { x: box_r.x, y: box_r.y },
                    D2D_POINT_2F { x: box_r.x + box_r.w, y: box_r.y + box_r.h },
                    &[
                        D2D1_GRADIENT_STOP { position: 0.0, color: ac_cur.bg },
                        D2D1_GRADIENT_STOP { position: 1.0, color: theme::with_alpha(ac_cur.bg, ac_cur.bg.a * 0.55) },
                    ],
                )?;
                let box_border = solid_brush(ctx, ac_cur.border)?;
                unsafe {
                    ctx.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT { rect: box_r.d2d(), radiusX: 9.0, radiusY: 9.0 },
                        &box_bg,
                    );
                    ctx.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT { rect: box_r.d2d(), radiusX: 9.0, radiusY: 9.0 },
                        &box_border,
                        1.0,
                        None,
                    );
                }
                let st_word = match self.alerts.snapshot.status {
                    AlertStatus::Active => tr(lang, "alert_active"),
                    AlertStatus::Clear => tr(lang, "alert_clear"),
                    AlertStatus::Loading => tr(lang, "alert_loading"),
                    AlertStatus::Error => tr(lang, "alert_error"),
                };
                let cur_label = format!("{} · {}", self.alerts.snapshot.region_short, st_word);
                if self.alerts.snapshot.status == AlertStatus::Active {
                    draw_alert_radar_dot(ctx, box_r.x + 14.0, box_r.y + 15.0, self.start_time.elapsed().as_secs_f32(), ac_cur.dot)?;
                } else {
                    draw_alert_shield_icon(ctx, &unsafe { ctx.GetFactory()? }, box_r.x + 14.0, box_r.y + 15.0, ac_cur.dot)?;
                }
                draw_text_aligned(
                    ctx,
                    &glass.dwrite,
                    &glass.formats.pill_secondary,
                    &cur_label,
                    Rect { x: box_r.x + 26.0, y: box_r.y, w: box_r.w - 110.0, h: box_r.h },
                    ac_cur.text,
                    DWRITE_TEXT_ALIGNMENT_LEADING,
                )?;
                let hb_bg = solid_brush(ctx, pal.accent_soft)?;
                unsafe {
                    ctx.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT { rect: hist_btn.d2d(), radiusX: 6.0, radiusY: 6.0 },
                        &hb_bg,
                    );
                }
                draw_text_aligned(
                    ctx,
                    &glass.dwrite,
                    &glass.formats.badge,
                    tr(lang, "alert_history_btn"),
                    hist_btn,
                    pal.accent,
                    DWRITE_TEXT_ALIGNMENT_CENTER,
                )?;
                self.hit_zones.push((hist_btn, ActionTarget::AlertHistoryToggle));
                return Ok(());
            }

            let ac = alert_palette(self.config.theme, self.alerts.snapshot.status, pal);
            let box_bg = linear_brush(
                ctx,
                D2D_POINT_2F {
                    x: box_r.x,
                    y: box_r.y,
                },
                D2D_POINT_2F {
                    x: box_r.x + box_r.w,
                    y: box_r.y + box_r.h,
                },
                &[
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: ac.bg,
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: theme::with_alpha(ac.bg, ac.bg.a * 0.55),
                    },
                ],
            )?;
            let box_border = solid_brush(ctx, ac.border)?;
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: box_r.d2d(),
                        radiusX: 9.0,
                        radiusY: 9.0,
                    },
                    &box_bg,
                );
                ctx.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: box_r.d2d(),
                        radiusX: 9.0,
                        radiusY: 9.0,
                    },
                    &box_border,
                    1.0,
                    None,
                );
            }
            if self.alerts.snapshot.status == AlertStatus::Active {
                draw_alert_radar_dot(
                    ctx,
                    box_r.x + 14.0,
                    box_r.y + 15.0,
                    self.start_time.elapsed().as_secs_f32(),
                    ac.dot,
                )?;
            } else {
                draw_alert_shield_icon(
                    ctx,
                    &unsafe { ctx.GetFactory()? },
                    box_r.x + 14.0,
                    box_r.y + 15.0,
                    ac.dot,
                )?;
            }
            let st_word = match self.alerts.snapshot.status {
                AlertStatus::Active => tr(lang, "alert_active"),
                AlertStatus::Clear => tr(lang, "alert_clear"),
                AlertStatus::Loading => tr(lang, "alert_loading"),
                AlertStatus::Error => tr(lang, "alert_error"),
            };
            let cur_label = format!("{} · {}", self.alerts.snapshot.region_short, st_word);
            let hist_count = self.alerts.snapshot.today_history.len();
            let hist_label = if hist_count > 0 {
                format!("{} · {}", tr(lang, "alert_history_btn"), hist_count)
            } else {
                tr(lang, "alert_history_btn").to_string()
            };
            let hist_btn = Rect {
                x: box_r.x + box_r.w - 156.0,
                y: box_r.y + 4.0,
                w: 76.0,
                h: box_r.h - 8.0,
            };
            let change_r = Rect {
                x: box_r.x + box_r.w - 76.0,
                y: box_r.y,
                w: 68.0,
                h: box_r.h,
            };
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_secondary,
                &cur_label,
                Rect {
                    x: box_r.x + 26.0,
                    y: box_r.y,
                    w: (box_r.w - 188.0).max(80.0),
                    h: box_r.h,
                },
                ac.text,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
            let hb_over = hist_btn.contains(self.cursor_x, self.cursor_y);
            let hb_bg = solid_brush(
                ctx,
                if hb_over {
                    pal.accent_soft
                } else {
                    theme::with_alpha(pal.chip_bg, 0.72)
                },
            )?;
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: hist_btn.d2d(),
                        radiusX: 6.0,
                        radiusY: 6.0,
                    },
                    &hb_bg,
                );
            }
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.badge,
                &hist_label,
                hist_btn,
                if hb_over { pal.accent } else { pal.ink_primary },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            draw_search_icon(ctx, change_r.x + 6.0, box_r.y + 15.0, pal.accent)?;
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.badge,
                tr(lang, "alert_change"),
                Rect {
                    x: change_r.x + 12.0,
                    y: change_r.y,
                    w: change_r.w - 14.0,
                    h: change_r.h,
                },
                pal.accent,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            )?;
            self.hit_zones
                .push((hist_btn, ActionTarget::AlertHistoryToggle));
            self.hit_zones.push((
                Rect {
                    x: box_r.x,
                    y: box_r.y,
                    w: box_r.w - 160.0,
                    h: box_r.h,
                },
                ActionTarget::AlertSearchBox,
            ));
            self.hit_zones.push((change_r, ActionTarget::AlertSearchBox));
            40.0
        } else {
            0.0
        };

        // Row 2: Theme selector
        let r2_y = pill.y + 92.0 + extra_y;
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.pill_secondary,
            tr(lang, "set_theme"),
            Rect {
                x: x0,
                y: r2_y,
                w: 110.0,
                h: 28.0,
            },
            pal.ink_secondary,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        let themes = [
            ThemeId::Obsidian,
            ThemeId::Frost,
            ThemeId::Graphite,
            ThemeId::Emerald,
        ];
        for (i, th) in themes.iter().enumerate() {
            let r = Rect {
                x: x0 + 116.0 + i as f32 * 112.0,
                y: r2_y,
                w: 104.0,
                h: 28.0,
            };
            let act = self.config.theme == *th;
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r.d2d(),
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    if act { &active_bg } else { &chip_bg },
                );
            }
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_secondary,
                tr(lang, th.i18n_key()),
                r,
                if act { pal.accent } else { pal.ink_primary },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            self.hit_zones.push((r, ActionTarget::SetTheme(*th)));
        }

        // Row 2b: Design style selector
        let r2b_y = pill.y + 130.0 + extra_y;
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.pill_secondary,
            tr(lang, "set_style"),
            Rect {
                x: x0,
                y: r2b_y,
                w: 110.0,
                h: 28.0,
            },
            pal.ink_secondary,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        let styles = [
            DesignStyle::LiquidGlass,
            DesignStyle::Material,
            DesignStyle::Spatial,
        ];
        let tok = theme::style_tokens(self.config.design_style);
        let style_r = tok.radius_chip;
        for (i, st) in styles.iter().enumerate() {
            let r = Rect {
                x: x0 + 116.0 + i as f32 * 149.0,
                y: r2b_y,
                w: 141.0,
                h: 28.0,
            };
            let act = self.config.design_style == *st;
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r.d2d(),
                        radiusX: style_r,
                        radiusY: style_r,
                    },
                    if act { &active_bg } else { &chip_bg },
                );
            }
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_secondary,
                tr(lang, st.i18n_key()),
                r,
                if act { pal.accent } else { pal.ink_primary },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            self.hit_zones.push((r, ActionTarget::SetDesignStyle(*st)));
        }

        // Row 3: Feature toggles
        let r3_y = pill.y + 172.0 + extra_y;
        let toggles = [
            (
                tr(lang, "set_autostart"),
                self.config.autostart,
                ActionTarget::ToggleAutostart,
            ),
            (
                tr(lang, "set_dodge"),
                self.config.side_button_dodge,
                ActionTarget::ToggleSideDodge,
            ),
            (
                tr(lang, "set_autoupdate"),
                self.config.auto_update,
                ActionTarget::ToggleAutoUpdate,
            ),
        ];
        for (i, (label, on, target)) in toggles.iter().enumerate() {
            let r = Rect {
                x: x0 + i as f32 * 188.0,
                y: r3_y,
                w: 180.0,
                h: 32.0,
            };
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r.d2d(),
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    if *on { &active_bg } else { &chip_bg },
                );
            }
            let state_lbl = if *on { tr(lang, "on") } else { tr(lang, "off") };
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.badge,
                &format!("{}: {}", label, state_lbl),
                r,
                if *on { pal.accent } else { pal.ink_secondary },
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            self.hit_zones.push((r, *target));
        }

        draw_hairline(
            ctx,
            pill.x + 14.0,
            pill.y + 220.0 + extra_y,
            pill.x + pill.w - 14.0,
            pal.hairline,
        )?;

        // Row 4: Updater & Center actions
        let r4_y = pill.y + 234.0 + extra_y;
        let upd_text = match self.updater.status() {
            UpdateStatus::Idle => format!("{} v{}", tr(lang, "upd_idle"), APP_VERSION),
            UpdateStatus::Checking => tr(lang, "upd_checking").to_string(),
            UpdateStatus::UpToDate => format!("{} (v{})", tr(lang, "upd_uptodate"), APP_VERSION),
            UpdateStatus::NoUrlConfigured => tr(lang, "upd_nourl").to_string(),
            UpdateStatus::Downloading(v) => format!("Downloading v{}...", v),
            UpdateStatus::Restarting => "Restarting...".to_string(),
            UpdateStatus::Error(e) => e,
        };
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.row_sub,
            &upd_text,
            Rect {
                x: x0,
                y: r4_y,
                w: 320.0,
                h: 30.0,
            },
            pal.ink_secondary,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;

        let chk_btn = Rect {
            x: pill.x + pill.w - 236.0,
            y: r4_y,
            w: 126.0,
            h: 30.0,
        };
        let ctr_btn = Rect {
            x: pill.x + pill.w - 102.0,
            y: r4_y,
            w: 82.0,
            h: 30.0,
        };
        unsafe {
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: chk_btn.d2d(),
                    radiusX: 8.0,
                    radiusY: 8.0,
                },
                &active_bg,
            );
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: ctr_btn.d2d(),
                    radiusX: 8.0,
                    radiusY: 8.0,
                },
                &chip_bg,
            );
        }
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.badge,
            tr(lang, "check_updates"),
            chk_btn,
            pal.accent,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.badge,
            tr(lang, "center_btn"),
            ctr_btn,
            pal.ink_primary,
            DWRITE_TEXT_ALIGNMENT_CENTER,
        )?;
        self.hit_zones.push((chk_btn, ActionTarget::CheckUpdatesNow));
        self.hit_zones.push((ctr_btn, ActionTarget::CenterIsland));

        // Row 5: Support / Donations
        let r5_y = pill.y + 276.0 + extra_y;
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.pill_secondary,
            tr(lang, "set_support"),
            Rect {
                x: x0,
                y: r5_y,
                w: 110.0,
                h: 28.0,
            },
            pal.ink_secondary,
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        let sup_items = [
            ("Patreon", 112.0f32, ActionTarget::OpenPatreon),
            ("Monobank", 122.0f32, ActionTarget::OpenMonobank),
            (tr(lang, "copy_card"), 144.0f32, ActionTarget::CopyMonoCard),
        ];
        let mut sx = x0 + 116.0;
        for (lbl, bw, target) in sup_items {
            let sr = Rect {
                x: sx,
                y: r5_y,
                w: bw,
                h: 28.0,
            };
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: sr.d2d(),
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    &chip_bg,
                );
            }
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.badge,
                lbl,
                sr,
                pal.ink_primary,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            self.hit_zones.push((sr, target));
            sx += bw + 8.0;
        }

        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.badge,
            tr(lang, "search_footer"),
            Rect {
                x: x0,
                y: pill.y + pill.h - 24.0,
                w: pill.w - 40.0,
                h: 18.0,
            },
            theme::with_alpha(pal.ink_secondary, 0.72),
            DWRITE_TEXT_ALIGNMENT_LEADING,
        )?;
        Ok(())
    }
}

fn draw_sys_row(
    ctx: &ID2D1DeviceContext,
    glass: &GlassEngine,
    pal: &ThemePalette,
    x: f32,
    y: f32,
    w: f32,
    tag: &str,
    model: &str,
    meta: &str,
    frac: f32,
    bar_color: D2D1_COLOR_F,
) -> windows::core::Result<()> {
    let tag_bg = solid_brush(ctx, pal.chip_bg)?;
    let tag_r = Rect {
        x,
        y,
        w: 56.0,
        h: 22.0,
    };
    unsafe {
        ctx.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: tag_r.d2d(),
                radiusX: 6.0,
                radiusY: 6.0,
            },
            &tag_bg,
        );
    }
    draw_text_aligned(
        ctx,
        &glass.dwrite,
        &glass.formats.badge,
        tag,
        tag_r,
        bar_color,
        DWRITE_TEXT_ALIGNMENT_CENTER,
    )?;

    draw_text_aligned(
        ctx,
        &glass.dwrite,
        &glass.formats.row_title,
        model,
        Rect {
            x: x + 64.0,
            y,
            w: w - 258.0,
            h: 22.0,
        },
        pal.ink_primary,
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    draw_text_aligned(
        ctx,
        &glass.dwrite,
        &glass.formats.badge,
        meta,
        Rect {
            x: x + w - 190.0,
            y,
            w: 190.0,
            h: 22.0,
        },
        pal.ink_secondary,
        DWRITE_TEXT_ALIGNMENT_TRAILING,
    )?;

    let track = Rect {
        x,
        y: y + 30.0,
        w,
        h: 5.0,
    };
    let fill = solid_brush(ctx, bar_color)?;
    unsafe {
        ctx.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: track.d2d(),
                radiusX: 2.5,
                radiusY: 2.5,
            },
            &tag_bg,
        );
        let fw = (w * frac.clamp(0.0, 1.0)).max(3.0);
        ctx.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: track.x,
                    top: track.y,
                    right: track.x + fw,
                    bottom: track.y + track.h,
                },
                radiusX: 2.5,
                radiusY: 2.5,
            },
            &fill,
        );
    }
    Ok(())
}

fn draw_pill_shell(
    ctx: &ID2D1DeviceContext,
    pill: Rect,
    radius: f32,
    state: &AppState,
    pal: &ThemePalette,
    has_live_backdrop: bool,
) -> windows::core::Result<()> {
    let style = state.config.design_style;
    let tok = theme::style_tokens(style);
    let rr = D2D1_ROUNDED_RECT {
        rect: pill.d2d(),
        radiusX: radius,
        radiusY: radius,
    };
    let banner_status = if state.config.lang == Lang::Uk {
        state
            .alert_banner
            .as_ref()
            .map(|(is_active, _, _)| if *is_active { AlertStatus::Active } else { AlertStatus::Clear })
    } else {
        None
    };
    let alert_rim = banner_status.is_some()
        || (state.config.lang == Lang::Uk && state.alerts.snapshot.status == AlertStatus::Active);
    let rim_status = banner_status.unwrap_or(AlertStatus::Active);
    let is_light = state.config.theme == ThemeId::Frost;
    let alert_pulse = if alert_rim {
        let t = state.start_time.elapsed().as_secs_f32();
        0.5 + 0.5 * (t * 2.4).sin()
    } else {
        0.0
    };
    let alert_ac = alert_palette(state.config.theme, rim_status, pal);

    match style {
        DesignStyle::Material => {
            // Material 3 Expressive: soft ambient elevation + tonal HCT-like container fill,
            // no glass meniscus, no cursor glare, no heavy outer border.
            for (expand, dy, alpha) in [
                (9.0f32, 6.0f32, pal.shadow_alpha * 0.50),
                (4.0, 3.0, pal.shadow_alpha * 0.85),
                (1.5, 1.5, pal.shadow_alpha * 0.65),
            ] {
                let sr = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: pill.x - expand,
                        top: pill.y - expand * 0.2 + dy,
                        right: pill.x + pill.w + expand,
                        bottom: pill.y + pill.h + expand * 0.75 + dy,
                    },
                    radiusX: radius + expand * 0.45,
                    radiusY: radius + expand * 0.45,
                };
                let sh = solid_brush(ctx, theme::c(0.0, 0.0, 0.0, alpha))?;
                unsafe {
                    ctx.FillRoundedRectangle(&sr, &sh);
                }
            }
            let (r, g, b) = pal.glass_rgb;
            let tint = 0.075f32;
            let surf = theme::c(
                r * (1.0 - tint) + pal.accent.r * tint,
                g * (1.0 - tint) + pal.accent.g * tint,
                b * (1.0 - tint) + pal.accent.b * tint,
                if has_live_backdrop { 0.72 } else { 0.92 },
            );
            let body_brush = solid_brush(ctx, surf)?;
            let top_lift = linear_brush(
                ctx,
                D2D_POINT_2F { x: pill.x, y: pill.y },
                D2D_POINT_2F { x: pill.x, y: pill.y + pill.h },
                &[
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: theme::c(1.0, 1.0, 1.0, if is_light { 0.24 } else { 0.06 }),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 0.45,
                        color: theme::c(1.0, 1.0, 1.0, 0.0),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: theme::c(0.0, 0.0, 0.0, if is_light { 0.03 } else { 0.08 }),
                    },
                ],
            )?;
            unsafe {
                ctx.FillRoundedRectangle(&rr, &body_brush);
                ctx.FillRoundedRectangle(&rr, &top_lift);
                if alert_rim {
                    let wash = solid_brush(
                        ctx,
                        theme::with_alpha(
                            alert_ac.dot,
                            (if is_light { 0.06 } else { 0.09 }) + 0.05 * alert_pulse,
                        ),
                    )?;
                    let ab = solid_brush(
                        ctx,
                        theme::with_alpha(alert_ac.dot, 0.54 + 0.30 * alert_pulse),
                    )?;
                    ctx.FillRoundedRectangle(&rr, &wash);
                    ctx.DrawRoundedRectangle(&rr, &ab, 1.3, None);
                } else {
                    let subtle = solid_brush(ctx, theme::with_alpha(pal.chip_border, 0.42))?;
                    ctx.DrawRoundedRectangle(&rr, &subtle, 0.75, None);
                }
            }
            return Ok(());
        }
        DesignStyle::Spatial => {
            // visionOS Spatial UI: soft ambient occlusion depth halo + adaptive frosted glass,
            // concentrated top specular rim + inset bevel + gaze-like hover glow.
            for (expand, dy, alpha) in [
                (12.0f32, 7.0f32, pal.shadow_alpha * 0.42),
                (6.0, 4.0, pal.shadow_alpha * 0.72),
                (2.5, 2.0, pal.shadow_alpha * 0.65),
            ] {
                let sr = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: pill.x - expand,
                        top: pill.y - expand * 0.25 + dy,
                        right: pill.x + pill.w + expand,
                        bottom: pill.y + pill.h + expand * 0.9 + dy,
                    },
                    radiusX: radius + expand * 0.85,
                    radiusY: radius + expand * 0.85,
                };
                let sh = solid_brush(ctx, theme::c(0.0, 0.0, 0.0, alpha))?;
                unsafe {
                    ctx.FillRoundedRectangle(&sr, &sh);
                }
            }
            let body_alpha = if has_live_backdrop {
                (pal.glass_alpha_live - 0.06).max(0.32)
            } else {
                (pal.glass_alpha_fallback - 0.05).max(0.80)
            };
            let (r, g, b) = pal.glass_rgb;
            let body_brush = solid_brush(ctx, theme::c(r, g, b, body_alpha))?;
            unsafe {
                ctx.FillRoundedRectangle(&rr, &body_brush);
            }
            // Diagonal ambient luminance wash.
            let wash = linear_brush(
                ctx,
                D2D_POINT_2F {
                    x: pill.x,
                    y: pill.y,
                },
                D2D_POINT_2F {
                    x: pill.x + pill.w,
                    y: pill.y + pill.h,
                },
                &[
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: theme::with_alpha(pal.meniscus_top, (pal.meniscus_top.a * 1.25).min(0.42)),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 0.48,
                        color: theme::c(1.0, 1.0, 1.0, 0.03),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: theme::with_alpha(pal.accent, 0.07),
                    },
                ],
            )?;
            unsafe {
                ctx.FillRoundedRectangle(&rr, &wash);
            }
            // Gaze hover glow pooling beneath cursor.
            if state.motion.hover.value > 0.02 {
                let gaze = radial_brush(
                    ctx,
                    D2D_POINT_2F {
                        x: state.cursor_x,
                        y: state.cursor_y,
                    },
                    pill.w * 0.36,
                    pill.h * 0.72,
                    &[
                        D2D1_GRADIENT_STOP {
                            position: 0.0,
                            color: theme::c(1.0, 1.0, 1.0, tok.hover_glow_alpha * state.motion.hover.value),
                        },
                        D2D1_GRADIENT_STOP {
                            position: 1.0,
                            color: theme::c(1.0, 1.0, 1.0, 0.0),
                        },
                    ],
                )?;
                unsafe {
                    ctx.FillRoundedRectangle(&rr, &gaze);
                }
            }
            // Concentrated top-edge specular rim + inset polished bevel ring.
            let outer_rim = linear_brush(
                ctx,
                D2D_POINT_2F {
                    x: pill.x,
                    y: pill.y,
                },
                D2D_POINT_2F {
                    x: pill.x,
                    y: pill.y + pill.h,
                },
                &[
                    D2D1_GRADIENT_STOP {
                        position: 0.0,
                        color: if alert_rim {
                            theme::with_alpha(alert_ac.dot, 0.62 + 0.30 * alert_pulse)
                        } else {
                            theme::with_alpha(pal.rim_top, (pal.rim_top.a * 1.35).min(0.95))
                        },
                    },
                    D2D1_GRADIENT_STOP {
                        position: 0.24,
                        color: if alert_rim {
                            theme::with_alpha(alert_ac.dot, 0.28 + 0.20 * alert_pulse)
                        } else {
                            theme::with_alpha(pal.rim_mid, (pal.rim_mid.a * 1.45).min(0.45))
                        },
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.0,
                        color: if alert_rim {
                            theme::with_alpha(alert_ac.dot, 0.36 + 0.22 * alert_pulse)
                        } else {
                            theme::with_alpha(pal.rim_bottom, (pal.rim_bottom.a * 1.15).min(0.42))
                        },
                    },
                ],
            )?;
            let inner_rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: pill.x + 1.4,
                    top: pill.y + 1.4,
                    right: pill.x + pill.w - 1.4,
                    bottom: pill.y + pill.h - 1.4,
                },
                radiusX: (radius - 1.4).max(2.0),
                radiusY: (radius - 1.4).max(2.0),
            };
            let inner_rim = solid_brush(ctx, theme::c(1.0, 1.0, 1.0, 0.16))?;
            unsafe {
                ctx.DrawRoundedRectangle(&rr, &outer_rim, 1.3, None);
                ctx.DrawRoundedRectangle(&inner_rr, &inner_rim, 0.75, None);
            }
            return Ok(());
        }
        DesignStyle::LiquidGlass => {}
    }

    // Liquid Glass: 100% transparent interior via premultiplied alpha.
    // Draw ambient drop shadow strictly OUTSIDE the pill perimeter using an alternate-fill
    // ring geometry so no dark shadow ever sits behind or clouds the glass center.
    let factory = unsafe { ctx.GetFactory()? };
    let inner_hole = unsafe { factory.CreateRoundedRectangleGeometry(&rr)? };
    for (expand, dy, alpha) in [
        (10.0f32, 6.0f32, pal.shadow_alpha * 0.42),
        (5.0, 3.2, pal.shadow_alpha * 0.65),
        (1.8, 1.4, pal.shadow_alpha * 0.50),
    ] {
        let sr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: pill.x - expand,
                top: pill.y - expand * 0.2 + dy,
                right: pill.x + pill.w + expand,
                bottom: pill.y + pill.h + expand * 0.85 + dy,
            },
            radiusX: radius + expand * 0.75,
            radiusY: radius + expand * 0.75,
        };
        let outer_g = unsafe { factory.CreateRoundedRectangleGeometry(&sr)? };
        let g1: ID2D1Geometry = outer_g.cast()?;
        let g2: ID2D1Geometry = inner_hole.cast()?;
        let ring_geo = unsafe {
            factory.CreateGeometryGroup(
                windows::Win32::Graphics::Direct2D::Common::D2D1_FILL_MODE_ALTERNATE,
                &[Some(g1), Some(g2)],
            )?
        };
        let sh = solid_brush(ctx, theme::c(0.0, 0.0, 0.0, alpha))?;
        unsafe {
            ctx.FillGeometry(&ring_geo, &sh, None);
        }
    }

    // Keep the center truly transparent (alpha 0.0 when collapsed, faint readability veil
    // only on the expanded hub); thicken subtly only at the curved outer edge.
    let (r, g, b) = pal.glass_rgb;
    let is_expanded = state.mode == IslandMode::Expanded;
    if has_live_backdrop {
        let center_a = if is_expanded {
            if is_light { 0.14 } else { 0.10 }
        } else {
            0.0
        };
        let edge_a = if is_expanded {
            if is_light { 0.30 } else { 0.24 }
        } else if is_light {
            0.16
        } else {
            0.14
        };
        let lens_body = radial_brush(
            ctx,
            D2D_POINT_2F {
                x: pill.x + pill.w * 0.5,
                y: pill.y + pill.h * 0.5,
            },
            pill.w * 0.54,
            pill.h * 0.58,
            &[
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: theme::c(r, g, b, center_a),
                },
                D2D1_GRADIENT_STOP {
                    position: 0.72,
                    color: theme::c(r, g, b, center_a),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: theme::c(r, g, b, edge_a),
                },
            ],
        )?;
        unsafe {
            ctx.FillRoundedRectangle(&rr, &lens_body);
        }
    } else {
        let body_brush = solid_brush(ctx, theme::c(r, g, b, pal.glass_alpha_fallback))?;
        unsafe {
            ctx.FillRoundedRectangle(&rr, &body_brush);
        }
    }

    // Raised 3D refractive edge wall: thick luminous optical bevel hugging only the edges
    // while keeping the interior crystal clear.
    let bevel_inset = 2.4f32;
    let bevel_rr = D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F {
            left: pill.x + bevel_inset,
            top: pill.y + bevel_inset,
            right: pill.x + pill.w - bevel_inset,
            bottom: pill.y + pill.h - bevel_inset,
        },
        radiusX: (radius - bevel_inset).max(2.0),
        radiusY: (radius - bevel_inset).max(2.0),
    };
    let bevel_wall = linear_brush(
        ctx,
        D2D_POINT_2F {
            x: pill.x,
            y: pill.y,
        },
        D2D_POINT_2F {
            x: pill.x,
            y: pill.y + pill.h,
        },
        &[
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: theme::c(1.0, 1.0, 1.0, if is_light { 0.68 } else { 0.36 }),
            },
            D2D1_GRADIENT_STOP {
                position: 0.22,
                color: theme::c(0.82, 0.94, 1.0, if is_light { 0.14 } else { 0.08 }),
            },
            D2D1_GRADIENT_STOP {
                position: 0.55,
                color: theme::c(1.0, 1.0, 1.0, 0.01),
            },
            D2D1_GRADIENT_STOP {
                position: 0.84,
                color: theme::with_alpha(pal.accent, if is_light { 0.14 } else { 0.12 }),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: theme::with_alpha(pal.meniscus_bottom, if is_light { 0.48 } else { 0.28 }),
            },
        ],
    )?;

    // Inner optical step line defining the physical thickness of the elevated glass button.
    let step_inset = 4.8f32;
    let step_rr = D2D1_ROUNDED_RECT {
        rect: D2D_RECT_F {
            left: pill.x + step_inset,
            top: pill.y + step_inset,
            right: pill.x + pill.w - step_inset,
            bottom: pill.y + pill.h - step_inset,
        },
        radiusX: (radius - step_inset).max(2.0),
        radiusY: (radius - step_inset).max(2.0),
    };
    let step_brush = linear_brush(
        ctx,
        D2D_POINT_2F {
            x: pill.x,
            y: pill.y,
        },
        D2D_POINT_2F {
            x: pill.x,
            y: pill.y + pill.h,
        },
        &[
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: theme::c(0.0, 0.0, 0.0, if is_light { 0.10 } else { 0.18 }),
            },
            D2D1_GRADIENT_STOP {
                position: 0.5,
                color: theme::c(0.0, 0.0, 0.0, 0.0),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: theme::c(1.0, 1.0, 1.0, if is_light { 0.26 } else { 0.14 }),
            },
        ],
    )?;

    // Subtle chromatic dispersion split along the curved edge.
    let chroma_brush = linear_brush(
        ctx,
        D2D_POINT_2F {
            x: pill.x,
            y: pill.y,
        },
        D2D_POINT_2F {
            x: pill.x + pill.w,
            y: pill.y + pill.h,
        },
        &[
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: theme::c(0.58, 0.90, 1.0, if is_light { 0.30 } else { 0.22 }),
            },
            D2D1_GRADIENT_STOP {
                position: 0.5,
                color: theme::c(1.0, 1.0, 1.0, 0.0),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: theme::c(1.0, 0.80, 0.62, if is_light { 0.22 } else { 0.16 }),
            },
        ],
    )?;

    unsafe {
        ctx.DrawRoundedRectangle(&bevel_rr, &bevel_wall, 3.4, None);
        ctx.DrawRoundedRectangle(&bevel_rr, &chroma_brush, 1.1, None);
        ctx.DrawRoundedRectangle(&step_rr, &step_brush, 0.9, None);
    }

    if state.motion.hover.value > 0.02 {
        let sheen = radial_brush(
            ctx,
            D2D_POINT_2F {
                x: state.cursor_x,
                y: state.cursor_y,
            },
            pill.w * 0.40,
            pill.h * 0.82,
            &[
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: theme::c(1.0, 1.0, 1.0, tok.hover_glow_alpha * state.motion.hover.value),
                },
                D2D1_GRADIENT_STOP {
                    position: 1.0,
                    color: theme::c(1.0, 1.0, 1.0, 0.0),
                },
            ],
        )?;
        unsafe {
            ctx.FillRoundedRectangle(&rr, &sheen);
        }
    }

    // Soft outer dispersion bleed + sharp specular Fresnel rim following cursor side.
    let glint_x = if state.motion.hover.value > 0.05 {
        state.cursor_x.clamp(pill.x, pill.x + pill.w)
    } else {
        pill.x + pill.w * 0.25
    };
    if alert_rim {
        let halo_rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: pill.x - 4.0,
                top: pill.y - 2.5,
                right: pill.x + pill.w + 4.0,
                bottom: pill.y + pill.h + 3.5,
            },
            radiusX: radius + 4.0,
            radiusY: radius + 4.0,
        };
        let halo_outer = unsafe { factory.CreateRoundedRectangleGeometry(&halo_rr)? };
        let g1: ID2D1Geometry = halo_outer.cast()?;
        let g2: ID2D1Geometry = inner_hole.cast()?;
        let halo_ring = unsafe {
            factory.CreateGeometryGroup(
                windows::Win32::Graphics::Direct2D::Common::D2D1_FILL_MODE_ALTERNATE,
                &[Some(g1), Some(g2)],
            )?
        };
        let halo_brush = solid_brush(
            ctx,
            theme::with_alpha(
                alert_ac.dot,
                (if is_light { 0.14 } else { 0.20 }) + 0.10 * alert_pulse,
            ),
        )?;
        unsafe {
            ctx.FillGeometry(&halo_ring, &halo_brush, None);
        }
    }

    let rim = linear_brush(
        ctx,
        D2D_POINT_2F {
            x: glint_x,
            y: pill.y,
        },
        D2D_POINT_2F {
            x: pill.x + pill.w - (glint_x - pill.x),
            y: pill.y + pill.h,
        },
        &[
            D2D1_GRADIENT_STOP {
                position: 0.0,
                color: if alert_rim {
                    theme::with_alpha(alert_ac.dot, 0.62 + 0.28 * alert_pulse)
                } else {
                    pal.rim_top
                },
            },
            D2D1_GRADIENT_STOP {
                position: 0.42,
                color: if alert_rim {
                    theme::with_alpha(alert_ac.dot, 0.24 + 0.16 * alert_pulse)
                } else {
                    pal.rim_mid
                },
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: if alert_rim {
                    theme::with_alpha(alert_ac.dot, 0.34 + 0.20 * alert_pulse)
                } else {
                    pal.rim_bottom
                },
            },
        ],
    )?;
    let bleed_brush = solid_brush(
        ctx,
        if alert_rim {
            theme::with_alpha(alert_ac.dot, 0.12 + 0.10 * alert_pulse)
        } else {
            theme::with_alpha(pal.rim_top, pal.rim_top.a * 0.22)
        },
    )?;
    unsafe {
        ctx.DrawRoundedRectangle(&rr, &bleed_brush, 2.4, None);
        ctx.DrawRoundedRectangle(&rr, &rim, 1.15, None);
    }
    Ok(())
}

struct AlertPalette {
    bg: D2D1_COLOR_F,
    border: D2D1_COLOR_F,
    dot: D2D1_COLOR_F,
    text: D2D1_COLOR_F,
}

fn alert_palette(th: ThemeId, status: AlertStatus, pal: &ThemePalette) -> AlertPalette {
    let is_light = th == ThemeId::Frost;
    match status {
        AlertStatus::Active => {
            if is_light {
                AlertPalette {
                    bg: theme::c(0.86, 0.18, 0.20, 0.14),
                    border: theme::c(0.78, 0.14, 0.16, 0.46),
                    dot: theme::c(0.78, 0.14, 0.16, 1.0),
                    text: theme::c(0.56, 0.08, 0.10, 1.0),
                }
            } else {
                AlertPalette {
                    bg: theme::c(0.92, 0.20, 0.22, 0.22),
                    border: theme::c(0.98, 0.38, 0.38, 0.54),
                    dot: theme::c(0.98, 0.32, 0.32, 1.0),
                    text: theme::c(1.0, 0.76, 0.76, 1.0),
                }
            }
        }
        AlertStatus::Clear => {
            if is_light {
                AlertPalette {
                    bg: theme::c(0.10, 0.62, 0.38, 0.11),
                    border: theme::c(0.10, 0.58, 0.35, 0.30),
                    dot: theme::c(0.09, 0.56, 0.34, 1.0),
                    text: pal.ink_primary,
                }
            } else {
                AlertPalette {
                    bg: theme::c(0.16, 0.76, 0.48, 0.12),
                    border: theme::c(0.26, 0.84, 0.56, 0.28),
                    dot: theme::c(0.28, 0.86, 0.56, 1.0),
                    text: pal.ink_primary,
                }
            }
        }
        AlertStatus::Error => {
            if is_light {
                AlertPalette {
                    bg: theme::c(0.82, 0.54, 0.08, 0.12),
                    border: theme::c(0.74, 0.48, 0.06, 0.34),
                    dot: theme::c(0.70, 0.44, 0.05, 1.0),
                    text: theme::c(0.55, 0.34, 0.04, 1.0),
                }
            } else {
                AlertPalette {
                    bg: theme::c(0.95, 0.68, 0.20, 0.12),
                    border: theme::c(0.95, 0.70, 0.26, 0.30),
                    dot: pal.status_warn,
                    text: pal.status_warn,
                }
            }
        }
        AlertStatus::Loading => AlertPalette {
            bg: pal.chip_bg,
            border: pal.chip_border,
            dot: pal.ink_secondary,
            text: pal.ink_secondary,
        },
    }
}

fn draw_alert_radar_dot(
    ctx: &ID2D1DeviceContext,
    cx: f32,
    cy: f32,
    t: f32,
    color: D2D1_COLOR_F,
) -> windows::core::Result<()> {
    let phase = (t * 0.95).fract();
    let ring_r = 3.2 + phase * 6.2;
    let ring_alpha = (1.0 - phase) * 0.72;
    let ring_brush = solid_brush(ctx, theme::with_alpha(color, ring_alpha))?;
    let dot_brush = solid_brush(ctx, color)?;
    unsafe {
        ctx.DrawEllipse(
            &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: ring_r,
                radiusY: ring_r,
            },
            &ring_brush,
            1.2,
            None,
        );
        ctx.FillEllipse(
            &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                point: D2D_POINT_2F { x: cx, y: cy },
                radiusX: 3.1,
                radiusY: 3.1,
            },
            &dot_brush,
        );
    }
    Ok(())
}

fn draw_alert_shield_icon(
    ctx: &ID2D1DeviceContext,
    factory: &ID2D1Factory,
    cx: f32,
    cy: f32,
    color: D2D1_COLOR_F,
) -> windows::core::Result<()> {
    let geo = unsafe { factory.CreatePathGeometry()? };
    unsafe {
        let sink = geo.Open()?;
        sink.BeginFigure(
            D2D_POINT_2F { x: cx, y: cy - 5.2 },
            windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_BEGIN_FILLED,
        );
        sink.AddLine(D2D_POINT_2F {
            x: cx + 4.4,
            y: cy - 3.3,
        });
        sink.AddLine(D2D_POINT_2F {
            x: cx + 3.8,
            y: cy + 1.2,
        });
        sink.AddLine(D2D_POINT_2F { x: cx, y: cy + 5.2 });
        sink.AddLine(D2D_POINT_2F {
            x: cx - 3.8,
            y: cy + 1.2,
        });
        sink.AddLine(D2D_POINT_2F {
            x: cx - 4.4,
            y: cy - 3.3,
        });
        sink.EndFigure(windows::Win32::Graphics::Direct2D::Common::D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
    }
    let fill_b = solid_brush(ctx, theme::with_alpha(color, 0.22))?;
    let stroke_b = solid_brush(ctx, color)?;
    unsafe {
        ctx.FillGeometry(&geo, &fill_b, None);
        ctx.DrawGeometry(&geo, &stroke_b, 1.25, None);
    }
    Ok(())
}

fn format_alert_duration(lang: Lang, mins: u32) -> String {
    let m = mins.max(1);
    if m < 60 {
        format!("{} {}", m, tr(lang, "unit_min"))
    } else {
        let h = m / 60;
        let rem = m % 60;
        if rem == 0 {
            format!("{} {}", h, tr(lang, "unit_hr"))
        } else {
            format!("{} {} {} {}", h, tr(lang, "unit_hr"), rem, tr(lang, "unit_min"))
        }
    }
}

fn draw_equalizer(
    ctx: &ID2D1DeviceContext,
    x: f32,
    cy: f32,
    t: f32,
    playing: bool,
    color: D2D1_COLOR_F,
) -> windows::core::Result<()> {
    let brush = solid_brush(ctx, color)?;
    for i in 0..3 {
        let h = if playing {
            5.0 + 7.0 * (0.5 + 0.5 * (t * 7.2 + i as f32 * 1.9).sin())
        } else {
            4.0
        };
        let bx = x + i as f32 * 4.5;
        unsafe {
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: bx,
                        top: cy - h * 0.5,
                        right: bx + 2.5,
                        bottom: cy + h * 0.5,
                    },
                    radiusX: 1.2,
                    radiusY: 1.2,
                },
                &brush,
            );
        }
    }
    Ok(())
}

fn draw_search_icon(
    ctx: &ID2D1DeviceContext,
    cx: f32,
    cy: f32,
    color: D2D1_COLOR_F,
) -> windows::core::Result<()> {
    let brush = solid_brush(ctx, color)?;
    unsafe {
        ctx.DrawEllipse(
            &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                point: D2D_POINT_2F {
                    x: cx - 1.5,
                    y: cy - 1.5,
                },
                radiusX: 5.5,
                radiusY: 5.5,
            },
            &brush,
            1.6,
            None,
        );
        ctx.DrawLine(
            D2D_POINT_2F {
                x: cx + 2.5,
                y: cy + 2.5,
            },
            D2D_POINT_2F {
                x: cx + 7.0,
                y: cy + 7.0,
            },
            &brush,
            1.8,
            None,
        );
    }
    Ok(())
}

fn draw_speaker_icon(
    ctx: &ID2D1DeviceContext,
    factory: &ID2D1Factory,
    x: f32,
    cy: f32,
    muted: bool,
    pal: &ThemePalette,
) -> windows::core::Result<()> {
    let color = if muted { pal.ink_secondary } else { pal.ink_primary };
    let brush = solid_brush(ctx, color)?;
    unsafe {
        let path: ID2D1PathGeometry = factory.CreatePathGeometry()?;
        let sink = path.Open()?;
        sink.BeginFigure(D2D_POINT_2F { x, y: cy - 3.0 }, D2D1_FIGURE_BEGIN_FILLED);
        sink.AddLines(&[
            D2D_POINT_2F {
                x: x + 3.5,
                y: cy - 3.0,
            },
            D2D_POINT_2F {
                x: x + 7.5,
                y: cy - 6.5,
            },
            D2D_POINT_2F {
                x: x + 7.5,
                y: cy + 6.5,
            },
            D2D_POINT_2F {
                x: x + 3.5,
                y: cy + 3.0,
            },
            D2D_POINT_2F { x, y: cy + 3.0 },
        ]);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        ctx.FillGeometry(&path, &brush, None);

        if muted {
            let x_col = solid_brush(ctx, theme::c(0.92, 0.32, 0.32, 0.95))?;
            ctx.DrawLine(
                D2D_POINT_2F {
                    x: x + 10.5,
                    y: cy - 3.5,
                },
                D2D_POINT_2F {
                    x: x + 15.5,
                    y: cy + 3.5,
                },
                &x_col,
                1.6,
                None,
            );
            ctx.DrawLine(
                D2D_POINT_2F {
                    x: x + 15.5,
                    y: cy - 3.5,
                },
                D2D_POINT_2F {
                    x: x + 10.5,
                    y: cy + 3.5,
                },
                &x_col,
                1.6,
                None,
            );
        } else {
            let arc_path: ID2D1PathGeometry = factory.CreatePathGeometry()?;
            let asink = arc_path.Open()?;
            asink.BeginFigure(
                D2D_POINT_2F {
                    x: x + 10.5,
                    y: cy - 4.0,
                },
                D2D1_FIGURE_BEGIN_HOLLOW,
            );
            asink.AddQuadraticBezier(
                &windows::Win32::Graphics::Direct2D::D2D1_QUADRATIC_BEZIER_SEGMENT {
                    point1: D2D_POINT_2F {
                        x: x + 13.5,
                        y: cy,
                    },
                    point2: D2D_POINT_2F {
                        x: x + 10.5,
                        y: cy + 4.0,
                    },
                },
            );
            asink.EndFigure(D2D1_FIGURE_END_OPEN);
            asink.Close()?;
            let stroke = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    ..Default::default()
                },
                None,
            )?;
            ctx.DrawGeometry(&arc_path, &brush, 1.5, &stroke);
        }
    }
    Ok(())
}

fn draw_item_badge(
    ctx: &ID2D1DeviceContext,
    cx: f32,
    cy: f32,
    kind: Option<ItemKind>,
    pal: &ThemePalette,
) -> windows::core::Result<()> {
    match kind {
        Some(ItemKind::App) => {
            let b = solid_brush(ctx, pal.accent)?;
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: cx - 6.0,
                            top: cy - 6.0,
                            right: cx + 6.0,
                            bottom: cy + 6.0,
                        },
                        radiusX: 3.5,
                        radiusY: 3.5,
                    },
                    &b,
                );
            }
        }
        Some(ItemKind::Folder) => {
            let b = solid_brush(ctx, pal.status_warn)?;
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: cx - 6.5,
                            top: cy - 4.0,
                            right: cx + 6.5,
                            bottom: cy + 5.0,
                        },
                        radiusX: 2.0,
                        radiusY: 2.0,
                    },
                    &b,
                );
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: cx - 6.5,
                            top: cy - 6.0,
                            right: cx - 0.5,
                            bottom: cy - 2.0,
                        },
                        radiusX: 1.5,
                        radiusY: 1.5,
                    },
                    &b,
                );
            }
        }
        Some(ItemKind::File) => {
            let b = solid_brush(ctx, pal.ink_secondary)?;
            unsafe {
                ctx.DrawRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: cx - 5.0,
                            top: cy - 6.5,
                            right: cx + 5.0,
                            bottom: cy + 6.5,
                        },
                        radiusX: 2.0,
                        radiusY: 2.0,
                    },
                    &b,
                    1.4,
                    None,
                );
            }
        }
        None => {
            let b = solid_brush(ctx, pal.status_ok)?;
            unsafe {
                ctx.DrawLine(
                    D2D_POINT_2F {
                        x: cx - 3.5,
                        y: cy - 4.0,
                    },
                    D2D_POINT_2F {
                        x: cx + 2.5,
                        y: cy,
                    },
                    &b,
                    1.8,
                    None,
                );
                ctx.DrawLine(
                    D2D_POINT_2F {
                        x: cx + 2.5,
                        y: cy,
                    },
                    D2D_POINT_2F {
                        x: cx - 3.5,
                        y: cy + 4.0,
                    },
                    &b,
                    1.8,
                    None,
                );
            }
        }
    }
    Ok(())
}

fn draw_caret(
    ctx: &ID2D1DeviceContext,
    x: f32,
    y: f32,
    epoch: Instant,
    color: D2D1_COLOR_F,
) -> windows::core::Result<()> {
    let phase = (epoch.elapsed().as_secs_f32() * 1.8) % 1.0;
    if phase < 0.58 {
        let b = solid_brush(ctx, color)?;
        unsafe {
            ctx.FillRectangle(
                &D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + 1.6,
                    bottom: y + 20.0,
                },
                &b,
            );
        }
    }
    Ok(())
}

fn draw_hairline(
    ctx: &ID2D1DeviceContext,
    x1: f32,
    y: f32,
    x2: f32,
    color: D2D1_COLOR_F,
) -> windows::core::Result<()> {
    let b = solid_brush(ctx, color)?;
    unsafe {
        ctx.DrawLine(
            D2D_POINT_2F { x: x1, y },
            D2D_POINT_2F { x: x2, y },
            &b,
            1.0,
            None,
        );
    }
    Ok(())
}

fn solid_brush(
    ctx: &ID2D1DeviceContext,
    color: D2D1_COLOR_F,
) -> windows::core::Result<ID2D1SolidColorBrush> {
    unsafe { ctx.CreateSolidColorBrush(&color, None) }
}

fn linear_brush(
    ctx: &ID2D1DeviceContext,
    start: D2D_POINT_2F,
    end: D2D_POINT_2F,
    stops: &[D2D1_GRADIENT_STOP],
) -> windows::core::Result<ID2D1LinearGradientBrush> {
    unsafe {
        let col: ID2D1GradientStopCollection = ID2D1RenderTarget::CreateGradientStopCollection(
            ctx,
            stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )?;
        ctx.CreateLinearGradientBrush(
            &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: start,
                endPoint: end,
            },
            Some(&D2D1_BRUSH_PROPERTIES {
                opacity: 1.0,
                transform: Matrix3x2::identity(),
            }),
            &col,
        )
    }
}

fn radial_brush(
    ctx: &ID2D1DeviceContext,
    center: D2D_POINT_2F,
    rx: f32,
    ry: f32,
    stops: &[D2D1_GRADIENT_STOP],
) -> windows::core::Result<ID2D1RadialGradientBrush> {
    unsafe {
        let col: ID2D1GradientStopCollection = ID2D1RenderTarget::CreateGradientStopCollection(
            ctx,
            stops,
            D2D1_GAMMA_2_2,
            D2D1_EXTEND_MODE_CLAMP,
        )?;
        ctx.CreateRadialGradientBrush(
            &D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center,
                gradientOriginOffset: D2D_POINT_2F { x: 0.0, y: 0.0 },
                radiusX: rx,
                radiusY: ry,
            },
            Some(&D2D1_BRUSH_PROPERTIES {
                opacity: 1.0,
                transform: Matrix3x2::identity(),
            }),
            &col,
        )
    }
}

fn make_text_layout_opts(
    dwrite: &IDWriteFactory,
    fmt: &IDWriteTextFormat,
    text: &str,
    w: f32,
    h: f32,
    align: DWRITE_TEXT_ALIGNMENT,
    wrap: bool,
) -> windows::core::Result<IDWriteTextLayout> {
    let wide: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let layout = dwrite.CreateTextLayout(&wide, fmt, w.max(8.0), h.max(8.0))?;
        layout.SetTextAlignment(align)?;
        layout.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        layout.SetWordWrapping(if wrap {
            DWRITE_WORD_WRAPPING_WRAP
        } else {
            DWRITE_WORD_WRAPPING_NO_WRAP
        })?;
        if let Ok(ellipsis) = dwrite.CreateEllipsisTrimmingSign(fmt) {
            let trim = DWRITE_TRIMMING {
                granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                delimiter: 0,
                delimiterCount: 0,
            };
            let _ = layout.SetTrimming(&trim, &ellipsis);
        }
        Ok(layout)
    }
}

fn draw_text_aligned(
    ctx: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    fmt: &IDWriteTextFormat,
    text: &str,
    rect: Rect,
    color: D2D1_COLOR_F,
    align: DWRITE_TEXT_ALIGNMENT,
) -> windows::core::Result<()> {
    let layout = make_text_layout_opts(dwrite, fmt, text, rect.w, rect.h, align, false)?;
    let brush = solid_brush(ctx, color)?;
    unsafe {
        ctx.DrawTextLayout(
            D2D_POINT_2F {
                x: rect.x,
                y: rect.y,
            },
            &layout,
            &brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
        );
    }
    Ok(())
}

fn draw_text_wrapped(
    ctx: &ID2D1DeviceContext,
    dwrite: &IDWriteFactory,
    fmt: &IDWriteTextFormat,
    text: &str,
    rect: Rect,
    color: D2D1_COLOR_F,
    align: DWRITE_TEXT_ALIGNMENT,
) -> windows::core::Result<()> {
    let layout = make_text_layout_opts(dwrite, fmt, text, rect.w, rect.h, align, true)?;
    let brush = solid_brush(ctx, color)?;
    unsafe {
        ctx.DrawTextLayout(
            D2D_POINT_2F {
                x: rect.x,
                y: rect.y,
            },
            &layout,
            &brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
        );
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum MediaIcon {
    Prev,
    Play,
    Pause,
    Next,
}

fn draw_media_icon(
    ctx: &ID2D1DeviceContext,
    factory: &ID2D1Factory,
    rect: Rect,
    icon: MediaIcon,
    color: D2D1_COLOR_F,
) -> windows::core::Result<()> {
    let brush = solid_brush(ctx, color)?;
    let cx = rect.x + rect.w * 0.5;
    let cy = rect.y + rect.h * 0.5;
    unsafe {
        match icon {
            MediaIcon::Play => {
                draw_triangle(
                    ctx,
                    factory,
                    &brush,
                    cx - 3.5,
                    cy - 5.5,
                    cx - 3.5,
                    cy + 5.5,
                    cx + 5.5,
                    cy,
                )?;
            }
            MediaIcon::Pause => {
                for dx in [-4.0f32, 1.5] {
                    ctx.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: cx + dx,
                                top: cy - 5.0,
                                right: cx + dx + 2.6,
                                bottom: cy + 5.0,
                            },
                            radiusX: 1.0,
                            radiusY: 1.0,
                        },
                        &brush,
                    );
                }
            }
            MediaIcon::Prev => {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: cx - 5.5,
                            top: cy - 4.5,
                            right: cx - 3.5,
                            bottom: cy + 4.5,
                        },
                        radiusX: 0.8,
                        radiusY: 0.8,
                    },
                    &brush,
                );
                draw_triangle(
                    ctx,
                    factory,
                    &brush,
                    cx + 5.0,
                    cy - 4.5,
                    cx + 5.0,
                    cy + 4.5,
                    cx - 2.5,
                    cy,
                )?;
            }
            MediaIcon::Next => {
                draw_triangle(
                    ctx,
                    factory,
                    &brush,
                    cx - 5.0,
                    cy - 4.5,
                    cx - 5.0,
                    cy + 4.5,
                    cx + 2.5,
                    cy,
                )?;
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: cx + 3.5,
                            top: cy - 4.5,
                            right: cx + 5.5,
                            bottom: cy + 4.5,
                        },
                        radiusX: 0.8,
                        radiusY: 0.8,
                    },
                    &brush,
                );
            }
        }
    }
    Ok(())
}

unsafe fn draw_triangle(
    ctx: &ID2D1DeviceContext,
    factory: &ID2D1Factory,
    brush: &ID2D1SolidColorBrush,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    x3: f32,
    y3: f32,
) -> windows::core::Result<()> {
    let path: ID2D1PathGeometry = factory.CreatePathGeometry()?;
    let sink = path.Open()?;
    sink.BeginFigure(D2D_POINT_2F { x: x1, y: y1 }, D2D1_FIGURE_BEGIN_FILLED);
    sink.AddLines(&[D2D_POINT_2F { x: x2, y: y2 }, D2D_POINT_2F { x: x3, y: y3 }]);
    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
    sink.Close()?;
    ctx.FillGeometry(&path, brush, None);
    Ok(())
}

fn caret_x_at_end(layout: &IDWriteTextLayout, text: &str) -> f32 {
    let utf16_len = text.encode_utf16().count() as u32;
    let mut px = 0.0f32;
    let mut py = 0.0f32;
    let mut metrics = DWRITE_HIT_TEST_METRICS::default();
    unsafe {
        if layout
            .HitTestTextPosition(utf16_len, false, &mut px, &mut py, &mut metrics)
            .is_ok()
        {
            return px;
        }
    }
    0.0
}

fn local_clock_string() -> String {
    let st = unsafe { GetLocalTime() };
    format!("{:02}:{:02}", st.wHour, st.wMinute)
}

pub fn zone_preset(idx: usize) -> Option<WorldZone> {
    ZONE_PRESETS.get(idx).map(|(city, off)| WorldZone {
        label: (*city).to_string(),
        offset_minutes: *off,
    })
}

fn hit_from_path(path: &str) -> SearchHit {
    let p = std::path::Path::new(path);
    let name = p
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
        .to_string();
    let dir = p
        .parent()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_string();
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let kind = if matches!(ext.as_str(), "exe" | "lnk" | "bat" | "cmd" | "url") {
        ItemKind::App
    } else if ext.is_empty() {
        ItemKind::Folder
    } else {
        ItemKind::File
    };
    SearchHit {
        name,
        dir,
        full_path: path.to_string(),
        kind,
        score: i32::MAX,
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_scrollbar(
    ctx: &ID2D1DeviceContext,
    x: f32,
    y: f32,
    track_h: f32,
    total: usize,
    visible: usize,
    scroll: usize,
    pal: &ThemePalette,
) -> windows::core::Result<()> {
    if total <= visible || track_h <= 12.0 {
        return Ok(());
    }
    let track_brush = solid_brush(ctx, theme::with_alpha(pal.ink_secondary, 0.14))?;
    let thumb_brush = solid_brush(ctx, theme::with_alpha(pal.ink_secondary, 0.52))?;
    let thumb_h = (track_h * (visible as f32 / total as f32)).max(24.0);
    let max_scroll = (total - visible) as f32;
    let frac = (scroll as f32 / max_scroll).clamp(0.0, 1.0);
    let thumb_y = y + (track_h - thumb_h) * frac;
    unsafe {
        ctx.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + 4.0,
                    bottom: y + track_h,
                },
                radiusX: 2.0,
                radiusY: 2.0,
            },
            &track_brush,
        );
        ctx.FillRoundedRectangle(
            &D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x,
                    top: thumb_y,
                    right: x + 4.0,
                    bottom: thumb_y + thumb_h,
                },
                radiusX: 2.0,
                radiusY: 2.0,
            },
            &thumb_brush,
        );
    }
    Ok(())
}

fn draw_pin_dot(
    ctx: &ID2D1DeviceContext,
    cx: f32,
    cy: f32,
    pinned: bool,
    color: D2D1_COLOR_F,
) -> windows::core::Result<()> {
    let brush = solid_brush(ctx, color)?;
    let ellipse = windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
        point: D2D_POINT_2F { x: cx, y: cy },
        radiusX: if pinned { 4.2 } else { 3.6 },
        radiusY: if pinned { 4.2 } else { 3.6 },
    };
    unsafe {
        if pinned {
            ctx.FillEllipse(&ellipse, &brush);
        } else {
            ctx.DrawEllipse(&ellipse, &brush, 1.4, None);
        }
    }
    Ok(())
}
