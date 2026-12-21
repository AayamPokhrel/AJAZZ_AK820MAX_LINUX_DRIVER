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
        });
        ui.collapsing("Device path", |ui| {
            ui.label(&d.devnode);
            caption(ui, format!("Bus {}", d.bus_type));
        });
    }
    if hw.mode == ConnectionMode::Disconnected {
        ui.label("Connect the keyboard with a USB cable or receiver, then choose Refresh.");
        if let Some(e) = &hw.last_error {
            ui.collapsing("Connection details", |ui| caption(ui, e));
        }
    }
}

pub fn controls(
    ui: &mut Ui,
    hw: &mut HardwareCoordinator,
    minutes: &mut u8,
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
    ui.label("Power");
    if let Some(status) = &hw.status {
        let battery = status
            .battery_percentage
            .map_or("Unavailable".into(), |x| format!("{x}%"));
        row(ui, "Battery", battery);
        row(
            ui,
            "State",
            if status.is_charging {
                "Charging".into()
            } else {
                format!("{:?}", status.power_state)
            },
        );
    }
    let mut choice = *minutes;
    if picker(
        ui,
        "Wireless sleep",
        &mut choice,
        &[
            (5, "After 5 minutes"),
            (15, "After 15 minutes"),
            (30, "After 30 minutes"),
            (0, "Never"),
        ],
    ) {
        match hw.set_sleep_timeout(choice) {
            Ok(()) => {
                *minutes = choice;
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
        "Stops background motion and interface transitions. Audio and lighting previews stay live.",
    );
    divider(ui);
    caption(ui, concat!("AK820 Max Studio  ", env!("CARGO_PKG_VERSION")));
    ui.collapsing("Lucide icon license", |ui| {
        caption(ui, include_str!("../../LUCIDE-LICENSE"));
    });
}
