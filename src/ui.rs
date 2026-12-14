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

use crate::alerts::{AlertMonitor, AlertSearchHit, AlertStatus};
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
use crate::theme::{self, ThemeId, ThemePalette};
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
    SetLang(Lang),
    SetTheme(ThemeId),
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
}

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
    pub caret_epoch: Instant,

    pub alert_search_focused: bool,
    pub alert_query: String,
    pub alert_search_rows: Vec<AlertSearchHit>,
    pub alert_selected_idx: usize,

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
            caret_epoch: Instant::now(),
            alert_search_focused: false,
            alert_query: String::new(),
            alert_search_rows: Vec::new(),
            alert_selected_idx: 0,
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
        }
        self.sysmon.set_gpu_polling(tab == ActiveTab::System);
        if tab == ActiveTab::Search {
            self.selected_idx = 0;
            self.caret_epoch = Instant::now();
            self.refresh_search();
            self.motion.sel_y.snap(0.0);
        } else if tab == ActiveTab::System {
            self.sysmon.refresh_cache();
        }
        self.sync_targets();
    }

    pub fn open_alert_search(&mut self) {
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
                if hud_active {
                    self.motion.width.set_target(280.0);
                    self.motion.height.set_target(38.0);
                    self.motion.radius.set_target(19.0);
                } else if self.hovered {
                    self.motion.width.set_target(if uk { 326.0 } else { 256.0 });
                    self.motion.height.set_target(38.0);
                    self.motion.radius.set_target(19.0);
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
                    self.motion.radius.set_target(17.0);
                }
            }
            IslandMode::Expanded => {
                self.motion.expand_alpha.set_target(1.0);
                self.motion.top_y.set_target(10.0);
                self.motion.width.set_target(604.0);
                self.motion.radius.set_target(22.0);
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
                    ActiveTab::Clipboard => 256.0,
                    ActiveTab::Settings => {
                        if self.config.lang == Lang::Uk {
                            354.0
                        } else {
                            316.0
                        }
                    }
                };
                self.motion.height.set_target(target_h);
                if self.active_tab == ActiveTab::Search {
                    self.motion.sel_y.set_target(self.selected_idx as f32 * 43.0);
                }
            }
        }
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
            let hits = self.indexer.search(q, 6);
            self.search_rows = hits.into_iter().map(SearchRow::Hit).collect();
        }
        if self.selected_idx >= self.search_rows.len() {
            self.selected_idx = 0;
        }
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

        if self.config.lang == Lang::Uk && self.alerts.refresh_cache() {
            needs_redraw = true;
        }

        if (self.media_info.has_session && self.media_info.is_playing)
            || (self.mode == IslandMode::Expanded && self.active_tab == ActiveTab::Search)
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
        let track_max_w = if uk_alerts {
            (pill.w * 0.5 - 64.0 - 20.0).max(46.0)
        } else {
            pill.w - 110.0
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
            let badge_w = 92.0f32;
            let badge_h = 22.0f32;
            let badge = Rect {
                x: pill.x + (pill.w - badge_w) * 0.5,
                y: pill.y + (pill.h - badge_h) * 0.5,
                w: badge_w,
                h: badge_h,
            };
            let is_light = self.config.theme == ThemeId::Frost;
            let (bg_col, dot_col, txt_col, txt_key) = match self.alerts.snapshot.status {
                AlertStatus::Active => (
                    theme::c(0.92, 0.24, 0.24, if is_light { 0.18 } else { 0.26 }),
                    theme::c(0.94, 0.27, 0.27, 1.0),
                    if is_light {
                        theme::c(0.72, 0.10, 0.10, 1.0)
                    } else {
                        theme::c(0.99, 0.65, 0.65, 1.0)
                    },
                    "alert_active",
                ),
                AlertStatus::Clear => (
                    pal.chip_bg,
                    pal.status_ok,
                    pal.ink_primary,
                    "alert_clear",
                ),
                AlertStatus::Loading => (
                    pal.chip_bg,
                    pal.ink_secondary,
                    pal.ink_secondary,
                    "alert_loading",
                ),
                AlertStatus::Error => (
                    pal.chip_bg,
                    pal.status_warn,
                    pal.status_warn,
                    "alert_error",
                ),
            };
            let bg_brush = solid_brush(ctx, bg_col)?;
            let dot_brush = solid_brush(ctx, dot_col)?;
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: badge.d2d(),
                        radiusX: 11.0,
                        radiusY: 11.0,
                    },
                    &bg_brush,
                );
                if self.alerts.snapshot.status == AlertStatus::Active {
                    let border_brush = solid_brush(ctx, theme::c(0.94, 0.27, 0.27, 0.45))?;
                    ctx.DrawRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: badge.d2d(),
                            radiusX: 11.0,
                            radiusY: 11.0,
                        },
                        &border_brush,
                        1.0,
                        None,
                    );
                }
                ctx.FillEllipse(
                    &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                        point: D2D_POINT_2F {
                            x: badge.x + 12.0,
                            y: cy,
                        },
                        radiusX: 3.3,
                        radiusY: 3.3,
                    },
                    &dot_brush,
                );
            }
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.badge,
                tr(self.config.lang, txt_key),
                Rect {
                    x: badge.x + 18.0,
                    y: badge.y,
                    w: badge.w - 22.0,
                    h: badge.h,
                },
                txt_col,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
        }

        let (right_txt, right_color) =
            if self.timer.phase == TimerPhase::Running || self.timer.phase == TimerPhase::Paused {
                let col = if self.timer.phase == TimerPhase::Running {
                    pal.status_ok
                } else {
                    pal.status_warn
                };
                (self.timer.formatted(), col)
            } else if self.stopwatch.running {
                (self.stopwatch.formatted_short(), pal.accent)
            } else {
                (format!("CPU {}%", self.sysmon.stats.cpu_pct), pal.ink_secondary)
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

        let active_capsule = Rect {
            x: tab_x0 + self.motion.tab_x.value * tab_w,
            y: tab_y,
            w: tab_w - 4.0,
            h: 27.0,
        };
        let cap_brush = solid_brush(ctx, pal.accent_soft)?;
        unsafe {
            ctx.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: active_capsule.d2d(),
                    radiusX: 10.0,
                    radiusY: 10.0,
                },
                &cap_brush,
            );
        }

        for (i, (label, tab)) in tabs.iter().enumerate() {
            let r = Rect {
                x: tab_x0 + i as f32 * tab_w,
                y: tab_y,
                w: tab_w - 4.0,
                h: 27.0,
            };
            let is_active = self.active_tab == *tab;
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_primary,
                label,
                r,
                if is_active { pal.accent } else { pal.ink_secondary },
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
        draw_text_aligned(
            ctx,
            &glass.dwrite,
            &glass.formats.row_title,
            "×",
            close_rect,
            pal.ink_secondary,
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
        let btn_bg = solid_brush(ctx, pal.chip_bg)?;
        for (bx, icon, target) in btns {
            let r = Rect {
                x: bx,
                y: btn_y,
                w: 32.0,
                h: 32.0,
            };
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r.d2d(),
                        radiusX: 8.0,
                        radiusY: 8.0,
                    },
                    &btn_bg,
                );
            }
            draw_media_icon(ctx, factory, r, icon, pal.ink_primary)?;
            self.hit_zones.push((r, target));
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
            let sel_rect = Rect {
                x: pill.x + 10.0,
                y: cursor_top + self.motion.sel_y.value,
                w: pill.w - 20.0,
                h: 39.0,
            };
            let sel_brush = solid_brush(ctx, pal.chip_bg)?;
            let sel_stroke = solid_brush(ctx, pal.chip_border)?;
            unsafe {
                let rr = D2D1_ROUNDED_RECT {
                    rect: sel_rect.d2d(),
                    radiusX: 10.0,
                    radiusY: 10.0,
                };
                ctx.FillRoundedRectangle(&rr, &sel_brush);
                ctx.DrawRoundedRectangle(&rr, &sel_stroke, 1.0, None);
            }

            let row_count = self.search_rows.len().min(6);
            for i in 0..row_count {
                let ry = cursor_top + i as f32 * 43.0;
                let row_rect = Rect {
                    x: pill.x + 10.0,
                    y: ry,
                    w: pill.w - 20.0,
                    h: 39.0,
                };
                self.hit_zones.push((row_rect, ActionTarget::SearchRow(i)));
                let is_sel = i == self.selected_idx;

                let (title, sub, kind) = match &self.search_rows[i] {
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
        if self.clipboard.items.is_empty() {
            draw_text_wrapped(
                ctx,
                &glass.dwrite,
                &glass.formats.row_sub,
                tr(lang, "clip_empty"),
                Rect {
                    x: pill.x + 24.0,
                    y: pill.y + 96.0,
                    w: pill.w - 48.0,
                    h: 48.0,
                },
                pal.ink_secondary,
                DWRITE_TEXT_ALIGNMENT_CENTER,
            )?;
            return Ok(());
        }

        let row_bg = solid_brush(ctx, pal.chip_bg)?;
        let max_rows = self.clipboard.items.len().min(4);
        for i in 0..max_rows {
            let r = Rect {
                x: pill.x + 16.0,
                y: pill.y + 56.0 + i as f32 * 46.0,
                w: pill.w - 32.0,
                h: 38.0,
            };
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: r.d2d(),
                        radiusX: 10.0,
                        radiusY: 10.0,
                    },
                    &row_bg,
                );
            }
            let single_line = self.clipboard.items[i].replace(['\r', '\n', '\t'], " ");
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.row_title,
                &single_line,
                Rect {
                    x: r.x + 12.0,
                    y: r.y,
                    w: r.w - 92.0,
                    h: r.h,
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
                    x: r.x + r.w - 72.0,
                    y: r.y,
                    w: 60.0,
                    h: r.h,
                },
                pal.accent,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            )?;
            self.hit_zones.push((r, ActionTarget::ClipRow(i)));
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

            let active_alert = self.alerts.snapshot.status == AlertStatus::Active;
            let box_bg = if active_alert {
                solid_brush(ctx, theme::c(0.92, 0.24, 0.24, 0.18))?
            } else {
                solid_brush(ctx, pal.accent_soft)?
            };
            unsafe {
                ctx.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT {
                        rect: box_r.d2d(),
                        radiusX: 9.0,
                        radiusY: 9.0,
                    },
                    &box_bg,
                );
            }
            let dot_col = match self.alerts.snapshot.status {
                AlertStatus::Active => theme::c(0.95, 0.30, 0.30, 1.0),
                AlertStatus::Clear => theme::c(0.24, 0.82, 0.52, 1.0),
                _ => pal.ink_secondary,
            };
            let dot_brush = solid_brush(ctx, dot_col)?;
            unsafe {
                ctx.FillEllipse(
                    &windows::Win32::Graphics::Direct2D::D2D1_ELLIPSE {
                        point: D2D_POINT_2F {
                            x: box_r.x + 14.0,
                            y: box_r.y + 15.0,
                        },
                        radiusX: 3.4,
                        radiusY: 3.4,
                    },
                    &dot_brush,
                );
            }
            let st_word = match self.alerts.snapshot.status {
                AlertStatus::Active => tr(lang, "alert_active"),
                AlertStatus::Clear => tr(lang, "alert_clear"),
                AlertStatus::Loading => tr(lang, "alert_loading"),
                AlertStatus::Error => tr(lang, "alert_error"),
            };
            let cur_label = format!("{} · {}", self.alerts.snapshot.region_short, st_word);
            let cur_txt_col = if active_alert {
                theme::c(0.98, 0.58, 0.58, 1.0)
            } else {
                pal.ink_primary
            };
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.pill_secondary,
                &cur_label,
                Rect {
                    x: box_r.x + 26.0,
                    y: box_r.y,
                    w: box_r.w - 130.0,
                    h: box_r.h,
                },
                cur_txt_col,
                DWRITE_TEXT_ALIGNMENT_LEADING,
            )?;
            draw_search_icon(
                ctx,
                box_r.x + box_r.w - 78.0,
                box_r.y + 15.0,
                pal.accent,
            )?;
            draw_text_aligned(
                ctx,
                &glass.dwrite,
                &glass.formats.badge,
                tr(lang, "alert_change"),
                Rect {
                    x: box_r.x + box_r.w - 70.0,
                    y: box_r.y,
                    w: 58.0,
                    h: box_r.h,
                },
                pal.accent,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            )?;
            self.hit_zones.push((box_r, ActionTarget::AlertSearchBox));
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

        // Row 3: Feature toggles
        let r3_y = pill.y + 134.0 + extra_y;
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
            pill.y + 182.0 + extra_y,
            pill.x + pill.w - 14.0,
            pal.hairline,
        )?;

        // Row 4: Updater & Center actions
        let r4_y = pill.y + 196.0 + extra_y;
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
        let r5_y = pill.y + 238.0 + extra_y;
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
    for (expand, dy, alpha) in [
        (5.0f32, 4.0f32, pal.shadow_alpha),
        (2.0, 2.0, pal.shadow_alpha + 0.04),
    ] {
        let sr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: pill.x - expand,
                top: pill.y - expand * 0.4 + dy,
                right: pill.x + pill.w + expand,
                bottom: pill.y + pill.h + expand + dy,
            },
            radiusX: radius + expand,
            radiusY: radius + expand,
        };
        let sh = solid_brush(ctx, theme::c(0.0, 0.0, 0.0, alpha))?;
        unsafe {
            ctx.FillRoundedRectangle(&sr, &sh);
        }
    }

    let body_alpha = if has_live_backdrop {
        pal.glass_alpha_live
    } else {
        pal.glass_alpha_fallback
    };
    let (r, g, b) = pal.glass_rgb;
    let body_brush = solid_brush(ctx, theme::c(r, g, b, body_alpha))?;
    let rr = D2D1_ROUNDED_RECT {
        rect: pill.d2d(),
        radiusX: radius,
        radiusY: radius,
    };
    unsafe {
        ctx.FillRoundedRectangle(&rr, &body_brush);
    }

    let meniscus = linear_brush(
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
                color: pal.meniscus_top,
            },
            D2D1_GRADIENT_STOP {
                position: 0.36,
                color: theme::with_alpha(pal.meniscus_top, 0.02),
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: pal.meniscus_bottom,
            },
        ],
    )?;
    unsafe {
        ctx.FillRoundedRectangle(&rr, &meniscus);
    }

    if state.motion.hover.value > 0.02 {
        let sheen = radial_brush(
            ctx,
            D2D_POINT_2F {
                x: state.cursor_x,
                y: state.cursor_y,
            },
            pill.w * 0.42,
            pill.h * 0.85,
            &[
                D2D1_GRADIENT_STOP {
                    position: 0.0,
                    color: theme::c(1.0, 1.0, 1.0, 0.09 * state.motion.hover.value),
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

    let alert_rim =
        state.config.lang == Lang::Uk && state.alerts.snapshot.status == AlertStatus::Active;
    let rim = linear_brush(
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
                color: if alert_rim {
                    theme::c(0.96, 0.36, 0.36, 0.65)
                } else {
                    pal.rim_top
                },
            },
            D2D1_GRADIENT_STOP {
                position: 0.45,
                color: if alert_rim {
                    theme::c(0.94, 0.27, 0.27, 0.26)
                } else {
                    pal.rim_mid
                },
            },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: if alert_rim {
                    theme::c(0.94, 0.27, 0.27, 0.38)
                } else {
                    pal.rim_bottom
                },
            },
        ],
    )?;
    unsafe {
        ctx.DrawRoundedRectangle(&rr, &rim, 1.15, None);
    }
    Ok(())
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
