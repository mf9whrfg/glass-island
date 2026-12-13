use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

#[derive(Debug, Clone, Copy)]
pub struct VolumeState {
    pub level: f32,
    pub muted: bool,
}

impl Default for VolumeState {
    fn default() -> Self {
        Self {
            level: 0.5,
            muted: false,
        }
    }
}

pub struct AudioController {
    endpoint: Option<IAudioEndpointVolume>,
}

impl AudioController {
    pub fn new() -> Self {
        Self {
            endpoint: acquire_endpoint(),
        }
    }

    fn ensure_endpoint(&mut self) -> Option<&IAudioEndpointVolume> {
        if self.endpoint.is_none() {
            self.endpoint = acquire_endpoint();
        }
        self.endpoint.as_ref()
    }

    pub fn read(&mut self) -> VolumeState {
        let Some(ep) = self.ensure_endpoint() else {
            return VolumeState::default();
        };
        unsafe {
            match (ep.GetMasterVolumeLevelScalar(), ep.GetMute()) {
                (Ok(level), Ok(muted)) => VolumeState {
                    level: level.clamp(0.0, 1.0),
                    muted: muted.as_bool(),
                },
                _ => {
                    // Re-acquire on next call if the default output device changed.
                    self.endpoint = None;
                    VolumeState::default()
                }
            }
        }
    }

    pub fn set_level(&mut self, level: f32) -> VolumeState {
        let clamped = level.clamp(0.0, 1.0);
        if let Some(ep) = self.ensure_endpoint() {
            unsafe {
                if ep.SetMasterVolumeLevelScalar(clamped, std::ptr::null()).is_err() {
                    self.endpoint = None;
                } else if clamped > 0.005 {
                    let _ = ep.SetMute(false, std::ptr::null());
                }
            }
        }
        self.read()
    }

    pub fn step(&mut self, delta: f32) -> VolumeState {
        let cur = self.read();
        self.set_level((cur.level + delta).clamp(0.0, 1.0))
    }

    pub fn toggle_mute(&mut self) -> VolumeState {
        let cur = self.read();
        if let Some(ep) = self.ensure_endpoint() {
            unsafe {
                let _ = ep.SetMute(!cur.muted, std::ptr::null());
            }
        }
        self.read()
    }
}

fn acquire_endpoint() -> Option<IAudioEndpointVolume> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()
    }
}
