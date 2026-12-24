use crate::ipc::{ConnectionMode, HardwareCoordinator};
use crate::theme::*;
use ajazz_hid::HardwareConnection;
use egui::Ui;

pub fn connection(hw: &HardwareCoordinator) -> &'static str {
    match hw.mode {
        ConnectionMode::Disconnected => "Not connected",
        _ => hw
            .device_info
            .as_ref()
            .map_or("Connected", |d| d.connection_mode.as_str()),
    }
}

fn row(ui: &mut Ui, key: &str, val: impl Into<String>) {
    ui.horizontal(|ui| {
        caption(ui, key);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(val.into());
        });
    });
}
pub fn details(ui: &mut Ui, hw: &HardwareCoordinator) {
    if let Some(d) = &hw.device_info {
        inset(ui, |ui| {
            row(ui, "Model", &d.device_name);
            ui.separator();
            row(ui, "Connection", connection(hw));
            ui.separator();
            row(
                ui,
                "Driver",
                match hw.mode {
                    ConnectionMode::ConnectedDaemon => "Background daemon",
                    ConnectionMode::ConnectedDirectHid => "Direct HID",
                    ConnectionMode::Disconnected => "Offline",
                },
            );
            ui.separator();
            row(
                ui,
                "Hardware ID",
                format!("{:04X}:{:04X}", d.vendor_id, d.product_id),
            );
            ui.separator();
            row(ui, "Protocol", format!("{:?}", d.protocol));
            if let Some(v) = d.firmware {
                ui.separator();
                row(ui, "Firmware", format!("0x{v:04X}"));
            }
        });
        ui.collapsing("Device path", |ui| {
            ui.label(&d.devnode);
            caption(ui, format!("Bus {}", d.bus_type));
        });
    }
    if hw.mode == ConnectionMode::Disconnected {
        ui.label(tr(
            "Connect the keyboard with a USB cable or receiver, then choose Refresh.",
        ));
        if let Some(e) = &hw.last_error {
            ui.collapsing("Connection details", |ui| caption(ui, e));
        }
    }
}

pub fn controls(
    ui: &mut Ui,
    hw: &mut HardwareCoordinator,
    seconds: &mut u16,
    reduce: &mut bool,
    msg: &mut Option<(String, bool)>,
) {
    title(ui, "Device");
    let mut pref = hw.preferred_connection;
    if picker(
        ui,
        "Connection",
        &mut pref,
        &[
            (None, "Automatic"),
            (Some(HardwareConnection::Wired), "USB"),
            (Some(HardwareConnection::Wireless24G), "2.4 GHz wireless"),
            (Some(HardwareConnection::Bluetooth), "Bluetooth"),
        ],
    ) {
        hw.set_hardware_mode(pref);
    }
    if action(ui, "Refresh", false) {
        hw.refresh();
    }
    divider(ui);
    ui.label(tr("Power"));
    if let Some(status) = &hw.status {
        let battery = status
            .battery_percentage
            .map_or("Unavailable".into(), |x| format!("{x}%"));
        row(ui, "Battery", battery);
        row(
            ui,
            "State",
            match status.power_state {
                ajazz_hid::PowerState::Charging => "Charging",
                ajazz_hid::PowerState::OnBattery => "On battery",
                ajazz_hid::PowerState::FullyCharged => "Fully charged",
                ajazz_hid::PowerState::Unknown => "Unavailable",
            },
        );
    }
    let mut choice = *seconds;
    let custom = format!("After {} seconds", *seconds);
    let mut presets = vec![
        (300, "After 5 minutes"),
        (900, "After 15 minutes"),
        (1800, "After 30 minutes"),
        (0, "Never"),
    ];
    if !presets.iter().any(|&(s, _)| s == choice) {
        presets.push((choice, custom.as_str()));
    }
    if picker(ui, "Wireless sleep", &mut choice, &presets) {
        match hw.set_sleep_timeout((choice / 60) as u8) {
            Ok(()) => {
                *seconds = choice;
                *msg = None;
            }
            Err(e) => *msg = Some((e, false)),
        }
    }
    notice(ui, msg);
    divider(ui);
    if toggle(ui, "Reduce Motion", reduce) {
        reduce_motion(ui.ctx(), *reduce);
    }
    caption(
        ui,
        "Limits interface transitions. Audio and lighting previews stay live.",
    );
    divider(ui);
    caption(ui, concat!("AK820 Max Studio  ", env!("CARGO_PKG_VERSION")));
}
