#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod ipc;

use ajazz_audio::capture::AudioSource;
use ajazz_audio::reaction::ReactionAnalyzer;
use ajazz_audio::visualizer::{ColorMode, ColorPalette, VisualizerConfig, VisualizerStyle};
use ajazz_audio::{AudioCapture, FFT_SIZE, MusicRenderer, SpectrumAnalyzer};
use ajazz_hid::{AjazzDevice, DeviceError, DeviceStatus, HardwareConnection, PowerState};
use ajazz_rgb::color::{Color, PaletteColor};
use ajazz_rgb::effects::{Direction, EffectMode, EffectSettings};
#[cfg(not(target_os = "windows"))]
use ajazz_rgb::layout::find_key_by_evdev_code;
#[cfg(target_os = "windows")]
use ajazz_rgb::layout::find_key_by_windows_scancode;
use ajazz_rgb::layout::{find_key_by_name, TOTAL_LEDS};
use ajazz_rgb::storage::PersistentConfig;
use ajazz_rgb::typing::{TypingEngine, TypingMode};
use clap::Parser;
#[cfg(unix)]
use ipc::default_socket_path;
#[cfg(windows)]
use ipc::default_pipe_name;
use ipc::{DaemonRequest, DaemonResponse};
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
#[cfg(unix)]
use tokio::net::UnixListener;
use tokio::sync::Mutex;
use tracing::{error, info, warn};

#[derive(Parser, Debug)]
#[command(name = "ak820d", version = env!("CARGO_PKG_VERSION"), about = "Ajazz AK820 Max cross-platform background driver daemon")]
struct Args {
    #[arg(short, long, help = "Custom IPC socket path (Unix) or named pipe path (Windows)")]
    socket: Option<PathBuf>,

    #[arg(short, long, help = "Preferred connection mode: wired, 2.4g, bluetooth, auto")]
    mode: Option<String>,

    #[arg(short, long, help = "Enable verbose debug logging")]
    verbose: bool,
}

#[cfg(not(target_os = "windows"))]
#[repr(C)]
#[derive(Debug, Copy, Clone)]
struct LinuxInputEvent {
    tv_sec: libc::time_t,
    tv_usec: libc::suseconds_t,
    type_: u16,
    code: u16,
    value: i32,
}

#[cfg(not(target_os = "windows"))]
fn find_keyboard_evdev_path() -> Option<PathBuf> {
    let direct_candidates = [
        "/dev/input/by-id/usb-BY_Tech_Gaming_Keyboard-event-kbd",
        "/dev/input/by-id/usb-BY_Tech_Gaming_Keyboard-if01-event-kbd",
    ];
    for p in direct_candidates {
        let path = PathBuf::from(p);
        if path.exists() {
            return Some(path);
        }
    }

    if let Ok(entries) = std::fs::read_dir("/dev/input/by-id") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.contains("event-kbd") && (name.contains("BY_Tech") || name.contains("Gaming_Keyboard") || name.contains("AK820")) {
                return Some(entry.path());
            }
        }
    }

    if let Ok(entries) = std::fs::read_dir("/dev/input") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("event") {
                let path = entry.path();
                if let Ok(file) = std::fs::File::open(&path) {
                    use std::os::unix::io::AsRawFd;
                    let fd = file.as_raw_fd();
                    let mut name_buf = [0u8; 256];
                    const EVIOCGNAME_256: libc::c_ulong = 0x81004506;
                    let res = unsafe { libc::ioctl(fd, EVIOCGNAME_256, name_buf.as_mut_ptr()) };
                    if res > 0 {
                        let dev_name = String::from_utf8_lossy(&name_buf[..res as usize]);
                        if dev_name.contains("Gaming Keyboard") || dev_name.contains("AK820") || dev_name.contains("BY Tech") {
                            return Some(path);
                        }
                    }
                }
            }
        }
    }

    None
}

#[cfg(target_os = "windows")]
mod win_input {
    use super::*;
    use std::cell::RefCell;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::{
        GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE,
        RAWINPUTHEADER, RIDEV_INPUTSINK, RID_INPUT, RIM_TYPEKEYBOARD,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
        PostMessageW, PostQuitMessage, RegisterClassW, TranslateMessage, HWND_MESSAGE, MSG,
        RI_KEY_BREAK, RI_KEY_E0, WM_CLOSE, WM_DESTROY, WM_INPUT, WNDCLASSW,
    };

