use ajazz_audio::visualizer::ColorMode;
use ajazz_hid::{
    enumerate_devices, AjazzDevice, DeviceStatus, DiscoveredDevice, HardwareConnection,
};
use ajazz_rgb::color::Color;
use ajazz_rgb::effects::{EffectMode, EffectSettings};
use ajazz_rgb::layout::TOTAL_LEDS;
use serde::{Deserialize, Serialize};
use std::io::{self, ErrorKind};
#[cfg(unix)]
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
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
        colors: Vec<Color>,
        levels: [f32; ajazz_audio::AUDIO_BANDS],
        bass: f32,
        beat: bool,
        #[serde(default)]
        dynamics: Option<ajazz_audio::spectrum::Dynamics>,
    },
    Ok {
        message: String,
    },
    Pong,
    Status(DeviceStatus),
    Devices(Vec<DiscoveredDevice>),
    Config(ajazz_rgb::storage::PersistentConfig),
    Error {
        message: String,
    },
}

async fn connect_daemon() -> io::Result<impl AsyncRead + AsyncWrite + Unpin> {
    #[cfg(unix)]
    return UnixStream::connect(default_socket_path()).await;

    #[cfg(windows)]
    {
        use tokio::net::windows::named_pipe::ClientOptions;
        let pipe_name = default_pipe_name();
        let mut attempts = 0u8;
        loop {
            match ClientOptions::new().open(&pipe_name) {
                Ok(client) => return Ok(client),
                Err(e) if e.raw_os_error() == Some(231) && attempts < 25 => {
                    attempts += 1;
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await;
                }
                Err(e) => return Err(e),
            }
        }
    }
}

fn mode_arg(preferred: Option<HardwareConnection>) -> &'static str {
    match preferred {
        Some(HardwareConnection::Wired) => "wired",
        Some(HardwareConnection::Wireless24G) => "2.4g",
        Some(HardwareConnection::Bluetooth) => "bluetooth",
        _ => "auto",
    }
}

fn start_daemon(preferred: Option<HardwareConnection>) -> io::Result<()> {
    #[cfg(windows)]
    {
        let path = std::env::current_exe()?.with_file_name("ak820d.exe");
        std::process::Command::new(path)
            .args(["--mode", mode_arg(preferred)])
            .spawn()?;
        Ok(())
    }
    #[cfg(unix)]
    {
        let _ = preferred;
        // Let the user service own the socket and the daemon's lifetime.
        let status = std::process::Command::new("systemctl")
            .args(["--user", "start", "--no-block", "ak820d.service"])
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other("Could not start ak820d.service"))
        }
    }
}

async fn connect_for_stream<S, F: std::future::Future<Output = io::Result<S>>>(
    mut connect: impl FnMut() -> F,
    start: impl FnOnce() -> io::Result<()>,
) -> io::Result<S> {
    let offline =
        |e: &io::Error| matches!(e.kind(), ErrorKind::NotFound | ErrorKind::ConnectionRefused);
    match connect().await {
        Err(e) if offline(&e) => start()?,
        result => return result,
    }
    // Retry only the connection. Never replay a command after a lost reply.
    for _ in 0..60 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        match connect().await {
            Err(e) if offline(&e) => continue,
            result => return result,
        }
    }
    Err(io::Error::new(ErrorKind::TimedOut, "ak820d did not start"))
}

pub async fn send_daemon_request(req: DaemonRequest) -> Result<DaemonResponse, String> {
    let stream = connect_daemon().await.map_err(|e| e.to_string())?;
    exchange(stream, req).await
}

