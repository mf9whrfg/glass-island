use std::time::Instant;
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::SystemInformation::GetSystemTime;
use windows::Win32::UI::WindowsAndMessaging::MB_OK;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerPhase {
    Idle,
    Running,
    Paused,
    Finished,
}

pub struct TimerState {
    pub phase: TimerPhase,
    pub total_secs: u32,
    pub remaining_secs: f32,
    last_tick: Instant,
}

impl TimerState {
    pub fn new() -> Self {
        Self {
            phase: TimerPhase::Idle,
            total_secs: 25 * 60,
            remaining_secs: 25.0 * 60.0,
            last_tick: Instant::now(),
        }
    }

    pub fn start_minutes(&mut self, minutes: u32) {
        let secs = minutes.clamp(1, 240) * 60;
        self.total_secs = secs;
        self.remaining_secs = secs as f32;
        self.phase = TimerPhase::Running;
        self.last_tick = Instant::now();
    }

    pub fn toggle_pause(&mut self) {
        match self.phase {
            TimerPhase::Idle => {
                self.remaining_secs = self.total_secs as f32;
                self.phase = TimerPhase::Running;
                self.last_tick = Instant::now();
            }
            TimerPhase::Running => {
                self.tick();
                self.phase = TimerPhase::Paused;
            }
            TimerPhase::Paused => {
                self.phase = TimerPhase::Running;
                self.last_tick = Instant::now();
            }
            TimerPhase::Finished => {
                self.remaining_secs = self.total_secs as f32;
                self.phase = TimerPhase::Running;
                self.last_tick = Instant::now();
            }
        }
    }

    pub fn reset(&mut self) {
        self.phase = TimerPhase::Idle;
        self.remaining_secs = self.total_secs as f32;
    }

    pub fn tick(&mut self) -> bool {
        if self.phase != TimerPhase::Running {
            return false;
        }
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;
        self.remaining_secs = (self.remaining_secs - dt).max(0.0);
        if self.remaining_secs <= 0.01 {
            self.remaining_secs = 0.0;
            self.phase = TimerPhase::Finished;
            unsafe {
                let _ = MessageBeep(MB_OK);
            }
        }
        true
    }

    pub fn formatted(&self) -> String {
        let secs = self.remaining_secs.ceil() as u32;
        let mins = secs / 60;
        let rem = secs % 60;
        format!("{:02}:{:02}", mins, rem)
    }

    pub fn progress(&self) -> f32 {
        if self.total_secs == 0 {
            return 0.0;
        }
        1.0 - (self.remaining_secs / self.total_secs as f32).clamp(0.0, 1.0)
    }
}

pub struct StopwatchState {
    pub running: bool,
    pub elapsed_secs: f64,
    last_tick: Instant,
    pub laps: Vec<f64>,
}

impl StopwatchState {
    pub fn new() -> Self {
        Self {
            running: false,
            elapsed_secs: 0.0,
            last_tick: Instant::now(),
            laps: Vec::new(),
        }
    }

    pub fn toggle(&mut self) {
        if self.running {
            self.tick();
            self.running = false;
        } else {
            self.running = true;
            self.last_tick = Instant::now();
        }
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.elapsed_secs = 0.0;
        self.laps.clear();
    }

    pub fn lap(&mut self) {
        self.tick();
        if self.elapsed_secs > 0.0 {
            self.laps.insert(0, self.elapsed_secs);
            self.laps.truncate(4);
        }
    }

    pub fn tick(&mut self) -> bool {
        if !self.running {
            return false;
        }
        let now = Instant::now();
        self.elapsed_secs += now.duration_since(self.last_tick).as_secs_f64();
        self.last_tick = now;
        true
    }

    pub fn formatted(&self) -> String {
        format_elapsed(self.elapsed_secs)
    }

    pub fn formatted_short(&self) -> String {
        let total = self.elapsed_secs as u32;
        format!("{:02}:{:02}", total / 60, total % 60)
    }
}

pub fn format_elapsed(secs: f64) -> String {
    let total_cs = (secs * 100.0).floor() as u64;
    let cs = total_cs % 100;
    let total_s = total_cs / 100;
    let s = total_s % 60;
    let m = (total_s / 60) % 60;
    let h = total_s / 3600;
    if h > 0 {
        format!("{}:{:02}:{:02}.{:02}", h, m, s, cs)
    } else {
        format!("{:02}:{:02}.{:02}", m, s, cs)
    }
}

pub fn format_utc_offset_time(offset_minutes: i32) -> (String, String) {
    let utc = unsafe { GetSystemTime() };
    let (hh, mm) = apply_offset_to_hm(utc.wHour as i32, utc.wMinute as i32, offset_minutes);
    let time_str = format!("{:02}:{:02}", hh, mm);
    let hrs = offset_minutes / 60;
    let mins = (offset_minutes % 60).abs();
    let utc_str = if mins == 0 {
        if offset_minutes >= 0 {
            format!("UTC+{}", hrs)
        } else {
            format!("UTC{}", hrs)
        }
    } else if offset_minutes >= 0 {
        format!("UTC+{}:{:02}", hrs, mins)
    } else {
        format!("UTC{}:{:02}", hrs, mins)
    };
    (time_str, utc_str)
}

fn apply_offset_to_hm(utc_h: i32, utc_m: i32, offset_minutes: i32) -> (i32, i32) {
    let total = (utc_h * 60 + utc_m + offset_minutes).rem_euclid(1440);
    (total / 60, total % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stopwatch_formats_and_laps() {
        let mut sw = StopwatchState::new();
        sw.elapsed_secs = 65.42;
        assert_eq!(sw.formatted(), "01:05.42");
        sw.lap();
        assert_eq!(sw.laps.len(), 1);
        sw.reset();
        assert_eq!(sw.elapsed_secs, 0.0);
        assert!(sw.laps.is_empty());
    }

    #[test]
    fn utc_offset_wraps_midnight_cleanly() {
        assert_eq!(apply_offset_to_hm(1, 30, -300), (20, 30));
        assert_eq!(apply_offset_to_hm(23, 15, 120), (1, 15));
    }
}