    thread_local! {
        static ENGINE_TLS: RefCell<Option<Arc<parking_lot::Mutex<TypingEngine>>>> = const { RefCell::new(None) };
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_INPUT => {
                let mut size = std::mem::size_of::<RAWINPUT>() as u32;
                let mut raw: RAWINPUT = std::mem::zeroed();
                let header_size = std::mem::size_of::<RAWINPUTHEADER>() as u32;
                let res = GetRawInputData(
                    lparam as HRAWINPUT,
                    RID_INPUT,
                    (&mut raw as *mut RAWINPUT).cast(),
                    &mut size,
                    header_size,
                );
                if res != u32::MAX && raw.header.dwType == RIM_TYPEKEYBOARD {
                    let kb = raw.data.keyboard;
                    let is_break = (kb.Flags & RI_KEY_BREAK as u16) != 0;
                    if !is_break {
                        let is_e0 = (kb.Flags & RI_KEY_E0 as u16) != 0;
                        if let Some(key) = find_key_by_windows_scancode(kb.MakeCode, is_e0, kb.VKey) {
                            ENGINE_TLS.with(|cell| {
                                if let Some(ref eng) = *cell.borrow() {
                                    eng.lock().on_key_down(
                                        key.hw_idx,
                                        key.row,
                                        key.col,
                                        key.rect.center_x(),
                                        key.rect.center_y(),
                                    );
                                }
                            });
                        }
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_CLOSE => {
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub fn run_raw_input_loop(
        active_input: Arc<AtomicBool>,
        engine_input: Arc<parking_lot::Mutex<TypingEngine>>,
        hwnd_store: Arc<AtomicIsize>,
        ready: std::sync::mpsc::Sender<std::io::Result<()>>,
    ) {
        info!("Daemon Windows Raw Input keyboard listener thread started");
        ENGINE_TLS.with(|cell| {
            *cell.borrow_mut() = Some(engine_input);
        });

        let class_name: Vec<u16> = "AjazzAk820RawInputSink\0".encode_utf16().collect();
        let hinstance = unsafe { GetModuleHandleW(null()) };

        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
        };
        unsafe {
            RegisterClassW(&wc);
        }

        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                hinstance,
                null(),
            )
        };

        if hwnd.is_null() {
            let _ = ready.send(Err(std::io::Error::last_os_error()));
            ENGINE_TLS.with(|cell| {
                *cell.borrow_mut() = None;
            });
            return;
        }

        let rid = RAWINPUTDEVICE {
            usUsagePage: 0x01,
            usUsage: 0x06,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        };
        if unsafe { RegisterRawInputDevices(&rid, 1, std::mem::size_of::<RAWINPUTDEVICE>() as u32) } == 0 {
            let _ = ready.send(Err(std::io::Error::last_os_error()));
            unsafe {
                DestroyWindow(hwnd);
            }
            return;
        }
        hwnd_store.store(hwnd as isize, Ordering::SeqCst);
        let _ = ready.send(Ok(()));
        info!("Registered global Windows Raw Input keyboard sink (RIDEV_INPUTSINK)");

        let mut msg: MSG = unsafe { std::mem::zeroed() };
        while active_input.load(Ordering::SeqCst) {
            let ret = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
            if ret <= 0 {
                break;
            }
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        hwnd_store.store(0, Ordering::SeqCst);
        ENGINE_TLS.with(|cell| {
            *cell.borrow_mut() = None;
        });
        info!("Daemon Windows Raw Input keyboard listener thread exited");
    }

    pub fn stop_raw_input_loop(hwnd_store: &AtomicIsize) {
        let raw = hwnd_store.swap(0, Ordering::SeqCst);
        if raw != 0 {
            unsafe {
                PostMessageW(raw as HWND, WM_CLOSE, 0, 0);
            }
        }
    }
}

struct MusicFrame {
    dynamics: ajazz_audio::spectrum::Dynamics,
    colors: [Color; TOTAL_LEDS],
    levels: [f32; ajazz_audio::AUDIO_BANDS],
    bass: f32,
    beat: bool,
}

// Keep the USB live mode open across slider changes and Storm/Scroll switches.
// Dropping the sender wakes the renderer and joins it before any other mode writes.
struct FactoryStream {
    settings: std::sync::mpsc::Sender<EffectSettings>,
    worker: std::thread::JoinHandle<()>,
}

impl FactoryStream {
    fn start(dev: Arc<AjazzDevice>, mut settings: EffectSettings) -> anyhow::Result<Self> {
        use ajazz_rgb::factory::{stream_clock, FactoryPreview};
        let mut renderer = FactoryPreview::default();
        dev.enter_live_music_mode()?;
        dev.send_live_frame(&renderer.frame(&settings, stream_clock()))?;

        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || loop {
            match rx.recv_timeout(Duration::from_millis(16)) {
                Ok(next) => settings = rx.try_iter().last().unwrap_or(next),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            }
            if let Err(e) = dev.send_live_frame(&renderer.frame(&settings, stream_clock())) {
                warn!("Stopped {} lighting stream: {e}", settings.mode.name());
                break;
            }
        });
        Ok(Self { settings: tx, worker })
    }
}

struct DaemonState {
    factory_stream: Option<FactoryStream>,
    music_frame: Arc<parking_lot::RwLock<Option<MusicFrame>>>,
    device: Option<Arc<AjazzDevice>>,
    preferred_mode: Option<HardwareConnection>,
    devnode_override: Option<String>,
    music_active: Arc<AtomicBool>,
    music_handle: Option<std::thread::JoinHandle<()>>,
    music_hid_handle: Option<std::thread::JoinHandle<()>>,
    music_config: Arc<parking_lot::RwLock<VisualizerConfig>>,
    music_source: Arc<parking_lot::RwLock<AudioSource>>,
    music_action_trigger: Arc<std::sync::atomic::AtomicUsize>,
    custom_active: Arc<AtomicBool>,
    custom_hid_handle: Option<std::thread::JoinHandle<()>>,
    custom_matrix: Arc<parking_lot::RwLock<[Color; TOTAL_LEDS]>>,
    custom_brightness: Arc<std::sync::atomic::AtomicU8>,
    custom_notify: Arc<parking_lot::Condvar>,
    custom_lock: Arc<parking_lot::Mutex<()>>,
    typing_active: Arc<AtomicBool>,
    typing_handle: Option<std::thread::JoinHandle<()>>,
    typing_input_handle: Option<std::thread::JoinHandle<()>>,
    typing_engine: Arc<parking_lot::Mutex<TypingEngine>>,
    typing_brightness: Arc<std::sync::atomic::AtomicU8>,
    typing_hwnd: Arc<AtomicIsize>,
    last_settings: EffectSettings,
    persistent_config: PersistentConfig,
}

impl DaemonState {
    fn new(preferred_mode: Option<HardwareConnection>) -> Self {
        let cfg = PersistentConfig::load();
        let last_settings = EffectSettings::from(cfg.lighting.clone());
        let mut custom_mat = [Color::BLACK; TOTAL_LEDS];
        for (i, hex) in cfg.canvas.colors.iter().enumerate() {
            if i < TOTAL_LEDS {
                if let Ok(c) = Color::from_str(hex) {
                    custom_mat[i] = c;
                }
            }
        }
        let custom_bri = cfg.canvas.brightness;

        Self {
            device: None,
            factory_stream: None,
            preferred_mode,
            devnode_override: None,
            music_active: Arc::new(AtomicBool::new(false)),
            music_frame: Arc::new(parking_lot::RwLock::new(None)),
            music_handle: None,
            music_hid_handle: None,
            music_config: Arc::new(parking_lot::RwLock::new(VisualizerConfig::default())),
            music_source: Arc::new(parking_lot::RwLock::new(AudioSource::SystemLoopback)),
            music_action_trigger: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            custom_active: Arc::new(AtomicBool::new(false)),
            custom_hid_handle: None,
            custom_matrix: Arc::new(parking_lot::RwLock::new(custom_mat)),
            custom_brightness: Arc::new(std::sync::atomic::AtomicU8::new(custom_bri)),
            custom_notify: Arc::new(parking_lot::Condvar::new()),
            custom_lock: Arc::new(parking_lot::Mutex::new(())),
            typing_active: Arc::new(AtomicBool::new(false)),
            typing_handle: None,
            typing_input_handle: None,
            typing_engine: Arc::new(parking_lot::Mutex::new(TypingEngine::new(TypingMode::RandomGradientSplash))),
            typing_brightness: Arc::new(std::sync::atomic::AtomicU8::new(5)),
            typing_hwnd: Arc::new(AtomicIsize::new(0)),
            last_settings,
            persistent_config: cfg,
        }
    }

    fn ensure_device(&mut self) -> Result<Arc<AjazzDevice>, DeviceError> {
        // If device exists, check if still alive
        if let Some(ref dev) = self.device {
            if dev.status().is_ok() {
                return Ok(Arc::clone(dev));
            }
            warn!("Current device link unresponsive; re-probing connection modes...");
            self.device = None;
        }

        let dev = Arc::new(AjazzDevice::open_with_preference(
            self.preferred_mode,
            self.devnode_override.as_deref(),
        )?);
        info!(
            "Active keyboard connected: {} ({}, mode: {:?})",
            dev.info().device_name,
            dev.info().devnode,
            dev.connection_mode()
        );
        self.device = Some(Arc::clone(&dev));
        Ok(dev)
    }

    fn set_mode_preference(&mut self, mode_str: &str, dev_override: Option<String>) {
        self.devnode_override = dev_override;
        self.preferred_mode = match mode_str.to_lowercase().as_str() {
            "auto" => None,
            s => HardwareConnection::from_str_case(s),
        };
        // Invalidate current device to reconnect under new preference
        self.device = None;
    }

    fn stop_music(&mut self) {
        if self.music_active.swap(false, Ordering::SeqCst) {
            info!("Stopping background music visualization");
            if let Some(handle) = self.music_handle.take() {
                let _ = handle.join();
            }
            if let Some(hid_handle) = self.music_hid_handle.take() {
                let _ = hid_handle.join();
            }
        }
    }

    fn stop_custom(&mut self) {
        if self.custom_active.swap(false, Ordering::SeqCst) {
            info!("Stopping background custom matrix live stream");
            self.custom_notify.notify_all();
            if let Some(h) = self.custom_hid_handle.take() {
                let _ = h.join();
            }
        }
    }

    fn stop_typing(&mut self) {
        if self.typing_active.swap(false, Ordering::SeqCst) {
            info!("Stopping background interactive typing stream");
            #[cfg(target_os = "windows")]
            win_input::stop_raw_input_loop(&self.typing_hwnd);
            if let Some(h) = self.typing_handle.take() {
                let _ = h.join();
            }
            if let Some(ih) = self.typing_input_handle.take() {
                let _ = ih.join();
            }
        }
    }

    fn stop_factory_stream(&mut self) {
        if let Some(stream) = self.factory_stream.take() {
            drop(stream.settings);
            let _ = stream.worker.join();
        }
    }

    fn stop_all_streaming(&mut self) {
        self.stop_factory_stream();
        self.stop_music();
        self.stop_custom();
        self.stop_typing();
    }

    fn apply_effect(&mut self, settings: &EffectSettings) -> anyhow::Result<()> {
        if let Some(mode) = settings.mode.to_typing_mode() {
            return self.start_typing_stream(mode, settings.brightness);
        }
        if settings.mode.needs_factory_stream() {
            if let Some(stream) = &self.factory_stream {
                if stream.settings.send(settings.clone()).is_ok() {
                    return Ok(());
                }
            }
            self.stop_all_streaming();
            let dev = self.ensure_device()?;
            self.factory_stream = Some(FactoryStream::start(dev, settings.clone())?);
            return Ok(());
        }
        self.stop_all_streaming();
        self.ensure_device()?.set_lighting(settings)?;
        Ok(())
    }

    fn start_typing_stream(&mut self, mode: TypingMode, brightness: u8) -> anyhow::Result<()> {
        if self.typing_active.load(Ordering::SeqCst) {
            self.typing_engine.lock().set_mode(mode);
            self.typing_brightness.store(brightness, Ordering::Relaxed);
            return Ok(());
        }

        self.stop_all_streaming();

        let dev = self.ensure_device()?;
        dev.enter_live_music_mode()?;
        dev.send_live_frame(&[Color::BLACK; TOTAL_LEDS])?;

        self.typing_engine.lock().set_mode(mode);
        self.typing_brightness.store(brightness, Ordering::Relaxed);
        self.typing_active.store(true, Ordering::SeqCst);

        let active_render = Arc::clone(&self.typing_active);
        let active_input = Arc::clone(&self.typing_active);
        let engine_render = Arc::clone(&self.typing_engine);
        let engine_input = Arc::clone(&self.typing_engine);
        let bri_arc = Arc::clone(&self.typing_brightness);
        let dev_clone = Arc::clone(&dev);

        // 1. OS keyboard input listener thread (evdev on Linux, Raw Input on Windows)
        let hwnd_store = Arc::clone(&self.typing_hwnd);
        #[cfg(target_os = "windows")]
        let input_handle = {
            let (ready, rx) = std::sync::mpsc::channel();
            let handle = std::thread::spawn(move || {
                win_input::run_raw_input_loop(active_input, engine_input, hwnd_store, ready);
            });
            if let Err(e) = rx
                .recv()
                .unwrap_or_else(|_| Err(std::io::Error::other("Input thread exited")))
            {
                self.typing_active.store(false, Ordering::SeqCst);
                let _ = handle.join();
                anyhow::bail!("Could not start Windows keyboard input: {e}");
            }
            handle
        };

        #[cfg(not(target_os = "windows"))]
        let input_handle = std::thread::spawn(move || {
            let _ = hwnd_store;
            info!("Daemon evdev keyboard input listener thread started");
            while active_input.load(Ordering::SeqCst) {
                let path_opt = find_keyboard_evdev_path();
                let path = match path_opt {
                    Some(p) => p,
                    None => {
                        std::thread::sleep(Duration::from_millis(500));
                        continue;
                    }
                };

                let cpath = match std::ffi::CString::new(path.to_string_lossy().as_bytes()) {
                    Ok(c) => c,
                    Err(_) => {
                        std::thread::sleep(Duration::from_millis(500));
                        continue;
                    }
                };

                let fd = unsafe { libc::open(cpath.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK) };
                if fd < 0 {
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                }

                info!("Connected evdev input stream to {}", path.display());

                let mut pollfd = libc::pollfd {
                    fd,
                    events: libc::POLLIN,
                    revents: 0,
                };

                let event_size = std::mem::size_of::<LinuxInputEvent>();
                let mut ev_buf = [0u8; 24];

                while active_input.load(Ordering::SeqCst) {
                    let poll_res = unsafe { libc::poll(&mut pollfd, 1, 25) };
                    if poll_res > 0 && (pollfd.revents & libc::POLLIN) != 0 {
                        loop {
                            let n = unsafe {
                                libc::read(fd, ev_buf.as_mut_ptr() as *mut libc::c_void, event_size)
                            };
                            if n as usize == event_size {
                                let ev: LinuxInputEvent = unsafe {
                                    std::ptr::read_unaligned(ev_buf.as_ptr() as *const LinuxInputEvent)
                                };
                                if ev.type_ == 1 && (ev.value == 1 || ev.value == 2) {
                                    if let Some(key) = find_key_by_evdev_code(ev.code) {
                                        engine_input.lock().on_key_down(
                                            key.hw_idx,
                                            key.row,
                                            key.col,
                                            key.rect.center_x(),
                                            key.rect.center_y(),
                                        );
                                    }
                                }
                            } else {
                                break;
                            }
                        }
                    } else if poll_res < 0 {
                        break;
                    }
                }

                unsafe {
                    libc::close(fd);
                }
            }
            info!("Daemon evdev keyboard input listener thread exited");
        });

        // 2. High-speed 60 FPS live frame renderer thread
        let render_handle = std::thread::spawn(move || {
            info!("Daemon Interactive Typing live stream thread active (60 FPS)");
            let mut last_instant = Instant::now();

            while active_render.load(Ordering::SeqCst) {
                let now = Instant::now();
                let dt = now.duration_since(last_instant).as_secs_f32().clamp(0.001, 0.05);
                last_instant = now;

                let frame = {
                    let mut eng = engine_render.lock();
                    let rendered = eng.update(dt);
                    let bri = bri_arc.load(Ordering::Relaxed).clamp(1, 5) as f32 / 5.0;
                    let mut scaled = [Color::BLACK; TOTAL_LEDS];
                    for i in 0..TOTAL_LEDS {
                        scaled[i] = rendered[i].scale(bri);
                    }
                    scaled
                };

                let _ = dev_clone.send_live_frame(&frame);

                let frame_dur = Duration::from_millis(16);
                let elapsed = now.elapsed();
                if elapsed < frame_dur {
                    std::thread::sleep(frame_dur - elapsed);
                }
            }
            info!("Daemon Interactive Typing live stream thread stopped cleanly");
        });

        self.typing_handle = Some(render_handle);
        self.typing_input_handle = Some(input_handle);
        Ok(())
    }

    fn start_custom_stream(&mut self) {
        if self.custom_active.load(Ordering::SeqCst) {
            return;
        }
        self.stop_factory_stream();
        self.stop_music();
        self.stop_typing();

        let dev = match self.ensure_device() {
            Ok(d) => d,
            Err(e) => {
                warn!("Cannot start custom stream without active device: {}", e);
                return;
            }
        };

        if let Err(e) = dev.enter_live_music_mode() {
            warn!("Warning initializing live frame mode for custom canvas: {}", e);
        }

        self.custom_active.store(true, Ordering::SeqCst);
        let active = Arc::clone(&self.custom_active);
        let matrix_arc = Arc::clone(&self.custom_matrix);
        let bri_arc = Arc::clone(&self.custom_brightness);
        let notify = Arc::clone(&self.custom_notify);
        let lock = Arc::clone(&self.custom_lock);
        let dev_clone = Arc::clone(&dev);

        let handle = std::thread::spawn(move || {
            info!("Daemon Custom Canvas live stream thread active (30 FPS)");
            while active.load(Ordering::SeqCst) {
                let frame = {
                    let m = matrix_arc.read();
                    let bri = bri_arc.load(Ordering::Relaxed).clamp(1, 5) as f32 / 5.0;
                    let mut scaled = [Color::BLACK; TOTAL_LEDS];
                    for i in 0..TOTAL_LEDS {
                        scaled[i] = m[i].scale(bri);
                    }
                    scaled
                };

                let _ = dev_clone.send_live_frame(&frame);

                // Wait ~30ms or wake up immediately if frame updated
                let mut guard = lock.lock();
                notify.wait_for(&mut guard, Duration::from_millis(30));
            }
            info!("Daemon Custom Canvas live stream thread stopped cleanly");
        });

        self.custom_hid_handle = Some(handle);
    }

    fn restore_lighting(&mut self) -> anyhow::Result<()> {
        self.apply_effect(&self.last_settings.clone())
    }

    fn apply_saved_state(&mut self) {
        let cat = self.persistent_config.active_category.clone();
        if cat == "canvas" || self.persistent_config.canvas.is_active {
            info!("Restoring saved Custom Canvas lighting on hardware...");
            {
                let mut m = self.custom_matrix.write();
                for (i, hex) in self.persistent_config.canvas.colors.iter().enumerate() {
                    if i < TOTAL_LEDS {
                        if let Ok(c) = Color::from_str(hex) {
                            m[i] = c;
                        }
                    }
                }
            }
            self.custom_brightness.store(self.persistent_config.canvas.brightness, Ordering::Relaxed);
            self.start_custom_stream();
        } else {
            // Use the last lighting effect until audio is explicitly started.
            if let Err(e) = self.restore_lighting() {
                warn!("Could not restore lighting: {e}");
            }
        }

    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "windows")]
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(
            windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
        );
    }

