use crate::discovery::{
    ConnectionMode, DiscoveredDevice, ProtocolVariant, PID_BY_TECH_AK820, PID_COMPX_24G_AK820,
    PID_SHINETEK_AK820_24G, PID_SHINETEK_AK820_WIRED, VID_BY_TECH, VID_COMPX_24G, VID_SHINETEK,
};
use crate::error::DeviceError;
use crate::transport::Transport;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::time::Duration;
use tracing::{debug, trace, warn};
use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW,
    SetupDiGetDeviceInterfaceDetailW, DIGCF_DEVICEINTERFACE, DIGCF_PRESENT,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HidD_FreePreparsedData, HidD_GetAttributes, HidD_GetFeature, HidD_GetHidGuid,
    HidD_GetPreparsedData, HidD_GetProductString, HidD_SetFeature, HidP_Feature,
    HidP_GetButtonCaps, HidP_GetCaps, HidP_GetValueCaps, HidP_Input, HidP_Output,
    HIDD_ATTRIBUTES, HIDP_BUTTON_CAPS, HIDP_CAPS, HIDP_REPORT_TYPE, HIDP_STATUS_SUCCESS,
    HIDP_VALUE_CAPS, PHIDP_PREPARSED_DATA,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_DEVICE_NOT_CONNECTED,
    ERROR_FILE_NOT_FOUND, ERROR_GEN_FAILURE, ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE,
    HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, ReadFile, WriteFile, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};

struct OwnedHandle(HANDLE);

unsafe impl Send for OwnedHandle {}
unsafe impl Sync for OwnedHandle {}