async fn exchange(
    stream: impl AsyncRead + AsyncWrite + Unpin,
    req: DaemonRequest,
) -> Result<DaemonResponse, String> {
    let (reader, mut writer) = tokio::io::split(stream);
    let mut payload = serde_json::to_vec(&req).map_err(|e| e.to_string())?;
    payload.push(b'\n');

    writer
        .write_all(&payload)
        .await
        .map_err(|e| format!("IPC write error: {}", e))?;

    let mut lines = BufReader::new(reader).lines();
    if let Some(line) = lines.next_line().await.map_err(|e| e.to_string())? {
        let resp: DaemonResponse = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        Ok(resp)
    } else {
        Err("Daemon closed connection without response".to_string())
    }
}

/// Connection mode for the GUI.
#[derive(Debug, Clone, PartialEq)]
pub enum ConnectionMode {
    ConnectedDaemon,
    ConnectedDirectHid,
    Disconnected,
}

#[derive(Clone)]
pub struct CoordinatorSharedState {
    pub mode: ConnectionMode,
    pub status: Option<DeviceStatus>,
    pub device_info: Option<DiscoveredDevice>,
    pub available_devices: Vec<DiscoveredDevice>,
    pub preferred_connection: Option<HardwareConnection>,
    pub last_error: Option<String>,
    pub direct_device: Option<Arc<AjazzDevice>>,
}

async fn apply_lighting<S: AsyncRead + AsyncWrite + Unpin>(
    shared: &parking_lot::RwLock<CoordinatorSharedState>,
    settings: &EffectSettings,
    stream_connection: impl AsyncFnOnce(Option<HardwareConnection>) -> io::Result<S>,
) -> Result<(), String> {
    // Resolve the route on the worker, after any queued refresh or daemon launch.
    let (mode, preferred, direct) = {
        let s = shared.read();
        (
            s.mode.clone(),
            s.preferred_connection,
            s.direct_device.clone(),
        )
    };
    if mode == ConnectionMode::Disconnected {
        return Err("Connect a keyboard to apply lighting.".into());
    }
    let streamed = settings.mode.requires_daemon();
    if !streamed && mode == ConnectionMode::ConnectedDirectHid {
        return direct
            .ok_or("Keyboard disconnected.")?
            .set_lighting(settings)
            .map_err(|e| e.to_string());
    }

    let request = DaemonRequest::SetEffect {
        mode: settings.mode.name().to_string(),
        brightness: Some(settings.brightness),
        speed: Some(settings.speed),
        direction: Some(match settings.direction {
            ajazz_rgb::effects::Direction::Right => "right".into(),
            ajazz_rgb::effects::Direction::Left => "left".into(),
        }),
        color: settings.custom_color.map(|c| c.to_hex()),
    };
    let response = if streamed {
        let stream = stream_connection(preferred)
            .await
            .map_err(|e| format!("Start ak820d for this effect. {e}"))?;
        exchange(stream, request).await?
    } else {
        send_daemon_request(request).await?
    };
    match response {
        DaemonResponse::Ok { .. } => {
            let mut s = shared.write();
            s.mode = ConnectionMode::ConnectedDaemon;
            s.direct_device = None;
            s.last_error = None;
            Ok(())
        }
        DaemonResponse::Error { message } => Err(message),
        _ => Err("Unexpected lighting response from ak820d.".into()),
    }
}

enum CoordinatorCmd {
    Refresh {
        preferred: Option<HardwareConnection>,
    },
    SetHardwareMode(Option<HardwareConnection>),
    DaemonReq(DaemonRequest),
    MusicFrame(std::sync::mpsc::Sender<DaemonResponse>),
    SetLighting(EffectSettings, std::sync::mpsc::Sender<Result<(), String>>),
    DirectSetCustomMatrix([Color; TOTAL_LEDS], u8),
    DirectSetSleep(u8),
    DirectEnterMusic,
}