    let args = Args::parse();

    let env_filter = if args.verbose { "debug" } else { "info" };
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(env_filter)),
        )
        .init();

    info!("Starting Ajazz AK820 Max userspace driver daemon");

    let pref_mode = args.mode.as_deref().and_then(HardwareConnection::from_str_case);
    let state = Arc::new(Mutex::new(DaemonState::new(pref_mode)));

    #[cfg(unix)]
    let socket_path = args.socket.unwrap_or_else(default_socket_path);
    #[cfg(unix)]
    if socket_path.exists() {
        let _ = std::fs::remove_file(&socket_path);
    }
    #[cfg(unix)]
    if let Some(parent) = socket_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    #[cfg(unix)]
    let listener = {
        let l = UnixListener::bind(&socket_path)?;
        info!("Daemon listening on Unix socket: {}", socket_path.display());
        l
    };

    #[cfg(windows)]
    let pipe_name = args
        .socket
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(default_pipe_name);
    #[cfg(windows)]
    let mut server = {
        use tokio::net::windows::named_pipe::ServerOptions;
        let s = ServerOptions::new().first_pipe_instance(true).create(&pipe_name)?;
        info!("Daemon listening on Windows Named Pipe: {}", pipe_name);
        s
    };

    // Try initial connection
    {
        let mut st = state.lock().await;
        match st.ensure_device() {
            Ok(dev) => {
                info!(
                    "Connected to device: {} ({:?})",
                    dev.info().device_name,
                    dev.connection_mode()
                );
                st.apply_saved_state();
            }
            Err(e) => warn!("Initial device connection failed: {}. Will retry on demand.", e),
        }
    }

    let state_clone = Arc::clone(&state);

    tokio::select! {
        _ = tokio::signal::ctrl_c() => {
            info!("Received shutdown signal (Ctrl+C)");
        }
        _ = async {
            #[cfg(unix)]
            loop {
                match listener.accept().await {
                    Ok((stream, _)) => {
                        let st_ref = Arc::clone(&state_clone);
                        tokio::spawn(async move {
                            if let Err(e) = handle_client(stream, st_ref).await {
                                error!("Error handling client request: {}", e);
                            }
                        });
                    }
                    Err(e) => {
                        error!("Accept error: {}", e);
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                }
            }
            #[cfg(windows)]
            loop {
                use tokio::net::windows::named_pipe::ServerOptions;
                match server.connect().await {
                    Ok(()) => {
                        let next = match ServerOptions::new().create(&pipe_name) {
                            Ok(n) => n,
                            Err(e) => {
                                error!("Named pipe re-create error: {}", e);
                                tokio::time::sleep(Duration::from_millis(100)).await;
                                break;
                            }
                        };
                        let connected = std::mem::replace(&mut server, next);
                        let st_ref = Arc::clone(&state_clone);
                        tokio::spawn(async move {
                            if let Err(e) = handle_client(connected, st_ref).await {
                                error!("Error handling client request: {}", e);
                            }
                        });
                    }
                    Err(e) => {
                        error!("Named pipe accept error: {}", e);
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                }
            }
        } => {}
    }

    info!("Cleaning up daemon resources");
    let mut st = state.lock().await;
    st.stop_all_streaming();
    #[cfg(unix)]
    let _ = std::fs::remove_file(&socket_path);
    info!("Daemon terminated gracefully");

    Ok(())
}

async fn handle_client<S>(
    stream: S,
    state: Arc<Mutex<DaemonState>>,
) -> anyhow::Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (reader, mut writer) = tokio::io::split(stream);
    let mut lines = BufReader::new(reader).lines();

    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }

        let req: DaemonRequest = match serde_json::from_str(&line) {
            Ok(r) => r,
            Err(e) => {
                let resp = DaemonResponse::Error {
                    message: format!("Malformed JSON request: {}", e),
                };
                let mut data = serde_json::to_vec(&resp)?;
                data.push(b'\n');
                writer.write_all(&data).await?;
                continue;
            }
        };

        let resp = process_request(req, &state).await;
        let mut out = serde_json::to_vec(&resp)?;
        out.push(b'\n');
        writer.write_all(&out).await?;
    }

    Ok(())
}