impl OwnedHandle {
    fn raw(&self) -> HANDLE {
        self.0
    }
}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide_nul(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[derive(Debug, Clone)]
struct WinHidCollection {
    path: String,
    vendor_id: u16,
    product_id: u16,
    firmware: u16,
    product_name: String,
    interface: Option<u32>,
    parent_key: String,
    usage_page: u16,
    #[allow(dead_code)]
    usage: u16,
    input_len: u16,
    output_len: u16,
    feature_len: u16,
    input_ids: Vec<u8>,
    output_ids: Vec<u8>,
    feature_ids: Vec<u8>,
    rw_accessible: bool,
}

fn parse_interface_from_path(path: &str) -> Option<u32> {
    let lower = path.to_ascii_lowercase();
    let idx = lower.find("&mi_")?;
    let rest = &lower[idx + 4..];
    let hex: String = rest.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    if hex.is_empty() {
        None
    } else {
        u32::from_str_radix(&hex, 16).ok()
    }
}

/// Normalize a Windows HID device interface path into a parent USB/BT interface key so
/// split Top-Level Collections (e.g., `&col01`, `&col05`, `&col06`) from the same physical
/// interface are grouped together.
fn extract_parent_key(path: &str) -> String {
    let lower = path.to_ascii_lowercase();
    let parts: Vec<&str> = lower.split('#').collect();
    if parts.len() >= 3 {
        let hw_part = parts[1];
        let inst_part = parts[2];
        let has_col = hw_part.contains("&col");
        let base_hw = if let Some(pos) = hw_part.find("&col") {
            &hw_part[..pos]
        } else {
            hw_part
        };
        let base_inst = if has_col {
            if let Some(pos) = inst_part.rfind('&') {
                &inst_part[..pos]
            } else {
                inst_part
            }
        } else {
            inst_part
        };
        format!("{}#{}", base_hw, base_inst)
    } else {
        lower
    }
}

fn open_hid_handle(path: &str, access: u32, flags: u32) -> Result<OwnedHandle, std::io::Error> {
    let wide_path = to_wide(path);
    let handle = unsafe {
        CreateFileW(
            wide_path.as_ptr(),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null(),
            OPEN_EXISTING,
            flags,
            null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE || handle.is_null() {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(OwnedHandle(handle))
    }
}

fn collect_report_ids(
    preparsed: PHIDP_PREPARSED_DATA,
    report_type: HIDP_REPORT_TYPE,
    val_count: u16,
    btn_count: u16,
) -> Vec<u8> {
    let mut ids = Vec::new();

    if val_count > 0 {
        let mut len = val_count;
        let mut vals: Vec<HIDP_VALUE_CAPS> = vec![unsafe { std::mem::zeroed() }; len as usize];
        let st = unsafe { HidP_GetValueCaps(report_type, vals.as_mut_ptr(), &mut len, preparsed) };
        if st == HIDP_STATUS_SUCCESS {
            for v in vals.into_iter().take(len as usize) {
                if !ids.contains(&v.ReportID) {
                    ids.push(v.ReportID);
                }
            }
        }
    }

    if btn_count > 0 {
        let mut len = btn_count;
        let mut btns: Vec<HIDP_BUTTON_CAPS> = vec![unsafe { std::mem::zeroed() }; len as usize];
        let st = unsafe { HidP_GetButtonCaps(report_type, btns.as_mut_ptr(), &mut len, preparsed) };
        if st == HIDP_STATUS_SUCCESS {
            for b in btns.into_iter().take(len as usize) {
                if !ids.contains(&b.ReportID) {
                    ids.push(b.ReportID);
                }
            }
        }
    }

    ids
}

fn probe_collection(path: &str) -> Option<WinHidCollection> {
    let handle = open_hid_handle(path, 0, 0).ok()?;

    let mut attrs: HIDD_ATTRIBUTES = unsafe { std::mem::zeroed() };
    attrs.Size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;
    if unsafe { HidD_GetAttributes(handle.raw(), &mut attrs) } == 0 {
        return None;
    }

    let mut name_buf = [0u16; 256];
    let product_name = unsafe {
        if HidD_GetProductString(
            handle.raw(),
            name_buf.as_mut_ptr().cast::<c_void>(),
            (name_buf.len() * 2) as u32,
        ) != 0
        {
            let s = from_wide_nul(&name_buf);
            if s.trim().is_empty() {
                format!("HID {:04X}:{:04X}", attrs.VendorID, attrs.ProductID)
            } else {
                s
            }
        } else {
            format!("HID {:04X}:{:04X}", attrs.VendorID, attrs.ProductID)
        }
    };

    let mut preparsed: PHIDP_PREPARSED_DATA = 0;
    let mut caps: HIDP_CAPS = unsafe { std::mem::zeroed() };
    let mut input_ids = Vec::new();
    let mut output_ids = Vec::new();
    let mut feature_ids = Vec::new();

    if unsafe { HidD_GetPreparsedData(handle.raw(), &mut preparsed) } != 0 && preparsed != 0 {
        let st = unsafe { HidP_GetCaps(preparsed, &mut caps) };
        if st == HIDP_STATUS_SUCCESS {
            input_ids = collect_report_ids(
                preparsed,
                HidP_Input,
                caps.NumberInputValueCaps,
                caps.NumberInputButtonCaps,
            );
            output_ids = collect_report_ids(
                preparsed,
                HidP_Output,
                caps.NumberOutputValueCaps,
                caps.NumberOutputButtonCaps,
            );
            feature_ids = collect_report_ids(
                preparsed,
                HidP_Feature,
                caps.NumberFeatureValueCaps,
                caps.NumberFeatureButtonCaps,
            );
        }
        unsafe {
            HidD_FreePreparsedData(preparsed);
        }
    }

    let rw_accessible = open_hid_handle(path, GENERIC_READ | GENERIC_WRITE, 0).is_ok();

    Some(WinHidCollection {
        path: path.to_string(),
        vendor_id: attrs.VendorID,
        product_id: attrs.ProductID,
        firmware: attrs.VersionNumber,
        product_name,
        interface: parse_interface_from_path(path),
        parent_key: extract_parent_key(path),
        usage_page: caps.UsagePage,
        usage: caps.Usage,
        input_len: caps.InputReportByteLength,
        output_len: caps.OutputReportByteLength,
        feature_len: caps.FeatureReportByteLength,
        input_ids,
        output_ids,
        feature_ids,
        rw_accessible,
    })
}

fn enumerate_hid_paths() -> Vec<String> {
    let mut paths = Vec::new();
    let mut hid_guid: GUID = unsafe { std::mem::zeroed() };
    unsafe {
        HidD_GetHidGuid(&mut hid_guid);
    }

    let dev_info = unsafe {
        SetupDiGetClassDevsW(
            &hid_guid,
            null(),
            null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        )
    };
    if dev_info == INVALID_HANDLE_VALUE as isize || dev_info == 0 {
        return paths;
    }

    let mut if_data: SP_DEVICE_INTERFACE_DATA = unsafe { std::mem::zeroed() };
    if_data.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;

    let mut index = 0u32;
    while unsafe { SetupDiEnumDeviceInterfaces(dev_info, null(), &hid_guid, index, &mut if_data) } != 0
    {
        index += 1;
        let mut required_size = 0u32;
        unsafe {
            SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &if_data,
                null_mut(),
                0,
                &mut required_size,
                null_mut(),
            );
        }
        if required_size == 0 {
            continue;
        }

        let mut detail_buf = vec![0u8; required_size as usize];
        let detail_ptr = detail_buf.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
        unsafe {
            (*detail_ptr).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
        }

        let ok = unsafe {
            SetupDiGetDeviceInterfaceDetailW(
                dev_info,
                &if_data,
                detail_ptr,
                required_size,
                &mut required_size,
                null_mut(),
            )
        };
        if ok != 0 {
            let path_offset = 4usize; // offsetof(SP_DEVICE_INTERFACE_DETAIL_DATA_W, DevicePath)
            if detail_buf.len() > path_offset {
                let wide_slice = unsafe {
                    std::slice::from_raw_parts(
                        detail_buf[path_offset..].as_ptr().cast::<u16>(),
                        (detail_buf.len() - path_offset) / 2,
                    )
                };
                let p = from_wide_nul(wide_slice);
                if !p.is_empty() {
                    paths.push(p);
                }
            }
        }
    }

    unsafe {
        SetupDiDestroyDeviceInfoList(dev_info);
    }

    paths
}

fn is_ajazz_candidate(col: &WinHidCollection) -> bool {
    let name_lower = col.product_name.to_lowercase();
    let is_known_id = (col.vendor_id == VID_BY_TECH && col.product_id == PID_BY_TECH_AK820)
        || (col.vendor_id == VID_COMPX_24G && col.product_id == PID_COMPX_24G_AK820)
        || (col.vendor_id == VID_SHINETEK
            && (col.product_id == PID_SHINETEK_AK820_WIRED || col.product_id == PID_SHINETEK_AK820_24G));

    let is_name_matched = name_lower.contains("ak820")
        || name_lower.contains("ak820max")
        || (name_lower.contains("by tech") && name_lower.contains("keyboard"));

    is_known_id || is_name_matched
}

fn classify_collection(col: &WinHidCollection) -> (ConnectionMode, ProtocolVariant, u16) {
    let name_lower = col.product_name.to_lowercase();
    let path_lower = col.path.to_ascii_lowercase();

    let is_bt = path_lower.contains("bthenum")
        || path_lower.contains("bthle")
        || name_lower.contains("bluetooth")
        || name_lower.contains("bt");

    let connection_mode = if is_bt {
        ConnectionMode::Bluetooth
    } else if col.vendor_id == VID_COMPX_24G
        || col.product_id == PID_COMPX_24G_AK820
        || col.product_id == PID_SHINETEK_AK820_24G
        || name_lower.contains("receiver")
        || name_lower.contains("2.4g")
        || name_lower.contains("dongle")
    {
        ConnectionMode::Wireless24G
    } else {
        ConnectionMode::Wired
    };

    let bus_type = if is_bt { 5 } else { 3 };

    let protocol = match (col.vendor_id, col.product_id) {
        (VID_SHINETEK, _) => ProtocolVariant::ShinetekEvision,
        (VID_COMPX_24G, _) => ProtocolVariant::ByComboWireless,
        (VID_BY_TECH, _) => {
            if connection_mode == ConnectionMode::Wireless24G {
                ProtocolVariant::ByComboWireless
            } else {
                ProtocolVariant::ByComboWired
            }
        }
        _ => {
            if connection_mode == ConnectionMode::Wireless24G {
                ProtocolVariant::ByComboWireless
            } else {
                ProtocolVariant::ByComboWired
            }
        }
    };

    (connection_mode, protocol, bus_type)
}

pub fn enumerate_devices_windows() -> Vec<DiscoveredDevice> {
    let mut grouped: BTreeMap<String, Vec<WinHidCollection>> = BTreeMap::new();

    for path in enumerate_hid_paths() {
        let upper = path.to_ascii_uppercase();
        // Fast path check for known VIDs before opening devices, while still checking name for unknown VIDs
        let maybe_ajazz = upper.contains("VID_258A")
            || upper.contains("VID_3554")
            || upper.contains("VID_1A2C")
            || upper.contains("AK820");
        if !maybe_ajazz {
            continue;
        }

        if let Some(col) = probe_collection(&path) {
            if col.rw_accessible && is_ajazz_candidate(&col) {
                trace!("Probed Windows HID collection: {:?}", col);
                grouped.entry(col.parent_key.clone()).or_default().push(col);
            }
        }
    }

    let mut config_devs = Vec::new();

    for (parent_key, cols) in grouped {
        if cols.is_empty() {
            continue;
        }

        let sample = &cols[0];
        let (connection_mode, protocol, bus_type) = classify_collection(sample);

        // Aggregate usage pages and report IDs across all accessible sibling collections
        let mut usage_pages = Vec::new();
        let mut report_ids = Vec::new();
        for c in &cols {
            if c.usage_page != 0 && !usage_pages.contains(&c.usage_page) {
                usage_pages.push(c.usage_page);
            }
            for &id in c
                .input_ids
                .iter()
                .chain(c.output_ids.iter())
                .chain(c.feature_ids.iter())
            {
                if id != 0 && !report_ids.contains(&id) {
                    report_ids.push(id);
                }
            }
        }

        // Select the canonical primary collection for this hardware interface
        let primary = match protocol {
            ProtocolVariant::ByComboWired => cols
                .iter()
                .filter(|c| c.usage_page == 0xFF00 || c.feature_len >= 520)
                .max_by_key(|c| (c.feature_len >= 520, c.feature_len, c.input_len)),
            ProtocolVariant::ByComboWireless => cols
                .iter()
                .filter(|c| {
                    c.usage_page == 0xFF02
                        || c.output_ids.contains(&0x13)
                        || (c.usage_page == 0xFF04 && c.feature_len >= 8)
                })
                .max_by_key(|c| (c.output_len >= 20, c.usage_page == 0xFF02, c.output_len)),
            ProtocolVariant::ShinetekEvision => cols
                .iter()
                .filter(|c| c.usage_page == 0xFF02 || c.output_len >= 64 || c.feature_len >= 64)
                .max_by_key(|c| (c.usage_page == 0xFF02, c.output_len >= 64, c.output_len)),
        };

        let Some(primary_col) = primary else {
            continue;
        };

        let dev = DiscoveredDevice {
            name: parent_key,
            devnode: primary_col.path.clone(),
            vendor_id: primary_col.vendor_id,
            product_id: primary_col.product_id,
            firmware: Some(primary_col.firmware),
            bus_type,
            device_name: primary_col.product_name.clone(),
            interface: primary_col.interface,
            usage_pages,
            report_ids,
            protocol,
            connection_mode,
            is_wired: connection_mode == ConnectionMode::Wired,
        };

        if dev.is_config_interface() {
            config_devs.push(dev);
        }
    }

    config_devs.sort_by_key(|d| {
        let mode_order = match d.connection_mode {
            ConnectionMode::Wired => 0,
            ConnectionMode::Wireless24G => 1,
            ConnectionMode::Bluetooth => 2,
            ConnectionMode::Unknown => 3,
        };
        (mode_order, d.name.clone())
    });

    debug!(
        "Found [{}] Ajazz AK820 configuration interfaces on Windows",
        config_devs.len()
    );
    config_devs
}

struct WinHidEndpoint {
    handle: OwnedHandle,
    path: String,
    is_primary: bool,
    usage_page: u16,
    input_len: u16,
    output_len: u16,
    feature_len: u16,
    input_ids: Vec<u8>,
    output_ids: Vec<u8>,
    feature_ids: Vec<u8>,
}

pub struct WinHidTransport {
    path: String,
    endpoints: Vec<WinHidEndpoint>,
}

impl WinHidTransport {
    pub fn open(path: &str) -> Result<Self, DeviceError> {
        let primary_info = probe_collection(path).ok_or_else(|| {
            let err = std::io::Error::last_os_error();
            map_win_open_error(path, err)
        })?;

        let mut endpoints = Vec::new();

        // Open primary handle with FILE_FLAG_OVERLAPPED for timed async-capable reads
        let primary_handle = open_hid_handle(path, GENERIC_READ | GENERIC_WRITE, FILE_FLAG_OVERLAPPED)
            .map_err(|e| map_win_open_error(path, e))?;

        endpoints.push(WinHidEndpoint {
            handle: primary_handle,
            path: primary_info.path.clone(),
            is_primary: true,
            usage_page: primary_info.usage_page,
            input_len: primary_info.input_len,
            output_len: primary_info.output_len,
            feature_len: primary_info.feature_len,
            input_ids: primary_info.input_ids.clone(),
            output_ids: primary_info.output_ids.clone(),
            feature_ids: primary_info.feature_ids.clone(),
        });

        // Open accessible sibling vendor collections under the same parent interface so
        // split Report IDs (e.g., 0x05 vs 0x06 on 258A:010C, 0x13 vs 0x06 on 3554:FA09) route seamlessly
        for sib_path in enumerate_hid_paths() {
            if sib_path.eq_ignore_ascii_case(path) {
                continue;
            }
            if extract_parent_key(&sib_path) != primary_info.parent_key {
                continue;
            }
            if let Some(sib) = probe_collection(&sib_path) {
                if !sib.rw_accessible {
                    continue;
                }
                if sib.usage_page < 0xFF00 && sib.feature_len == 0 && sib.output_len == 0 {
                    continue;
                }
                if let Ok(handle) =
                    open_hid_handle(&sib_path, GENERIC_READ | GENERIC_WRITE, FILE_FLAG_OVERLAPPED)
                {
                    trace!(
                        "Attached sibling Windows HID endpoint {} (UsagePage=0x{:04X}, In={}, Out={}, Feat={})",
                        sib_path, sib.usage_page, sib.input_len, sib.output_len, sib.feature_len
                    );
                    endpoints.push(WinHidEndpoint {
                        handle,
                        path: sib.path,
                        is_primary: false,
                        usage_page: sib.usage_page,
                        input_len: sib.input_len,
                        output_len: sib.output_len,
                        feature_len: sib.feature_len,
                        input_ids: sib.input_ids,
                        output_ids: sib.output_ids,
                        feature_ids: sib.feature_ids,
                    });
                }
            }
        }

        debug!(
            "Opened Windows HID device at {} ({} endpoint(s))",
            path,
            endpoints.len()
        );
        Ok(Self {
            path: path.to_string(),
            endpoints,
        })
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    fn select_feature_endpoint(&self, report_id: u8, min_len: usize) -> Option<&WinHidEndpoint> {
        // 1. Exact Report ID match
        if let Some(ep) = self
            .endpoints
            .iter()
            .find(|e| e.feature_len > 0 && e.feature_ids.contains(&report_id))
        {
            return Some(ep);
        }
        // 2. Exact feature report length match
        if let Some(ep) = self
            .endpoints
            .iter()
            .find(|e| e.feature_len > 0 && e.feature_len as usize == min_len)
        {
            return Some(ep);
        }
        // 3. Any feature endpoint large enough
        self.endpoints
            .iter()
            .filter(|e| e.feature_len as usize >= min_len && e.feature_len > 0)
            .max_by_key(|e| (e.is_primary, e.usage_page >= 0xFF00))
            .or_else(|| self.endpoints.iter().find(|e| e.feature_len > 0))
    }

    fn select_output_endpoint(&self, report_id: u8, pkt_len: usize) -> Option<&WinHidEndpoint> {
        if let Some(ep) = self
            .endpoints
            .iter()
            .find(|e| e.output_len > 0 && e.output_ids.contains(&report_id))
        {
            return Some(ep);
        }
        if let Some(ep) = self.endpoints.iter().find(|e| {
            e.output_len > 0
                && (e.output_len as usize == pkt_len || e.output_len as usize == pkt_len + 1)
                && e.usage_page >= 0xFF00
        }) {
            return Some(ep);
        }
        self.endpoints
            .iter()
            .filter(|e| e.output_len > 0)
            .max_by_key(|e| (e.is_primary, e.usage_page >= 0xFF00, e.output_len))
    }

    fn select_input_endpoint(&self) -> Option<&WinHidEndpoint> {
        self.endpoints
            .iter()
            .filter(|e| e.input_len > 0)
            .max_by_key(|e| (e.is_primary, e.usage_page >= 0xFF00, e.input_len))
    }
}

fn map_win_open_error(path: &str, err: std::io::Error) -> DeviceError {
    match err.raw_os_error().map(|c| c as u32) {
        Some(ERROR_ACCESS_DENIED) => DeviceError::PermissionDenied(path.to_string()),
        Some(ERROR_FILE_NOT_FOUND) | Some(ERROR_DEVICE_NOT_CONNECTED) => {
            DeviceError::NotFound(path.to_string())
        }
        _ => DeviceError::Io {
            path: path.to_string(),
            source: err,
        },
    }
}

fn map_win_io_error(
    syscall: &'static str,
    path: &str,
    report_id: u8,
    len: usize,
    sample: &[u8],
    err: std::io::Error,
) -> DeviceError {
    if matches!(
        err.raw_os_error().map(|c| c as u32),
        Some(ERROR_DEVICE_NOT_CONNECTED) | Some(ERROR_GEN_FAILURE) | Some(ERROR_FILE_NOT_FOUND)
    ) {
        return DeviceError::Disconnected;
    }
    DeviceError::HardwareIo {
        syscall,
        path: path.to_string(),
        report_id,
        len,
        hex_dump: to_hex_dump(&sample[..sample.len().min(32)]),
        source: err,
    }
}

fn to_hex_dump(data: &[u8]) -> String {
    data.iter()
        .map(|b| format!("{:02X}", b))
        .collect::<Vec<_>>()
        .join(" ")
}

impl Transport for WinHidTransport {
    fn write_packet(&mut self, pkt: &[u8]) -> Result<(), DeviceError> {
        let report_id = pkt.first().copied().unwrap_or(0);
        let ep = self
            .select_output_endpoint(report_id, pkt.len())
            .ok_or_else(|| DeviceError::Protocol("no writable HID output endpoint on device".into()))?;

        // Windows WriteFile requires a leading 0x00 report ID byte when the collection
        // has no numbered Report IDs (ReportID == 0) and OutputReportByteLength == pkt.len() + 1.
        let out_len = (ep.output_len as usize).max(pkt.len());
        let mut out_buf = vec![0u8; out_len];
        if ep.output_len as usize == pkt.len() + 1
            && !ep.output_ids.contains(&report_id)
            && (ep.output_ids.is_empty() || ep.output_ids.contains(&0))
        {
            out_buf[0] = 0x00;
            out_buf[1..1 + pkt.len()].copy_from_slice(pkt);
        } else {
            let copy_len = pkt.len().min(out_buf.len());
            out_buf[..copy_len].copy_from_slice(&pkt[..copy_len]);
        }

        trace!("winhid WriteFile [{}] bytes to {}", out_buf.len(), ep.path);

        let event = unsafe { CreateEventW(null(), 1, 0, null()) };
        if event.is_null() {
            let err = std::io::Error::last_os_error();
            return Err(map_win_io_error("CreateEventW", &ep.path, report_id, out_buf.len(), &out_buf, err));
        }
        let _event_guard = OwnedHandle(event);

        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.hEvent = event;
        let mut written = 0u32;

        let ok = unsafe {
            WriteFile(
                ep.handle.raw(),
                out_buf.as_ptr(),
                out_buf.len() as u32,
                &mut written,
                &mut ov,
            )
        };

        if ok == 0 {
            let code = unsafe { GetLastError() };
            if code != ERROR_IO_PENDING {
                let err = std::io::Error::from_raw_os_error(code as i32);
                return Err(map_win_io_error("WriteFile", &ep.path, report_id, out_buf.len(), &out_buf, err));
            }
            let wait = unsafe { WaitForSingleObject(event, 1000) };
            if wait != WAIT_OBJECT_0 {
                unsafe {
                    CancelIoEx(ep.handle.raw(), &ov);
                    let mut dummy = 0u32;
                    GetOverlappedResult(ep.handle.raw(), &ov, &mut dummy, 1);
                }
                return Err(DeviceError::Protocol("HID WriteFile timed out".into()));
            }
            if unsafe { GetOverlappedResult(ep.handle.raw(), &ov, &mut written, 1) } == 0 {
                let err = std::io::Error::last_os_error();
                return Err(map_win_io_error("WriteFile", &ep.path, report_id, out_buf.len(), &out_buf, err));
            }
        }

        Ok(())
    }

    fn read_packet(&mut self, timeout: Duration) -> Result<Option<Vec<u8>>, DeviceError> {
        let ep = self
            .select_input_endpoint()
            .ok_or_else(|| DeviceError::Protocol("no readable HID input endpoint on device".into()))?;

        let buf_len = (ep.input_len as usize).max(65);
        let mut buf = vec![0u8; buf_len];

        let event = unsafe { CreateEventW(null(), 1, 0, null()) };
        if event.is_null() {
            let err = std::io::Error::last_os_error();
            return Err(map_win_io_error("CreateEventW", &ep.path, 0, buf_len, &[], err));
        }
        let _event_guard = OwnedHandle(event);

        let mut ov: OVERLAPPED = unsafe { std::mem::zeroed() };
        ov.hEvent = event;
        let mut read_bytes = 0u32;

        let ok = unsafe {
            ReadFile(
                ep.handle.raw(),
                buf.as_mut_ptr(),
                buf.len() as u32,
                &mut read_bytes,
                &mut ov,
            )
        };

        if ok == 0 {
            let code = unsafe { GetLastError() };
            if code != ERROR_IO_PENDING {
                let err = std::io::Error::from_raw_os_error(code as i32);
                return Err(map_win_io_error("ReadFile", &ep.path, 0, buf_len, &[], err));
            }

            let timeout_ms = timeout.as_millis().min(u32::MAX as u128) as u32;
            let wait = unsafe { WaitForSingleObject(event, timeout_ms) };
            if wait == WAIT_TIMEOUT {
                unsafe {
                    CancelIoEx(ep.handle.raw(), &ov);
                    let mut dummy = 0u32;
                    GetOverlappedResult(ep.handle.raw(), &ov, &mut dummy, 1);
                }
                return Ok(None);
            }
            if wait != WAIT_OBJECT_0 {
                unsafe {
                    CancelIoEx(ep.handle.raw(), &ov);
                    let mut dummy = 0u32;
                    GetOverlappedResult(ep.handle.raw(), &ov, &mut dummy, 1);
                }
                let err = std::io::Error::last_os_error();
                return Err(map_win_io_error("WaitForSingleObject", &ep.path, 0, buf_len, &[], err));
            }
            if unsafe { GetOverlappedResult(ep.handle.raw(), &ov, &mut read_bytes, 1) } == 0 {
                let err = std::io::Error::last_os_error();
                return Err(map_win_io_error("ReadFile", &ep.path, 0, buf_len, &[], err));
            }
        }

        let n = read_bytes as usize;
        if n == 0 {
            return Ok(None);
        }
        buf.truncate(n);

        // Strip implicit leading Report ID 0x00 if device uses unnumbered 64-byte reports
        if n == 65 && buf[0] == 0x00 && (ep.input_ids.is_empty() || ep.input_ids == [0]) {
            buf.remove(0);
        }

        trace!("winhid ReadFile [{}] bytes from {}", buf.len(), ep.path);
        Ok(Some(buf))
    }

    fn send_feature(&mut self, data: &[u8]) -> Result<(), DeviceError> {
        if data.is_empty() {
            return Ok(());
        }
        let report_id = data[0];
        let ep = self
            .select_feature_endpoint(report_id, data.len())
            .ok_or_else(|| DeviceError::Protocol("no HID feature endpoint on device".into()))?;

        let target_len = (ep.feature_len as usize).max(data.len());
        let mut buf = vec![0u8; target_len];
        buf[..data.len()].copy_from_slice(data);

        trace!(
            "winhid HidD_SetFeature ID 0x{:02X} [{}] bytes on {}",
            report_id,
            buf.len(),
            ep.path
        );

        let ok = unsafe { HidD_SetFeature(ep.handle.raw(), buf.as_ptr().cast::<c_void>(), buf.len() as u32) };
        if ok == 0 {
            let err = std::io::Error::last_os_error();
            warn!("HidD_SetFeature failed on {}: {}", ep.path, err);
            return Err(map_win_io_error(
                "HidD_SetFeature",
                &ep.path,
                report_id,
                data.len(),
                data,
                err,
            ));
        }
        Ok(())
    }

    fn get_feature(&mut self, report_id: u8, buf: &mut [u8]) -> Result<(), DeviceError> {
        if buf.is_empty() {
            return Ok(());
        }
        let ep = self
            .select_feature_endpoint(report_id, buf.len())
            .ok_or_else(|| DeviceError::Protocol("no HID feature endpoint on device".into()))?;

        let target_len = (ep.feature_len as usize).max(buf.len());
        let mut tmp = vec![0u8; target_len];
        tmp[0] = report_id;

        trace!(
            "winhid HidD_GetFeature ID 0x{:02X} [{}] bytes on {}",
            report_id,
            tmp.len(),
            ep.path
        );

        let ok = unsafe {
            HidD_GetFeature(ep.handle.raw(), tmp.as_mut_ptr().cast::<c_void>(), tmp.len() as u32)
        };
        if ok == 0 {
            let err = std::io::Error::last_os_error();
            return Err(map_win_io_error(
                "HidD_GetFeature",
                &ep.path,
                report_id,
                buf.len(),
                buf,
                err,
            ));
        }

        let copy_len = buf.len().min(tmp.len());
        buf[..copy_len].copy_from_slice(&tmp[..copy_len]);
        Ok(())
    }
}