/// Unified, non-blocking hardware manager for the GUI.
pub struct HardwareCoordinator {
    pub mode: ConnectionMode,
    pub status: Option<DeviceStatus>,
    pub device_info: Option<DiscoveredDevice>,
    pub available_devices: Vec<DiscoveredDevice>,
    pub preferred_connection: Option<HardwareConnection>,
    pub last_error: Option<String>,
    direct_device: Option<Arc<AjazzDevice>>,
    custom_matrix: [Color; TOTAL_LEDS],
    shared: Arc<parking_lot::RwLock<CoordinatorSharedState>>,
    cmd_tx: std::sync::mpsc::Sender<CoordinatorCmd>,
}

impl HardwareCoordinator {
    pub fn new() -> Self {
        // Enumerate local physical devices for immediate startup display
        let devs = enumerate_devices();
        let initial_info = devs.first().cloned();

        let initial_shared = CoordinatorSharedState {
            mode: ConnectionMode::Disconnected,
            status: None,
            device_info: initial_info.clone(),
            available_devices: devs.clone(),
            preferred_connection: None,
            last_error: None,
            direct_device: None,
        };

        let shared = Arc::new(parking_lot::RwLock::new(initial_shared));
        let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<CoordinatorCmd>();

        let shared_bg = Arc::clone(&shared);
        thread::Builder::new()
            .name("coord-bg".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(r) => r,
                    Err(_) => return,
                };

                while let Ok(cmd) = cmd_rx.recv() {
                    match cmd {
                        CoordinatorCmd::Refresh { preferred } => {
                            let devs = enumerate_devices();
                            // 1. Try daemon first
                            let res = rt.block_on(send_daemon_request(DaemonRequest::GetStatus));
                            if let Ok(DaemonResponse::Status(st)) = res {
                                let mut s = shared_bg.write();
                                s.mode = ConnectionMode::ConnectedDaemon;
                                s.status = Some(st);
                                s.available_devices = devs.clone();
                                s.direct_device = None;
                                s.last_error = None;
                                if let Some(pref) = preferred {
                                    s.device_info =
                                        devs.into_iter().find(|d| d.connection_mode == pref);
                                } else {
                                    s.device_info = devs.into_iter().next();
                                }
                                continue;
                            }

                            // 2. Fallback to direct HID
                            match AjazzDevice::open_with_preference(preferred, None) {
                                Ok(dev) => {
                                    let st = dev.status().ok();
                                    let info = dev.info().clone();
                                    let mut s = shared_bg.write();
                                    s.mode = ConnectionMode::ConnectedDirectHid;
                                    s.status = st;
                                    s.device_info = Some(info);
                                    s.available_devices = devs;
                                    s.direct_device = Some(Arc::new(dev));
                                    s.last_error = None;
                                }
                                Err(e) => {
                                    let mut s = shared_bg.write();
                                    s.mode = ConnectionMode::Disconnected;
                                    s.status = None;
                                    s.device_info = None;
                                    s.available_devices = devs;
                                    s.direct_device = None;
                                    s.last_error =
                                        Some(format!("No AK820 Max device accessible: {}", e));
                                }
                            }
                        }
                        CoordinatorCmd::SetHardwareMode(pref) => {
                            let _ = rt.block_on(send_daemon_request(DaemonRequest::SetMode {
                                mode: mode_arg(pref).to_string(),
                                device: None,
                            }));

                            // Re-probe status
                            let devs = enumerate_devices();
                            let res = rt.block_on(send_daemon_request(DaemonRequest::GetStatus));
                            if let Ok(DaemonResponse::Status(st)) = res {
                                let mut s = shared_bg.write();
                                s.mode = ConnectionMode::ConnectedDaemon;
                                s.status = Some(st);
                                s.available_devices = devs.clone();
                                s.direct_device = None;
                                s.last_error = None;
                                if let Some(p) = pref {
                                    s.device_info =
                                        devs.into_iter().find(|d| d.connection_mode == p);
                                } else {
                                    s.device_info = devs.into_iter().next();
                                }
                            } else {
                                match AjazzDevice::open_with_preference(pref, None) {
                                    Ok(dev) => {
                                        let st = dev.status().ok();
                                        let info = dev.info().clone();
                                        let mut s = shared_bg.write();
                                        s.mode = ConnectionMode::ConnectedDirectHid;
                                        s.status = st;
                                        s.device_info = Some(info);
                                        s.available_devices = devs;
                                        s.direct_device = Some(Arc::new(dev));
                                        s.last_error = None;
                                    }
                                    Err(e) => {
                                        let mut s = shared_bg.write();
                                        s.mode = ConnectionMode::Disconnected;
                                        s.status = None;
                                        s.device_info = None;
                                        s.available_devices = devs;
                                        s.direct_device = None;
                                        s.last_error =
                                            Some(format!("No AK820 Max device accessible: {}", e));
                                    }
                                }
                            }
                        }
                        CoordinatorCmd::DaemonReq(req) => {
                            let _ = rt.block_on(send_daemon_request(req));
                        }
                        CoordinatorCmd::MusicFrame(tx) => {
                            let result = rt.block_on(async {
                                tokio::time::timeout(
                                    std::time::Duration::from_millis(250),
                                    send_daemon_request(DaemonRequest::GetMusicFrame),
                                )
                                .await
                            });
                            if let Ok(Ok(frame)) = result {
                                let _ = tx.send(frame);
                            }
                        }
                        CoordinatorCmd::SetLighting(settings, reply) => {
                            let result =
                                rt.block_on(apply_lighting(&shared_bg, &settings, async |pref| {
                                    connect_for_stream(connect_daemon, || start_daemon(pref)).await
                                }));
                            let _ = reply.send(result);
                        }
                        CoordinatorCmd::DirectSetCustomMatrix(matrix, brightness) => {
                            let dev_opt = shared_bg.read().direct_device.clone();
                            if let Some(dev) = dev_opt {
                                let _ = dev.set_custom_matrix(&matrix, brightness);
                            }
                        }
                        CoordinatorCmd::DirectSetSleep(mins) => {
                            let dev_opt = shared_bg.read().direct_device.clone();
                            if let Some(dev) = dev_opt {
                                let _ = dev.set_sleep_timeout(mins);
                            }
                        }
                        CoordinatorCmd::DirectEnterMusic => {
                            let dev_opt = shared_bg.read().direct_device.clone();
                            if let Some(dev) = dev_opt {
                                let _ = dev.enter_live_music_mode();
                            }
                        }
                    }
                }
            })
            .ok();

        // Trigger initial background refresh immediately
        let _ = cmd_tx.send(CoordinatorCmd::Refresh { preferred: None });

        Self {
            mode: ConnectionMode::Disconnected,
            status: None,
            device_info: initial_info,
            available_devices: devs,
            preferred_connection: None,
            last_error: None,
            direct_device: None,
            custom_matrix: [Color::BLACK; TOTAL_LEDS],
            shared,
            cmd_tx,
        }
    }

    /// Synchronize local GUI cached fields with background worker state without blocking
    pub fn sync(&mut self) {
        let s = self.shared.read();
        self.mode = s.mode.clone();
        self.status = s.status.clone();
        self.device_info = s.device_info.clone();
        self.available_devices = s.available_devices.clone();
        self.preferred_connection = s.preferred_connection;
        self.last_error = s.last_error.clone();
        self.direct_device = s.direct_device.clone();
    }

    pub fn direct_device(&self) -> Option<Arc<AjazzDevice>> {
        self.direct_device.as_ref().map(Arc::clone)
    }

    pub fn request_music_frame(&self) -> std::sync::mpsc::Receiver<DaemonResponse> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = self.cmd_tx.send(CoordinatorCmd::MusicFrame(tx));
        rx
    }

    /// Set preferred hardware connection (Wired, 2.4G, Bluetooth, or None for Auto)
    pub fn set_hardware_mode(&mut self, pref: Option<HardwareConnection>) {
        self.shared.write().preferred_connection = pref;
        let _ = self.cmd_tx.send(CoordinatorCmd::SetHardwareMode(pref));
        self.sync();
    }

    /// Refresh connection status asynchronously without stalling GUI render loop
    pub fn refresh(&mut self) {
        let _ = self.cmd_tx.send(CoordinatorCmd::Refresh {
            preferred: self.preferred_connection,
        });
        self.sync();
    }

    /// Read or update onboard settings without blocking the UI.
    pub fn board(
        &self,
        request: ajazz_hid::board::BoardRequest,
    ) -> std::sync::mpsc::Receiver<Result<ajazz_hid::board::Board, String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let direct = self.direct_device.clone();
        std::thread::spawn(move || {
            let result = if let Some(dev) = direct {
                dev.board(request).map_err(|e| e.to_string())
            } else {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|e| e.to_string())
                    .and_then(|rt| {
                        match rt.block_on(send_daemon_request(DaemonRequest::Board(request)))? {
                            DaemonResponse::Board(board) => Ok(board),
                            DaemonResponse::Error { message } => Err(message),
                            _ => Err("Restart ak820d to use onboard controls.".into()),
                        }
                    })
            };
            let _ = tx.send(result);
        });
        rx
    }

    pub fn set_effect(
        &self,
        settings: &EffectSettings,
    ) -> std::sync::mpsc::Receiver<Result<(), String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = self
            .cmd_tx
            .send(CoordinatorCmd::SetLighting(settings.clone(), tx));
        rx
    }

    /// Set static color across all keys.
    #[allow(dead_code)]
    pub fn set_static(&mut self, color: Color) -> Result<(), String> {
        if self.mode == ConnectionMode::ConnectedDaemon {
            let req = DaemonRequest::SetStatic {
                color: color.to_hex(),
            };
            let _ = self.cmd_tx.send(CoordinatorCmd::DaemonReq(req));
            Ok(())
        } else if self.direct_device.is_some() {
            let settings = EffectSettings {
                mode: EffectMode::Static,
                brightness: 5,
                speed: 4,
                direction: ajazz_rgb::effects::Direction::Right,
                palette_color: ajazz_rgb::color::PaletteColor::Rainbow,
                custom_color: Some(color),
            };
            self.set_effect(&settings);
            Ok(())
        } else {
            Err("No keyboard connection available".to_string())
        }
    }

    /// Set an individual key color.
    #[allow(dead_code)]
    pub fn set_key_color(&mut self, led_index: usize, color: Color) -> Result<(), String> {
        if led_index >= TOTAL_LEDS {
            return Err("LED index out of range".to_string());
        }
        self.custom_matrix[led_index] = color;

        if self.mode == ConnectionMode::ConnectedDaemon {
            let req = DaemonRequest::SetCustomKey {
                key: format!("idx:{}", led_index),
                color: color.to_hex(),
            };
            let _ = self.cmd_tx.send(CoordinatorCmd::DaemonReq(req));
            Ok(())
        } else if self.direct_device.is_some() {
            let _ = self
                .cmd_tx
                .send(CoordinatorCmd::DirectSetCustomMatrix(self.custom_matrix, 5));
            Ok(())
        } else {
            Err("No keyboard connection available".to_string())
        }
    }

    /// Apply an entire custom LED matrix without blocking.
    pub fn upload_custom_matrix(
        &mut self,
        matrix: &[Color; TOTAL_LEDS],
        brightness: u8,
    ) -> Result<(), String> {
        self.custom_matrix = *matrix;

        if self.mode == ConnectionMode::ConnectedDaemon {
            let colors: Vec<String> = matrix.iter().map(|c| c.to_hex()).collect();
            let req = DaemonRequest::SetCustomMatrix {
                colors,
                brightness: Some(brightness),
            };
            let _ = self.cmd_tx.send(CoordinatorCmd::DaemonReq(req));
            Ok(())
        } else if self.direct_device.is_some() {
            let _ = self
                .cmd_tx
                .send(CoordinatorCmd::DirectSetCustomMatrix(*matrix, brightness));
            Ok(())
        } else {
            Err("No keyboard connection available".to_string())
        }
    }

    /// Update custom LED matrix live without blocking (<1ms latency)
    pub fn update_custom_live(&mut self, matrix: &[Color; TOTAL_LEDS], brightness: u8) {
        self.custom_matrix = *matrix;

        if self.mode == ConnectionMode::ConnectedDaemon {
            let colors: Vec<String> = matrix.iter().map(|c| c.to_hex()).collect();
            let req = DaemonRequest::UpdateCustomLive {
                colors,
                brightness: Some(brightness),
            };
            let _ = self.cmd_tx.send(CoordinatorCmd::DaemonReq(req));
        } else if self.direct_device.is_some() {
            let _ = self
                .cmd_tx
                .send(CoordinatorCmd::DirectSetCustomMatrix(*matrix, brightness));
        }
    }

    /// Hot-reload or start music visualizer stream in background daemon (<1ms response).
    pub fn update_music_config(
        &mut self,
        style: &str,
        color_mode: &ColorMode,
        color: Option<Color>,
        palette: Option<&str>,
        sensitivity: f32,
        noise_gate: Option<f32>,
        decay: Option<f32>,
        peak_hold: Option<bool>,
        source: Option<&str>,
        fps: u32,
        morph_speed: Option<f32>,
    ) {
        if self.mode == ConnectionMode::ConnectedDaemon {
            let req = DaemonRequest::StartMusic {
                style: style.to_string(),
                color: color.map(|c| c.to_hex()),
                palette: palette.map(|p| p.to_string()),
                color_mode: Some(color_mode.name().to_string()),
                sensitivity: Some(sensitivity),
                noise_gate,
                decay,
                peak_hold,
                source: source.map(|s| s.to_string()),
                fps: Some(fps),
                morph_speed,
            };
            let _ = self.cmd_tx.send(CoordinatorCmd::DaemonReq(req));
        }
    }

    /// Start music visualizer stream on hardware.
    pub fn start_music(
        &mut self,
        style: &str,
        color_mode: &ColorMode,
        color: Option<Color>,
        palette: Option<&str>,
        sensitivity: f32,
        noise_gate: Option<f32>,
        decay: Option<f32>,
        peak_hold: Option<bool>,
        source: Option<&str>,
        fps: u32,
        morph_speed: Option<f32>,
    ) -> Result<(), String> {
        if self.mode == ConnectionMode::ConnectedDaemon {
            let req = DaemonRequest::StartMusic {
                style: style.to_string(),
                color: color.map(|c| c.to_hex()),
                palette: palette.map(|p| p.to_string()),
                color_mode: Some(color_mode.name().to_string()),
                sensitivity: Some(sensitivity),
                noise_gate,
                decay,
                peak_hold,
                source: source.map(|s| s.to_string()),
                fps: Some(fps),
                morph_speed,
            };
            let _ = self.cmd_tx.send(CoordinatorCmd::DaemonReq(req));
            Ok(())
        } else if self.direct_device.is_some() {
            let _ = self.cmd_tx.send(CoordinatorCmd::DirectEnterMusic);
            Ok(())
        } else {
            Err("No keyboard connection available".to_string())
        }
    }

    /// Shuffle zone gradients on daemon
    pub fn shuffle_music_zones(&mut self) {
        if self.mode == ConnectionMode::ConnectedDaemon {
            let _ = self
                .cmd_tx
                .send(CoordinatorCmd::DaemonReq(DaemonRequest::ShuffleMusicZones));
        }
    }

    /// Re-roll random mosaic on daemon
    pub fn reroll_music_mosaic(&mut self) {
        if self.mode == ConnectionMode::ConnectedDaemon {
            let _ = self
                .cmd_tx
                .send(CoordinatorCmd::DaemonReq(DaemonRequest::RerollMusicMosaic));
        }
    }

    /// Stop background music visualizer.
    pub fn stop_music(&mut self) -> Result<(), String> {
        if self.mode == ConnectionMode::ConnectedDaemon {
            let _ = self
                .cmd_tx
                .send(CoordinatorCmd::DaemonReq(DaemonRequest::StopMusic));
        }
        Ok(())
    }

    /// Configure hardware sleep timeout in minutes (0 = never).
    pub fn set_sleep_timeout(&mut self, minutes: u8) -> Result<(), String> {
        if self.mode == ConnectionMode::ConnectedDaemon {
            let _ = self
                .cmd_tx
                .send(CoordinatorCmd::DaemonReq(DaemonRequest::SetSleep {
                    minutes,
                }));
            Ok(())
        } else if self.direct_device.is_some() {
            let _ = self.cmd_tx.send(CoordinatorCmd::DirectSetSleep(minutes));
            Ok(())
        } else {
            Err("No keyboard connection available".to_string())
        }
    }

    /// Access local custom matrix cache.
    #[allow(dead_code)]
    pub fn custom_matrix(&self) -> &[Color; TOTAL_LEDS] {
        &self.custom_matrix
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn streamed_effects_from_direct_hid_start_daemon_and_send_effect() {
        for (mode, name) in [
            (EffectMode::TypingSplash, "typing-splash"),
            (EffectMode::Scroll, "scroll"),
            (EffectMode::Galloping, "storm"),
        ] {
            check_stream_request(mode, name).await;
        }
    }

    async fn check_stream_request(mode: EffectMode, name: &str) {
        let shared = parking_lot::RwLock::new(CoordinatorSharedState {
            mode: ConnectionMode::ConnectedDirectHid,
            preferred_connection: Some(HardwareConnection::Wired),
            status: None,
            device_info: None,
            available_devices: vec![],
            direct_device: None,
            last_error: None,
        });
        let settings = EffectSettings {
            mode,
            brightness: 3,
            ..Default::default()
        };
        let (client, server) = tokio::io::duplex(1024);
        let mut started = false;
        let apply = apply_lighting(&shared, &settings, async |pref| {
            assert_eq!(pref, Some(HardwareConnection::Wired));
            let mut attempts = [Err(ErrorKind::NotFound.into()), Ok(client)].into_iter();
            connect_for_stream(
                || std::future::ready(attempts.next().unwrap()),
                || {
                    started = true;
                    Ok(())
                },
            )
            .await
        });
        let daemon = async {
            let (reader, mut writer) = tokio::io::split(server);
            let line = BufReader::new(reader)
                .lines()
                .next_line()
                .await
                .unwrap()
                .unwrap();
            let request = serde_json::from_str::<DaemonRequest>(&line).unwrap();
            assert!(
                matches!(request, DaemonRequest::SetEffect { mode, brightness: Some(3), .. }
                if mode == name)
            );
            writer
                .write_all(b"{\"status\":\"Ok\",\"data\":{\"message\":\"started\"}}\n")
                .await
                .unwrap();
        };
        let (result, ()) = tokio::join!(apply, daemon);
        result.unwrap();
        assert!(started);
        assert_eq!(shared.read().mode, ConnectionMode::ConnectedDaemon);
    }

    #[tokio::test]
    async fn typing_does_not_launch_a_second_daemon_or_retry_access_errors() {
        for reply in [Ok(()), Err(io::Error::from(ErrorKind::PermissionDenied))] {
            let expected = reply.is_ok();
            let mut reply = Some(reply);
            let result = connect_for_stream(
                || std::future::ready(reply.take().unwrap()),
                || panic!("unexpected launch"),
            )
            .await;
            assert_eq!(result.is_ok(), expected);
        }
    }
}