async fn process_request(req: DaemonRequest, state: &Arc<Mutex<DaemonState>>) -> DaemonResponse {
    let mut st = state.lock().await;

    match req {
        DaemonRequest::Ping => DaemonResponse::Pong,

        DaemonRequest::GetMusicFrame => {
            if st.music_active.load(Ordering::SeqCst) {
                if let Some(frame) = st.music_frame.read().as_ref() {
                    return DaemonResponse::MusicFrame {
                        colors: frame.colors.to_vec(),
                        levels: frame.levels,
                        bass: frame.bass,
                        beat: frame.beat,
                        dynamics: frame.dynamics,
                    };
                }
            }
            DaemonResponse::Error { message: "No active music frame".into() }
        }

        DaemonRequest::GetStatus => {
            if st.music_active.load(Ordering::SeqCst)
                || st.custom_active.load(Ordering::SeqCst)
                || st.typing_active.load(Ordering::SeqCst)
                || st.factory_stream.as_ref().is_some_and(|stream| !stream.worker.is_finished())
            {
                // Polling interrupts live RGB. No battery reading is available here.
                let unavailable = DeviceStatus {
                    battery_percentage: None,
                    power_state: PowerState::Unknown,
                    is_charging: false,
                    raw: vec![],
                };
                return DaemonResponse::Status(unavailable);
            }
            match st.ensure_device() {
                Ok(dev) => match dev.status() {
                    Ok(status) => DaemonResponse::Status(status),
                    Err(e) => {
                        st.device = None;
                        DaemonResponse::Error {
                            message: format!("Failed to read status: {}", e),
                        }
                    }
                },
                Err(e) => DaemonResponse::Error {
                    message: format!("Device not connected: {}", e),
                },
            }
        }

        DaemonRequest::GetDevices => {
            let devs = ajazz_hid::enumerate_devices();
            DaemonResponse::Devices(devs)
        }

        DaemonRequest::SetMode { mode, device } => {
            // The render thread owns the previous device handle.
            let resume_effect = st.typing_active.load(Ordering::SeqCst) || st.factory_stream.is_some();
            st.stop_factory_stream();
            st.stop_typing();
            st.set_mode_preference(&mode, device);
            if resume_effect {
                if let Err(e) = st.restore_lighting() {
                    return DaemonResponse::Error {
                        message: format!("Failed to resume lighting: {e}"),
                    };
                }
            }
            match st.ensure_device() {
                Ok(dev) => DaemonResponse::Ok {
                    message: format!(
                        "Switched to {} on {} (mode: {:?})",
                        dev.info().device_name,
                        dev.info().devnode,
                        dev.connection_mode()
                    ),
                },
                Err(e) => DaemonResponse::Error {
                    message: format!("Failed to connect under mode '{}': {}", mode, e),
                },
            }
        }

        DaemonRequest::SetEffect {
            mode,
            brightness,
            speed,
            direction,
            color,
        } => {
            let effect_mode = match EffectMode::from_name(&mode) {
                Some(m) => m,
                None => {
                    return DaemonResponse::Error {
                        message: format!("Unknown effect mode: {}", mode),
                    };
                }
            };

            let dir = match direction.as_deref() {
                Some("left") => Direction::Left,
                _ => Direction::Right,
            };

            let (palette, custom_c) = if let Some(c_str) = color {
                if let Ok(c) = Color::from_str(&c_str) {
                    (PaletteColor::Rainbow, Some(c))
                } else {
                    (PaletteColor::Rainbow, None)
                }
            } else {
                (PaletteColor::Rainbow, None)
            };

            let bri = brightness.unwrap_or(5);
            let spd = speed.unwrap_or(4);

            let settings = EffectSettings {
                mode: effect_mode,
                brightness: bri,
                speed: spd,
                direction: dir,
                palette_color: palette,
                custom_color: custom_c,
            };

            if let Err(e) = st.apply_effect(&settings) {
                st.device = None;
                return DaemonResponse::Error {
                    message: format!("Failed to set effect: {e}"),
                };
            }
            st.last_settings = settings.clone();
            st.persistent_config.active_category = "effect".to_string();
            st.persistent_config.canvas.is_active = false;
            st.persistent_config.lighting = settings.clone().into();
            let _ = st.persistent_config.save();

            DaemonResponse::Ok {
                message: match effect_mode.to_typing_mode() {
                    Some(mode) => format!("Activated interactive typing effect: {}", mode.name()),
                    None if effect_mode.needs_factory_stream() => {
                        format!("Streaming {} lighting", effect_mode.name())
                    }
                    None => format!("Set hardware effect to {:?}", effect_mode),
                },
            }
        }

        DaemonRequest::SetStatic { color } => {
            st.stop_all_streaming();
            let c = match Color::from_str(&color) {
                Ok(c) => c,
                Err(e) => {
                    return DaemonResponse::Error {
                        message: format!("Invalid color '{}': {}", color, e),
                    };
                }
            };

            let settings = EffectSettings {
                mode: EffectMode::Static,
                brightness: 5,
                speed: 4,
                direction: Direction::Right,
                palette_color: PaletteColor::Rainbow,
                custom_color: Some(c),
            };
            st.last_settings = settings.clone();
            st.persistent_config.active_category = "effect".to_string();
            st.persistent_config.canvas.is_active = false;
            st.persistent_config.lighting = settings.clone().into();
            let _ = st.persistent_config.save();

            match st.ensure_device() {
                Ok(dev) => match dev.set_lighting(&settings) {
                    Ok(_) => DaemonResponse::Ok {
                        message: format!("Set static color to {}", c),
                    },
                    Err(e) => {
                        st.device = None;
                        DaemonResponse::Error {
                            message: format!("Failed to set static color: {}", e),
                        }
                    }
                },
                Err(e) => DaemonResponse::Error {
                    message: format!("Device not connected: {}", e),
                },
            }
        }

        DaemonRequest::StartMusic {
            style,
            color,
            palette,
            color_mode,
            sensitivity,
            noise_gate,
            decay,
            peak_hold,
            source,
            fps,
            morph_speed,
        } => {
            let vis_style = VisualizerStyle::from_name(&style).unwrap_or(VisualizerStyle::Spectrum);
            let parsed_color_mode = if let Some(ref cm_str) = color_mode {
                ColorMode::from_name(cm_str).unwrap_or(ColorMode::Palette(ColorPalette::StockClassic))
            } else if let Some(ref p_str) = palette {
                ColorMode::Palette(ColorPalette::from_name(p_str).unwrap_or(ColorPalette::StockClassic))
            } else if let Some(ref c_str) = color {
                if let Ok(c) = Color::from_str(c_str) {
                    ColorMode::CustomGradient {
                        base: c.scale(0.3),
                        peak: c,
                    }
                } else {
                    ColorMode::Palette(ColorPalette::StockClassic)
                }
            } else {
                ColorMode::Palette(ColorPalette::StockClassic)
            };

            let sens = sensitivity.unwrap_or(1.2).clamp(0.1, 5.0);
            let gate = noise_gate.unwrap_or(0.04).clamp(0.0, 0.4);
            let decay_spd = decay.unwrap_or(2.8).clamp(1.0, 6.0);
            let pk_hold = peak_hold.unwrap_or(true);
            let target_fps = fps.unwrap_or(60).clamp(10, 90);
            let morph = morph_speed.unwrap_or(1.5).clamp(0.1, 5.0);

            let audio_src = match source.as_deref() {
                Some("mic") | Some("microphone") => AudioSource::Microphone,
                Some("system") | Some("loopback") | Some("desktop") => AudioSource::SystemLoopback,
                Some(name) => AudioSource::Custom(name.to_string()),
                None => AudioSource::SystemLoopback,
            };

            // Save persistent config
            st.persistent_config.active_category = "music".to_string();
            st.persistent_config.canvas.is_active = false;
            st.persistent_config.music.style = style.clone();
            if let Some(ref cm) = color_mode {
                st.persistent_config.music.color_mode = cm.clone();
            }
            st.persistent_config.music.sensitivity = sens;
            st.persistent_config.music.noise_gate = gate;
            st.persistent_config.music.decay_speed = decay_spd;
            st.persistent_config.music.peak_hold = pk_hold;
            st.persistent_config.music.target_fps = target_fps;
            st.persistent_config.music.morph_speed = morph;
            st.persistent_config.music.audio_source = audio_src.name().to_string();
            let _ = st.persistent_config.save();

            // HOT-RELOAD CHECK: If already active and source is identical, update config in-place immediately without stopping!
            if st.music_active.load(Ordering::SeqCst) && *st.music_source.read() == audio_src {
                {
                    let mut cfg = st.music_config.write();
                    cfg.style = vis_style;
                    cfg.color_mode = parsed_color_mode.clone();
                    cfg.sensitivity = sens;
                    cfg.noise_gate = gate;
                    cfg.decay_speed = decay_spd;
                    cfg.peak_hold = pk_hold;
                    cfg.fps = target_fps;
                    cfg.morph_speed = morph;
                }
                return DaemonResponse::Ok {
                    message: format!("Instant hot-reload: style {:?}, mode {}", vis_style, parsed_color_mode.name()),
                };
            }

            // Otherwise, start or restart capture stream
            st.stop_all_streaming();
            *st.music_source.write() = audio_src.clone();
            {
                let mut cfg = st.music_config.write();
                cfg.style = vis_style;
                cfg.color_mode = parsed_color_mode;
                cfg.sensitivity = sens;
                cfg.noise_gate = gate;
                cfg.decay_speed = decay_spd;
                cfg.peak_hold = pk_hold;
                cfg.fps = target_fps;
                cfg.morph_speed = morph;
            }

            let dev = match st.ensure_device() {
                Ok(d) => d,
                Err(e) => {
                    return DaemonResponse::Error {
                        message: format!("Device unavailable: {}", e),
                    };
                }
            };

            if let Err(e) = dev.enter_live_music_mode() {
                warn!("Device live mode initialization warning: {}", e);
            }

            *st.music_frame.write() = None;
            let music_frame = Arc::clone(&st.music_frame);
            st.music_active.store(true, Ordering::SeqCst);
            let active_flag = Arc::clone(&st.music_active);
            let active_flag_hid = Arc::clone(&st.music_active);
            let dev_clone = Arc::clone(&dev);
            let config_clone = Arc::clone(&st.music_config);
            let trigger_clone = Arc::clone(&st.music_action_trigger);

            // Single-slot conflated frame buffer: audio thread overwrites latest, HID writer grabs freshest
            let latest_frame: Arc<(parking_lot::Mutex<Option<[Color; TOTAL_LEDS]>>, parking_lot::Condvar)> =
                Arc::new((parking_lot::Mutex::new(None), parking_lot::Condvar::new()));
            let latest_frame_producer = Arc::clone(&latest_frame);
            let latest_frame_consumer = Arc::clone(&latest_frame);

            // Dedicated Zero-Latency Hardware HID Writer Thread
            let hid_handle = std::thread::spawn(move || {
                info!("Hardware HID Writer thread active (Latest-Frame-Wins)");
                while active_flag_hid.load(Ordering::SeqCst) {
                    let frame_opt = {
                        let (lock, cvar) = &*latest_frame_consumer;
                        let mut slot = lock.lock();
                        while slot.is_none() && active_flag_hid.load(Ordering::SeqCst) {
                            cvar.wait_for(&mut slot, Duration::from_millis(25));
                        }
                        slot.take() // Grab newest frame, drop any backlog!
                    };

                    if let Some(frame) = frame_opt {
                        let _ = dev_clone.send_live_frame(&frame);
                    }
                }
                info!("Hardware HID Writer thread stopped cleanly");
            });

            // Audio Capture & Visualizer Loop Thread
            let handle = std::thread::spawn(move || {
                info!("Daemon Audio Capture & Visualizer Engine started");
                let capture = match AudioCapture::new(Some(audio_src)) {
                    Ok(c) => c,
                    Err(e) => {
                        error!("Failed to initialize audio capture: {}", e);
                        active_flag.store(false, Ordering::SeqCst);
                        return;
                    }
                };

                let mut reaction_tap = capture.tap();
                let mut reaction_pcm = Vec::with_capacity(capture.sample_rate() as usize / 20);
                let init_cfg = config_clone.read().clone();
                let mut reaction = ReactionAnalyzer::new(
                    capture.sample_rate(),
                    init_cfg.sensitivity,
                    init_cfg.noise_gate,
                );
                let mut analyzer = SpectrumAnalyzer::new(capture.sample_rate(), init_cfg.sensitivity);
                analyzer.set_noise_gate(init_cfg.noise_gate);
                analyzer.set_decay_speed(init_cfg.decay_speed);
                analyzer.set_peak_hold(init_cfg.peak_hold);

                let mut renderer = MusicRenderer::with_config(init_cfg);

                let mut last_instant = Instant::now();

                while active_flag.load(Ordering::SeqCst) {
                    let start = Instant::now();
                    let dt = last_instant.elapsed().as_secs_f32().max(0.001);
                    last_instant = start;

                    // Sync in-memory hot-reloaded config (<1ms response!)
                    let target_fps = {
                        let cfg = config_clone.read();
                        analyzer.set_sensitivity(cfg.sensitivity);
                        analyzer.set_noise_gate(cfg.noise_gate);
                        analyzer.set_decay_speed(cfg.decay_speed);
                        analyzer.set_peak_hold(cfg.peak_hold);
                        reaction.set_params(cfg.sensitivity, cfg.noise_gate);
                        renderer.config.style = cfg.style;
                        renderer.config.color_mode = cfg.color_mode.clone();
                        renderer.config.morph_speed = cfg.morph_speed;
                        cfg.fps
                    };

                    // Check action triggers
                    let action = trigger_clone.swap(0, Ordering::Relaxed);
                    if action == 1 {
                        renderer.shuffle_zone_gradient();
                    } else if action == 2 {
                        renderer.reroll_mosaic();
                    }

                    let features = match reaction_tap.read_new_status(&mut reaction_pcm) {
                        ajazz_audio::capture::TapStatus::Ok => {
                            if reaction_pcm.is_empty() {
                                reaction.advance_clock(dt)
                            } else {
                                reaction.process_features(&reaction_pcm)
                            }
                        }
                        ajazz_audio::capture::TapStatus::Silence => {
                            reaction.decay_silence(dt);
                            reaction.process_features(&[])
                        }
                        ajazz_audio::capture::TapStatus::Discontinuity => {
                            reaction.soft_reset();
                            reaction.process_features(&reaction_pcm)
                        }
                    };
                    analyzer.sync_features(features);

                    let pcm = capture.read_latest(FFT_SIZE);
                    if !pcm.is_empty() {
                        analyzer.update_with_dt(&pcm, dt);
                    }

                    let frame = renderer.render(&analyzer, dt);
                    *music_frame.write() = Some(MusicFrame {
                        colors: frame,
                        levels: analyzer.levels(),
                        bass: analyzer.bass,
                        beat: analyzer.beat_detected,
                        dynamics: analyzer.dynamics,
                    });

                    // Overwrite single-slot buffer for HID writer thread
                    {
                        let (lock, cvar) = &*latest_frame_producer;
                        let mut slot = lock.lock();
                        *slot = Some(frame);
                        cvar.notify_one();
                    }

                    let frame_dur = Duration::from_micros((1_000_000 / target_fps as u64).max(11_111));
                    let elapsed = start.elapsed();
                    if elapsed < frame_dur {
                        std::thread::sleep(frame_dur - elapsed);
                    }
                }

                info!("Daemon Audio Capture thread exited");
            });

            st.music_handle = Some(handle);
            st.music_hid_handle = Some(hid_handle);
            DaemonResponse::Ok {
                message: format!("Started music visualization (style: {:?})", vis_style),
            }
        }

        DaemonRequest::StopMusic => {
            st.stop_music();
            if let Err(e) = st.restore_lighting() {
                return DaemonResponse::Error {
                    message: format!("Failed to restore lighting: {e}"),
                };
            }
            st.persistent_config.active_category = "effect".to_string();
            let _ = st.persistent_config.save();
            DaemonResponse::Ok {
                message: "Music visualization stopped".to_string(),
            }
        }

        DaemonRequest::ShuffleMusicZones => {
            st.music_action_trigger.store(1, Ordering::Relaxed);
            DaemonResponse::Ok {
                message: "Shuffled zone gradients".into(),
            }
        }

        DaemonRequest::RerollMusicMosaic => {
            st.music_action_trigger.store(2, Ordering::Relaxed);
            DaemonResponse::Ok {
                message: "Re-rolled static mosaic colors".into(),
            }
        }

        DaemonRequest::SetCustomKey { key, color } => {
            let c = match Color::from_str(&color) {
                Ok(c) => c,
                Err(e) => {
                    return DaemonResponse::Error {
                        message: format!("Invalid color: {}", e),
                    };
                }
            };

            let key_opt = find_key_by_name(&key);
            match key_opt {
                Some(k) => {
                    {
                        let mut m = st.custom_matrix.write();
                        m[k.hw_idx] = c;
                    }
                    st.start_custom_stream();
                    st.custom_notify.notify_all();

                    st.persistent_config.active_category = "canvas".to_string();
                    st.persistent_config.canvas.is_active = true;
                    let current_colors: Vec<String> = st.custom_matrix.read().iter().map(|c| c.to_hex()).collect();
                    st.persistent_config.canvas.colors = current_colors;
                    let _ = st.persistent_config.save();

                    DaemonResponse::Ok {
                        message: format!("Set key '{}' to {}", k.label, c),
                    }
                }
                None => DaemonResponse::Error {
                    message: format!("Unknown key: '{}'", key),
                },
            }
        }

        DaemonRequest::SetCustomMatrix { colors, brightness } => {
            let bri = brightness.unwrap_or(5);
            st.custom_brightness.store(bri, Ordering::Relaxed);
            {
                let mut m = st.custom_matrix.write();
                for (i, c_str) in colors.iter().enumerate() {
                    if i < TOTAL_LEDS {
                        if let Ok(c) = Color::from_str(c_str) {
                            m[i] = c;
                        }
                    }
                }
            }
            st.start_custom_stream();
            st.custom_notify.notify_all();

            st.persistent_config.active_category = "canvas".to_string();
            st.persistent_config.canvas.is_active = true;
            st.persistent_config.canvas.brightness = bri;
            st.persistent_config.canvas.colors = colors;
            let _ = st.persistent_config.save();

            DaemonResponse::Ok {
                message: "Custom matrix saved and applied to hardware".to_string(),
            }
        }

        DaemonRequest::UpdateCustomLive { colors, brightness } => {
            let bri = brightness.unwrap_or(5);
            st.custom_brightness.store(bri, Ordering::Relaxed);
            {
                let mut m = st.custom_matrix.write();
                for (i, c_str) in colors.iter().enumerate() {
                    if i < TOTAL_LEDS {
                        if let Ok(c) = Color::from_str(c_str) {
                            m[i] = c;
                        }
                    }
                }
            }
            st.start_custom_stream();
            st.custom_notify.notify_all();

            st.persistent_config.active_category = "canvas".to_string();
            st.persistent_config.canvas.is_active = true;
            st.persistent_config.canvas.brightness = bri;
            st.persistent_config.canvas.colors = colors;
            let _ = st.persistent_config.save();

            DaemonResponse::Ok {
                message: "Live custom matrix updated (<1ms latency)".to_string(),
            }
        }

        DaemonRequest::Board(request) => {
            use ajazz_hid::board::BoardRequest;
            let show = matches!(request, BoardRequest::ShowPaint);
            let applying = matches!(request, BoardRequest::Apply { .. });
            if show { st.stop_all_streaming(); }
            match st.ensure_device().and_then(|dev| dev.board(request)) {
                Ok(board) => {
                    if applying {
                        st.persistent_config.device.sleep_minutes = (board.sleep_secs / 60) as u8;
                        st.persistent_config.device.sleep_extra_30s = board.sleep_secs % 60 == 30;
                        st.persistent_config.device.debounce_ms = board.debounce;
                        let _ = st.persistent_config.save();
                    }
                    DaemonResponse::Board(board)
                }
                Err(e) => DaemonResponse::Error { message: e.to_string() },
            }
        }
        DaemonRequest::GetConfig => {
            DaemonResponse::Config(st.persistent_config.clone())
        }

        DaemonRequest::SetSleep { minutes } => {
            match st.ensure_device() {
                Ok(dev) => match dev.set_sleep_timeout(minutes) {
                    Ok(_) => {
                        st.persistent_config.device.sleep_minutes = minutes;
                        st.persistent_config.device.sleep_extra_30s = false;
                        let _ = st.persistent_config.save();
                        DaemonResponse::Ok { message: format!("Set sleep timeout to {} min", minutes) }
                    }
                    Err(e) => {
                        st.device = None;
                        DaemonResponse::Error {
                            message: format!("Failed to set sleep timeout: {}", e),
                        }
                    }
                },
                Err(e) => DaemonResponse::Error {
                    message: format!("Device not connected: {}", e),
                },
            }
        }

        DaemonRequest::Shutdown => {
            st.stop_all_streaming();
            std::process::exit(0);
        }
    }
}

