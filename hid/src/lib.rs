pub mod board;
pub mod device;
pub mod discovery;
pub mod error;
pub mod protocol;
pub mod transport;
#[cfg(target_os = "windows")]
mod win_hid;

pub use device::AjazzDevice;
pub use discovery::{enumerate_devices, find_device, DiscoveredDevice, HardwareConnection, ProtocolVariant};
pub use error::DeviceError;
pub use protocol::{DeviceStatus, PowerState};
#[cfg(not(target_os = "windows"))]
pub use transport::HidrawTransport;
pub use transport::{PlatformTransport, Transport};
#[cfg(target_os = "windows")]
pub use win_hid::WinHidTransport;
