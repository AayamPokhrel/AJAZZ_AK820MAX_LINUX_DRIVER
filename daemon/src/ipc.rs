use ajazz_hid::{DeviceStatus, DiscoveredDevice};
use serde::{Deserialize, Serialize};
#[cfg(unix)]
use std::path::PathBuf;

#[cfg(unix)]
pub fn default_socket_path() -> PathBuf {
    if let Ok(runtime_dir) = std::env::var("XDG_RUNTIME_DIR") {
        let p = PathBuf::from(runtime_dir).join("ajazz-ak820.sock");
        if let Some(parent) = p.parent() {
            if parent.exists() {
                return p;
            }
        }
    }
    let uid = unsafe { libc::getuid() };
    PathBuf::from(format!("/tmp/ajazz-ak820-{}.sock", uid))
}

#[cfg(windows)]
pub fn default_pipe_name() -> String {
    let user = std::env::var("USERNAME")
        .unwrap_or_else(|_| "user".to_string())
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect::<String>();
    if user.is_empty() {
        r"\\.\pipe\ajazz-ak820".to_string()
    } else {
        format!(r"\\.\pipe\ajazz-ak820-{user}")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum DaemonRequest {
    Board(ajazz_hid::board::BoardRequest),
    Ping,
    GetStatus,
    GetDevices,
    SetMode {
        mode: String,
        device: Option<String>,
    },
    SetEffect {
        mode: String,
        brightness: Option<u8>,
        speed: Option<u8>,
        direction: Option<String>,
        color: Option<String>,
    },
    SetStatic {
        color: String,
    },
    StartMusic {
        style: String,
        color: Option<String>,
        palette: Option<String>,
        color_mode: Option<String>,
        sensitivity: Option<f32>,
        noise_gate: Option<f32>,
        decay: Option<f32>,
        peak_hold: Option<bool>,
        source: Option<String>,
        fps: Option<u32>,
        morph_speed: Option<f32>,
    },
    GetMusicFrame,
    StopMusic,
    ShuffleMusicZones,
    RerollMusicMosaic,
    SetCustomKey {
        key: String,
        color: String,
    },
    SetCustomMatrix {
        colors: Vec<String>,
        brightness: Option<u8>,
    },
    UpdateCustomLive {
        colors: Vec<String>,
        brightness: Option<u8>,
    },
    GetConfig,
    SetSleep {
        minutes: u8,
    },
    Shutdown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", content = "data")]
pub enum DaemonResponse {
    Board(ajazz_hid::board::Board),
    MusicFrame {
        colors: Vec<ajazz_rgb::color::Color>,
        levels: [f32; ajazz_audio::AUDIO_BANDS],
        bass: f32,
        beat: bool,
        dynamics: ajazz_audio::spectrum::Dynamics,
    },
    Ok { message: String },
    Pong,
    Status(DeviceStatus),
    Devices(Vec<DiscoveredDevice>),
    Config(ajazz_rgb::storage::PersistentConfig),
    Error { message: String },
}