#[cfg(test)]
#[test]
fn restored_typing_effect_updates_the_live_engine() {
    let mut st = DaemonState::new(None);
    // Simulate an existing stream so no physical device or input listener is needed.
    st.typing_active.store(true, Ordering::SeqCst);
    st.last_settings.mode = EffectMode::TypingShockwave;
    st.last_settings.brightness = 3;
    st.restore_lighting().unwrap();
    assert_eq!(st.typing_brightness.load(Ordering::Relaxed), 3);
    let mut engine = st.typing_engine.lock();
    assert_eq!(engine.mode, TypingMode::ShockwaveRipple);
    let key = find_key_by_name("a").unwrap();
    engine.on_key_down(
        key.hw_idx,
        key.row,
        key.col,
        key.rect.center_x(),
        key.rect.center_y(),
    );
    assert_ne!(engine.update(0.016)[key.hw_idx], Color::BLACK);
}

#[cfg(test)]
#[tokio::test]
async fn missing_keyboard_does_not_acknowledge_or_save_typing_effect() {
    let mut st = DaemonState::new(None);
    st.devnode_override = Some("nonexistent-test-device".into());
    let saved = st.persistent_config.clone();
    let state = Arc::new(Mutex::new(st));
    let request = DaemonRequest::SetEffect {
        mode: "typing-splash".into(),
        brightness: Some(3),
        speed: None,
        direction: None,
        color: None,
    };
    assert!(matches!(
        process_request(request, &state).await,
        DaemonResponse::Error { .. }
    ));
    let st = state.lock().await;
    assert!(!st.typing_active.load(Ordering::SeqCst));
    assert_eq!(st.persistent_config, saved);
}

