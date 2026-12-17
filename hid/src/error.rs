use thiserror::Error;

#[derive(Error, Debug)]
pub enum DeviceError {
    #[error("device not found: {0}")]
    NotFound(String),
    #[error("permission denied opening {0}; check device permissions or close conflicting driver software")]
    PermissionDenied(String),
    #[error("I/O error on device {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("Hardware syscall {syscall} failed on {path} (Report ID: 0x{report_id:02X}, len: {len}, hex: {hex_dump}): {source}")]
    HardwareIo {
        syscall: &'static str,
        path: String,
        report_id: u8,
        len: usize,
        hex_dump: String,
        #[source]
        source: std::io::Error,
    },
    #[error("HID API error: {0}")]
    HidApi(#[from] hidapi::HidError),
    #[error("device disconnected or broken pipe")]
    Disconnected,
    #[error("protocol framing or timeout error: {0}")]
    Protocol(String),
    #[error("invalid parameter: {0}")]
    InvalidParameter(String),
}

