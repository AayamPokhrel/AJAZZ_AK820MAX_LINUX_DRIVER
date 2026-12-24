use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
#[cfg(target_os = "linux")]
use libpulse_binding::def::BufferAttr;
#[cfg(target_os = "linux")]
use libpulse_binding::sample::{Format, Spec};
#[cfg(target_os = "linux")]
use libpulse_binding::stream::Direction;
#[cfg(target_os = "linux")]
use libpulse_simple_binding::Simple;
use serde::{Deserialize, Serialize};
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
#[cfg(target_os = "linux")]
use std::thread::{self, JoinHandle};
use thiserror::Error;
use tracing::{error, info, warn};

#[derive(Error, Debug)]
pub enum AudioError {
    #[error("no audio device available")]
    NoDevice,
    #[error("failed to get default stream config: {0}")]
    DefaultConfig(#[from] cpal::DefaultStreamConfigError),
    #[error("failed to build input stream: {0}")]
    BuildStream(#[from] cpal::BuildStreamError),
    #[error("failed to play input stream: {0}")]
    PlayStream(#[from] cpal::PlayStreamError),
    #[error("device error: {0}")]
    Device(#[from] cpal::DevicesError),
    #[cfg(target_os = "linux")]
    #[error("PulseAudio/PipeWire error: {0}")]
    Pulse(String),
    #[error("WASAPI loopback error: {0}")]
    Loopback(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AudioSource {
    /// System Desktop Audio Output Loopback (PulseAudio/PipeWire monitor on Linux, WASAPI loopback on Windows)
    SystemLoopback,
    /// Default Physical Microphone Input
    Microphone,
    /// Named monitor, loopback, or input device
    Custom(String),
}

impl AudioSource {
    pub fn name(&self) -> &str {
        match self {
            Self::SystemLoopback => "System Desktop Audio (Loopback)",
            Self::Microphone => "Microphone",
            Self::Custom(s) => s.as_str(),
        }
    }
}

impl Default for AudioSource {
    fn default() -> Self {
        Self::SystemLoopback
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioSourceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
    pub is_loopback: bool,
}

enum BackendHandle {
    #[cfg(target_os = "linux")]
    Pulse {
        _running: Arc<AtomicBool>,
        _thread: Option<JoinHandle<()>>,
    },
    #[allow(dead_code)]
    Cpal(cpal::Stream),
}

struct SampleBuffer {
    samples: Vec<f32>,
    last_input: Instant,
    received: u64,
    retain: usize,
}

impl SampleBuffer {
    fn new(capacity: usize) -> Self {
        Self {
            samples: Vec::with_capacity(capacity),
            last_input: Instant::now(),
            received: 0,
            retain: 0,
        }
    }

    fn latest(&mut self, count: usize) -> Vec<f32> {
        // WASAPI loopback (especially over Bluetooth) can pause callbacks briefly.
        // Only treat extended stalls (>250ms) as silence so transient jitter doesn't wipe history.
        if self.last_input.elapsed() > Duration::from_millis(250) {
            self.samples.clear();
            return vec![0.; count];
        }
        let start = self.samples.len().saturating_sub(count.max(self.retain));
        self.samples.drain(..start);
        self.samples[self.samples.len().saturating_sub(count)..].to_vec()
    }
}

/// Outcome of reading new samples from an `AudioTap`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapStatus {
    /// Delivered all unread samples without loss.
    Ok,
    /// Capture paused briefly (true silence / playback stopped).
    Silence,
    /// Consumer stalled past the ring retention window and samples were dropped.
    Discontinuity,
}

/// An independent cursor into the capture used for the keyboard. Reading it
/// never drains samples from the renderer or opens a second audio device.
#[derive(Clone)]
pub struct AudioTap {
    buffer: Arc<Mutex<SampleBuffer>>,
    cursor: u64,
    pub sample_rate: u32,
}

impl AudioTap {
    /// Skip stale audio only after a major stall (>250ms). Return true on a discontinuity.
    pub fn read_new(&mut self, out: &mut Vec<f32>) -> bool {
        self.read_new_status(out) != TapStatus::Ok
    }

    /// Read unread samples while distinguishing true silence from a dropped-sample stall.
    pub fn read_new_status(&mut self, out: &mut Vec<f32>) -> TapStatus {
        out.clear();
        let buffer = self.buffer.lock().unwrap();
        let unread = buffer.received.saturating_sub(self.cursor) as usize;
        self.cursor = buffer.received;
        if buffer.last_input.elapsed() > Duration::from_millis(250) {
            return TapStatus::Silence;
        }
        let max_catchup = self.sample_rate as usize / 4; // 250ms tolerates BT/WASAPI jitter
        let count = unread.min(buffer.samples.len()).min(max_catchup);
        out.extend_from_slice(&buffer.samples[buffer.samples.len() - count..]);
        if count != unread {
            TapStatus::Discontinuity
        } else {
            TapStatus::Ok
        }
    }
}

pub struct AudioCapture {
    _handle: BackendHandle,
    sample_buffer: Arc<Mutex<SampleBuffer>>,
    sample_rate: u32,
    source_name: String,
}

impl AudioCapture {
    /// Create new audio capture. Defaults to System Desktop Audio Loopback.
    pub fn new(source: Option<AudioSource>) -> Result<Self, AudioError> {
        let src = source.unwrap_or(AudioSource::SystemLoopback);
        match src {
            AudioSource::SystemLoopback => Self::init_system_loopback(None),
            AudioSource::Microphone => {
                info!("Initializing Physical Microphone input via CPAL...");
                Self::init_cpal(None)
            }
            AudioSource::Custom(ref target) => {
                if target.eq_ignore_ascii_case("system") || target.eq_ignore_ascii_case("loopback") {
                    Self::init_system_loopback(None)
                } else if target.eq_ignore_ascii_case("mic") || target.eq_ignore_ascii_case("microphone") {
                    Self::init_cpal(None)
                } else {
                    Self::init_system_loopback_exact(target).or_else(|_| Self::init_cpal(Some(target)))
                }
            }
        }
    }

    fn init_system_loopback(device_name: Option<&str>) -> Result<Self, AudioError> {
        #[cfg(target_os = "linux")]
        {
            let target = device_name.unwrap_or("@DEFAULT_MONITOR@");
            info!("Initializing System Desktop Audio Loopback ({})...", target);
            match Self::init_pulse_loopback(Some(target)) {
                Ok(cap) => Ok(cap),
                Err(e) => {
                    warn!(
                        "Could not connect to {} ({}). Falling back to CPAL default input...",
                        target, e
                    );
                    Self::init_cpal(None)
                }
            }
        }
        #[cfg(target_os = "windows")]
        {
            info!("Initializing Windows WASAPI System Desktop Audio Loopback...");
            match Self::init_wasapi_loopback(device_name) {
                Ok(cap) => Ok(cap),
                Err(e) => {
                    warn!(
                        "Could not initialize WASAPI loopback ({}). Falling back to CPAL default input...",
                        e
                    );
                    Self::init_cpal(None)
                }
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            Self::init_cpal(device_name)
        }
    }

    fn init_system_loopback_exact(target: &str) -> Result<Self, AudioError> {
        #[cfg(target_os = "linux")]
        {
            Self::init_pulse_loopback(Some(target))
        }
        #[cfg(target_os = "windows")]
        {
            Self::init_wasapi_loopback(Some(target))
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            Self::init_cpal(Some(target))
        }
    }

    #[cfg(target_os = "linux")]
    fn init_pulse_loopback(device_name: Option<&str>) -> Result<Self, AudioError> {
        let sample_rate = 44100;
        let spec = Spec {
            format: Format::S16NE,
            channels: 1,
            rate: sample_rate,
        };

        if !spec.is_valid() {
            return Err(AudioError::Pulse("Invalid sample spec for PulseAudio".into()));
        }

        // Configure ultra-low-latency buffer attributes (~11.6ms fragment size, small max buffer)
        let buffer_attr = BufferAttr {
            maxlength: 2048 * 2, // ~46ms max buffer length
            tlength: u32::MAX,
            prebuf: u32::MAX,
            minreq: u32::MAX,
            fragsize: 512 * 2, // ~11.6ms low-latency fragment
        };

        let dev_str = device_name.unwrap_or("@DEFAULT_MONITOR@");
        let simple = Simple::new(
            None,
            "ajazz-ak820-visualizer",
            Direction::Record,
            Some(dev_str),
            "Desktop System Audio Loopback",
            &spec,
            None,
            Some(&buffer_attr),
        )
        .map_err(|e| AudioError::Pulse(format!("Simple::new error: {}", e)))?;

        let sample_buffer = Arc::new(Mutex::new(SampleBuffer::new(4096)));
        let buf_clone = Arc::clone(&sample_buffer);
        let running = Arc::new(AtomicBool::new(true));
        let running_clone = Arc::clone(&running);

        let thread_handle = thread::Builder::new()
            .name("ajazz-pulse-loopback".into())
            .spawn(move || {
                let mut chunk = [0i16; 512];
                let byte_len = chunk.len() * 2;
                while running_clone.load(Ordering::Relaxed) {
                    let slice = unsafe {
                        std::slice::from_raw_parts_mut(chunk.as_mut_ptr() as *mut u8, byte_len)
                    };
                    match simple.read(slice) {
                        Ok(()) => {
                            let mut buffer = buf_clone.lock().unwrap();
                            buffer.last_input = Instant::now();
                            buffer.received += chunk.len() as u64;
                            let keep = buffer.retain.max(2048);
                            let buf = &mut buffer.samples;
                            for &s in &chunk {
                                buf.push(s as f32 / 32768.0);
                            }
                            if buf.len() > keep + 2048 {
                                let drain_len = buf.len() - keep;
                                buf.drain(0..drain_len);
                            }
                        }
                        Err(e) => {
                            error!("PulseAudio loopback read error: {}", e);
                            thread::sleep(std::time::Duration::from_millis(15));
                        }
                    }
                }
            })
            .map_err(|e| AudioError::Pulse(format!("Failed to spawn loopback thread: {}", e)))?;

        let dev_display = if dev_str == "@DEFAULT_MONITOR@" {
            "System Desktop Audio Output (Monitor Loopback)".to_string()
        } else {
            format!("System Monitor Loopback ({})", dev_str)
        };

        info!("Successfully active: {}", dev_display);

        Ok(Self {
            _handle: BackendHandle::Pulse {
                _running: running,
                _thread: Some(thread_handle),
            },
            sample_buffer,
            sample_rate,
            source_name: dev_display,
        })
    }

    #[cfg(target_os = "windows")]
    fn init_wasapi_loopback(device_name: Option<&str>) -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = if let Some(target) = device_name {
            let needle = target.to_lowercase();
            let mut found = None;
            for dev in host.output_devices()? {
                if let Ok(name) = dev.name() {
                    if name.to_lowercase().contains(&needle) {
                        found = Some(dev);
                        break;
                    }
                }
            }
            found.ok_or_else(|| AudioError::Loopback(format!("output device '{}' not found", target)))?
        } else {
            host.default_output_device()
                .ok_or_else(|| AudioError::Loopback("no default Windows audio output device".into()))?
        };

        let dev_name = device.name().unwrap_or_else(|_| "Default Output".to_string());
        let config = device.default_output_config()?;
        let display_name = format!("System Desktop Audio Loopback ({})", dev_name);
        info!("WASAPI loopback capturing from output device: {}", dev_name);
        Self::start_cpal_capture(device, config, display_name)
    }

    fn init_cpal(device_name: Option<&str>) -> Result<Self, AudioError> {
        let host = cpal::default_host();
        let device = if let Some(target) = device_name {
            let mut found = None;
            for dev in host.input_devices()? {
                if let Ok(name) = dev.name() {
                    if name.to_lowercase().contains(&target.to_lowercase()) {
                        found = Some(dev);
                        break;
                    }
                }
            }
            found.ok_or(AudioError::NoDevice)?
        } else {
            host.default_input_device().ok_or(AudioError::NoDevice)?
        };

        let device_name_str = device.name().unwrap_or_else(|_| "unknown".to_string());
        info!("CPAL capturing from device: {}", device_name_str);

        let config = device.default_input_config()?;
        Self::start_cpal_capture(device, config, format!("Microphone ({})", device_name_str))
    }

    fn start_cpal_capture(
        device: cpal::Device,
        config: cpal::SupportedStreamConfig,
        source_name: String,
    ) -> Result<Self, AudioError> {
        let sample_rate = config.sample_rate().0;
        let channels = config.channels().max(1) as usize;

        let sample_buffer = Arc::new(Mutex::new(SampleBuffer::new(16384)));
        let buf_clone = Arc::clone(&sample_buffer);

        let err_fn = |err| {
            error!("Audio stream error: {}", err);
        };

        let keep_max = (sample_rate as usize / 2).max(16384);
        let trim_at = keep_max + 16384;
        let push_samples = move |buffer: &mut SampleBuffer, iter: &mut dyn Iterator<Item = f32>| {
            buffer.last_input = Instant::now();
            let buf = &mut buffer.samples;
            let previous = buf.len();
            buf.extend(iter);
            buffer.received += (buf.len() - previous) as u64;
            if buf.len() > trim_at {
                let drain_len = buf.len() - keep_max;
                buf.drain(0..drain_len);
            }
        };

        let stream = match config.sample_format() {
            cpal::SampleFormat::F32 => device.build_input_stream(
                &config.into(),
                move |data: &[f32], _| {
                    let mut buf = buf_clone.lock().unwrap();
                    if channels > 1 {
                        let mut mono = data
                            .chunks_exact(channels)
                            .map(|chunk| chunk.iter().sum::<f32>() / channels as f32);
                        push_samples(&mut buf, &mut mono);
                    } else {
                        let mut mono = data.iter().copied();
                        push_samples(&mut buf, &mut mono);
                    }
                },
                err_fn,
                None,
            )?,
            cpal::SampleFormat::I16 => device.build_input_stream(
                &config.into(),
                move |data: &[i16], _| {
                    let mut buf = buf_clone.lock().unwrap();
                    if channels > 1 {
                        let mut mono = data.chunks_exact(channels).map(|chunk| {
                            chunk.iter().map(|&s| s as f32 / 32768.0).sum::<f32>() / channels as f32
                        });
                        push_samples(&mut buf, &mut mono);
                    } else {
                        let mut mono = data.iter().map(|&s| s as f32 / 32768.0);
                        push_samples(&mut buf, &mut mono);
                    }
                },
                err_fn,
                None,
            )?,
            cpal::SampleFormat::U16 => device.build_input_stream(
                &config.into(),
                move |data: &[u16], _| {
                    let mut buf = buf_clone.lock().unwrap();
                    if channels > 1 {
                        let mut mono = data.chunks_exact(channels).map(|chunk| {
                            chunk
                                .iter()
                                .map(|&s| (s as f32 - 32768.0) / 32768.0)
                                .sum::<f32>()
                                / channels as f32
                        });
                        push_samples(&mut buf, &mut mono);
                    } else {
                        let mut mono = data.iter().map(|&s| (s as f32 - 32768.0) / 32768.0);
                        push_samples(&mut buf, &mut mono);
                    }
                },
                err_fn,
                None,
            )?,
            _ => return Err(AudioError::NoDevice),
        };

        stream.play()?;

        Ok(Self {
            _handle: BackendHandle::Cpal(stream),
            sample_buffer,
            sample_rate,
            source_name,
        })
    }

    /// List available audio sources for CLI and GUI selectors.
    pub fn available_sources() -> Vec<AudioSourceInfo> {
        let mut sources = vec![
            AudioSourceInfo {
                id: "system".into(),
                name: "System Desktop Audio (Output Loopback)".into(),
                is_default: true,
                is_loopback: true,
            },
            AudioSourceInfo {
                id: "mic".into(),
                name: "Microphone (Physical Input)".into(),
                is_default: false,
                is_loopback: false,
            },
        ];

        let host = cpal::default_host();

        #[cfg(target_os = "windows")]
        if let Ok(devs) = host.output_devices() {
            for dev in devs {
                if let Ok(name) = dev.name() {
                    sources.push(AudioSourceInfo {
                        id: name.clone(),
                        name: format!("{} (Loopback)", name),
                        is_default: false,
                        is_loopback: true,
                    });
                }
            }
        }

        if let Ok(devs) = host.input_devices() {
            for dev in devs {
                if let Ok(name) = dev.name() {
                    let is_loopback = name.to_lowercase().contains("monitor")
                        || name.to_lowercase().contains("loopback");
                    sources.push(AudioSourceInfo {
                        id: name.clone(),
                        name,
                        is_default: false,
                        is_loopback,
                    });
                }
            }
        }

        sources
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn source_name(&self) -> &str {
        &self.source_name
    }

    pub fn tap(&self) -> AudioTap {
        // Retain 250ms so Bluetooth/WASAPI callback bursts and brief frame hiccups
        // never trigger spurious analyzer resets mid-song.
        let mut buffer = self.sample_buffer.lock().unwrap();
        buffer.retain = (self.sample_rate as usize / 4).max(buffer.retain);
        AudioTap {
            buffer: self.sample_buffer.clone(),
            sample_rate: self.sample_rate,
            cursor: buffer.received,
        }
    }

    /// Read the latest `count` samples from the capture buffer and drain older backlog.
    pub fn read_latest(&self, count: usize) -> Vec<f32> {
        self.sample_buffer.lock().unwrap().latest(count)
    }
}

#[test]
fn stale_loopback_window_decays_to_silence() {
    let mut buffer = SampleBuffer::new(4);
    buffer.samples.extend([0.1, 0.2, 0.3, 0.4]);
    assert_eq!(buffer.latest(2), [0.3, 0.4]);
    buffer.last_input -= Duration::from_millis(280);
    assert_eq!(buffer.latest(2), [0., 0.]);
    assert!(buffer.samples.is_empty());
}

#[test]
fn visual_tap_reads_once_without_draining_keyboard_samples() {
    let buffer = Arc::new(Mutex::new(SampleBuffer::new(8)));
    let mut tap = AudioTap { buffer: buffer.clone(), cursor: 0, sample_rate: 48000 };
    {
        let mut b = buffer.lock().unwrap();
        b.samples.extend([0.1, 0.2, 0.3, 0.4]);
        b.received = 4;
        b.retain = 4;
        assert_eq!(b.latest(2), [0.3, 0.4]);
    }
    let mut samples = Vec::new();
    assert!(!tap.read_new(&mut samples));
    assert_eq!(samples, [0.1, 0.2, 0.3, 0.4]);
    assert_eq!(buffer.lock().unwrap().latest(2), [0.3, 0.4]);
    assert!(!tap.read_new(&mut samples));
    assert!(samples.is_empty());
    let mut b = buffer.lock().unwrap();
    b.received += 10;
    b.samples = vec![0.7, 0.8];
    drop(b);
    assert!(tap.read_new(&mut samples));
    assert_eq!(samples, [0.7, 0.8]);
}