#[cfg(test)]
#[tokio::test]
async fn music_preview_exposes_only_the_active_stream() {
    let st = DaemonState::new(None);
    *st.music_frame.write() = Some(MusicFrame {
        colors: [Color::MAGENTA; TOTAL_LEDS],
        levels: [0.25; ajazz_audio::AUDIO_BANDS],
        bass: 0.75,
        beat: true,
        dynamics: ajazz_audio::spectrum::Dynamics { bands: [0.5; ajazz_audio::AUDIO_BANDS], hit: 0.9 },
    });
    let active = Arc::clone(&st.music_active);
    let state = Arc::new(Mutex::new(st));
    active.store(true, Ordering::SeqCst);
    let response = process_request(DaemonRequest::GetMusicFrame, &state).await;
    let json = serde_json::to_value(response).unwrap();
    assert_eq!(json["status"], "MusicFrame");
    assert_eq!(json["data"]["colors"], serde_json::json!(vec![Color::MAGENTA; TOTAL_LEDS]));
    assert_eq!(json["data"]["levels"][0], 0.25);
    assert_eq!(json["data"]["bass"], 0.75);
    assert_eq!(json["data"]["beat"], true);
    assert_eq!(json["data"]["dynamics"]["bands"][0], 0.5);

    active.store(false, Ordering::SeqCst);
    assert!(matches!(
        process_request(DaemonRequest::GetMusicFrame, &state).await,
        DaemonResponse::Error { .. }
    ));
}
