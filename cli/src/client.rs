use ajazz_hid::{DeviceStatus, DiscoveredDevice};
use serde::{Deserialize, Serialize};
#[cfg(unix)]
use std::path::PathBuf;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
#[cfg(unix)]
use tokio::net::UnixStream;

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
    Ok { message: String },
    Pong,
    Status(DeviceStatus),
    Devices(Vec<DiscoveredDevice>),
    Config(ajazz_rgb::storage::PersistentConfig),
    Error { message: String },
}

pub async fn try_daemon_request(req: DaemonRequest) -> anyhow::Result<DaemonResponse> {
    #[cfg(unix)]
    let stream = {
        let path = default_socket_path();
        UnixStream::connect(&path).await?
    };

    #[cfg(windows)]
    let stream = {
        use tokio::net::windows::named_pipe::ClientOptions;
        let pipe = default_pipe_name();
        let mut attempts = 0u8;
        loop {
            match ClientOptions::new().open(&pipe) {
                Ok(client) => break client,
                Err(e) if e.raw_os_error() == Some(231) && attempts < 25 => {
                    attempts += 1;
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                }
                Err(e) => return Err(e.into()),
            }
        }
    };

    let (reader, mut writer) = tokio::io::split(stream);

    let mut line = serde_json::to_string(&req)?;
    line.push('\n');
    writer.write_all(line.as_bytes()).await?;

    let mut reader = BufReader::new(reader);
    let mut resp_line = String::new();
    reader.read_line(&mut resp_line).await?;

    let resp: DaemonResponse = serde_json::from_str(&resp_line)?;
    Ok(resp)
}
