use crate::ipc::{ConnectionMode, HardwareCoordinator};
use crate::theme::{icons, ThemeColors};
use ajazz_hid::HardwareConnection;
use egui::{pos2, vec2, Rect, Rounding, Stroke, Ui};

pub fn render_device_header(ui: &mut Ui, coordinator: &mut HardwareCoordinator) {
    ui.group(|ui| {
        ui.horizontal(|ui| {
            // App Branding & Title with Keyboard Icon
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!("{}  AJAZZ AK820 MAX", icons::KEYBOARD))
                        .heading()
                        .color(ThemeColors::ON_SURFACE)
                        .strong(),
                );
                // Subtle version tag pill
                let (v_rect, _) = ui.allocate_exact_size(vec2(60.0, 20.0), egui::Sense::hover());
                ui.painter().rect_filled(
                    v_rect,
                    Rounding::same(9999.0),
                    ThemeColors::SURFACE_CONTAINER_HIGH,
                );
                ui.painter().text(
                    v_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    concat!("v", env!("CARGO_PKG_VERSION")),
                    egui::FontId::proportional(11.0),
                    ThemeColors::ON_SURFACE_VARIANT,
                );
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // Re-scan / Refresh button with icon
                let rescan_text = format!("{} Refresh", icons::REFRESH);
                let rescan_btn = egui::Button::new(
                    egui::RichText::new(rescan_text)
                        .color(ThemeColors::ON_SURFACE)
                        .small(),
                )
                .fill(ThemeColors::SURFACE_CONTAINER_HIGH)
                .rounding(Rounding::same(9999.0))
                .min_size(vec2(76.0, 26.0));
                if ui.add(rescan_btn).clicked() {
                    coordinator.refresh();
                }

                ui.separator();

                // Battery Indicator with dynamic Material icon
                if let Some(status) = &coordinator.status {
                    let pct = status.battery_percentage.unwrap_or(100).clamp(0, 100);
                    let (bat_color, bat_icon, bat_label) = if status.is_charging {
                        (ThemeColors::PRIMARY, icons::BATTERY_CHARGING, format!("Charging • {}%", pct))
                    } else if pct >= 50 {
                        (ThemeColors::STATUS_SUCCESS, icons::BATTERY_FULL, format!("{}%", pct))
                    } else if pct >= 20 {
                        (ThemeColors::STATUS_WARNING, icons::BATTERY_MED, format!("{}%", pct))
                    } else {
                        (ThemeColors::STATUS_ERROR, icons::BATTERY_LOW, format!("Low • {}%", pct))
                    };

                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{} {}", bat_icon, bat_label))
                                .small()
                                .color(bat_color),
                        );

                        // Mini battery bar gauge
                        let (gauge_rect, _) = ui.allocate_exact_size(vec2(34.0, 12.0), egui::Sense::hover());
                        ui.painter().rect(
                            gauge_rect,
                            Rounding::same(3.0),
                            ThemeColors::SURFACE_CONTAINER_LOWEST,
                            Stroke::new(1.0_f32, ThemeColors::OUTLINE_VARIANT),
                        );
                        let fill_w = (gauge_rect.width() - 4.0) * (pct as f32 / 100.0);
                        let fill_rect = Rect::from_min_size(
                            pos2(gauge_rect.min.x + 2.0, gauge_rect.min.y + 2.0),
                            vec2(fill_w, gauge_rect.height() - 4.0),
                        );
                        ui.painter().rect_filled(fill_rect, Rounding::same(1.5), bat_color);
                    });

                    ui.separator();
                }

                // Connection Mode Badge
                let (conn_text, conn_color) = match coordinator.mode {
                    ConnectionMode::ConnectedDaemon => (format!("{} ak820d Daemon", icons::DOT_FILLED), ThemeColors::STATUS_SUCCESS),
                    ConnectionMode::ConnectedDirectHid => (format!("{} Direct HID", icons::DOT_FILLED), ThemeColors::PRIMARY),
                    ConnectionMode::Disconnected => (format!("{} Disconnected", icons::DOT_OUTLINE), ThemeColors::STATUS_ERROR),
                };

                ui.label(
                    egui::RichText::new(conn_text)
                        .color(conn_color)
                        .small(),
                );

                // Hardware Transport details (Wired vs 2.4G vs Bluetooth)
                if let Some(info) = &coordinator.device_info {
                    let (transport_badge, badge_color) = match info.connection_mode {
                        HardwareConnection::Wired => (format!("{} USB Wired", icons::USB), ThemeColors::PRIMARY),
                        HardwareConnection::Wireless24G => (format!("{} 2.4 GHz", icons::WIRELESS), ThemeColors::TERTIARY),
                        HardwareConnection::Bluetooth => (format!("{} Bluetooth", icons::BLUETOOTH), ThemeColors::STATUS_SUCCESS),
                        HardwareConnection::Unknown => ("Keyboard".to_string(), ThemeColors::ON_SURFACE_VARIANT),
                    };
                    ui.label(
                        egui::RichText::new(transport_badge)
                            .small()
                            .color(badge_color),
                    );
                }
            });
        });
    });
}

pub fn render_hardware_settings_panel(
    ui: &mut Ui,
    coordinator: &mut HardwareCoordinator,
    sleep_minutes: &mut u8,
    status_msg: &mut Option<(String, bool)>,
) {
    ui.group(|ui| {
        ui.vertical(|ui| {
            ui.label(
                egui::RichText::new(format!("{}  Hardware & Connection Configuration", icons::HARDWARE))
                    .heading()
                    .color(ThemeColors::ON_SURFACE),
            );

            ui.add_space(8.0);

            // Active Connection Switcher
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Active Mode:").color(ThemeColors::ON_SURFACE_VARIANT));

                let cur_pref = coordinator.preferred_connection;
                if ui.selectable_label(cur_pref.is_none(), format!("{} Auto-Detect", icons::DOT_FILLED)).clicked() {
                    coordinator.set_hardware_mode(None);
                    *status_msg = Some(("Connection set to Auto-Detect".to_string(), true));
                }
                if ui.selectable_label(cur_pref == Some(HardwareConnection::Wired), format!("{} USB Wired", icons::USB)).clicked() {
                    coordinator.set_hardware_mode(Some(HardwareConnection::Wired));
                    *status_msg = Some(("Switched to USB Wired mode".to_string(), true));
                }
                if ui.selectable_label(cur_pref == Some(HardwareConnection::Wireless24G), format!("{} 2.4 GHz Wireless", icons::WIRELESS)).clicked() {
                    coordinator.set_hardware_mode(Some(HardwareConnection::Wireless24G));
                    *status_msg = Some(("Switched to 2.4GHz Wireless mode".to_string(), true));
                }
                if ui.selectable_label(cur_pref == Some(HardwareConnection::Bluetooth), format!("{} Bluetooth", icons::BLUETOOTH)).clicked() {
                    coordinator.set_hardware_mode(Some(HardwareConnection::Bluetooth));
                    *status_msg = Some(("Switched to Bluetooth mode".to_string(), true));
                }
            });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            if let Some(info) = &coordinator.device_info {
                ui.columns(2, |cols| {
                    cols[0].vertical(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{}  Device Telemetry", icons::KEYBOARD))
                                .strong()
                                .color(ThemeColors::ON_SURFACE),
                        );
                        ui.add_space(4.0);
                        ui.label(format!("Device Node: {}", info.devnode));
                        ui.label(format!("Connection Mode: {:?}", info.connection_mode));
                        ui.label(format!("Protocol: {:?}", info.protocol));
                        ui.label(format!(
                            "Hardware ID: {:04X}:{:04X} (Bus {})",
                            info.vendor_id, info.product_id, info.bus_type
                        ));
                    });

                    cols[1].vertical(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{}  Power Management", icons::BATTERY_FULL))
                                .strong()
                                .color(ThemeColors::ON_SURFACE),
                        );
                        ui.add_space(4.0);
                        if let Some(status) = &coordinator.status {
                            ui.label(format!("Battery Percentage: {}%", status.battery_percentage.unwrap_or(100)));
                            ui.label(format!(
                                "Power State: {:?} ({})",
                                status.power_state,
                                if status.is_charging { "Charging / External Power" } else { "Discharging" }
                            ));
                        }
                        ui.label(format!(
                            "Active Sleep Timer: {}",
                            if *sleep_minutes == 0 {
                                "Never (Always On)".to_string()
                            } else {
                                format!("{} minutes", sleep_minutes)
                            }
                        ));
                    });
                });
            } else {
                ui.label(
                    egui::RichText::new("No AK820 Max keyboard detected.")
                        .color(ThemeColors::STATUS_WARNING),
                );
                ui.label(if cfg!(target_os = "windows") {
                    "Please ensure the USB-C cable or 2.4GHz USB dongle is connected and no conflicting driver holds exclusive access."
                } else {
                    "Please ensure the USB-C cable or 2.4GHz USB dongle is connected, and your user has access to /dev/hidraw*."
                });
            }

            ui.add_space(12.0);
            ui.separator();
            ui.add_space(8.0);

            // Auto-sleep timer selection
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Wireless Auto-Sleep:").color(ThemeColors::ON_SURFACE_VARIANT));
                for (label, mins) in [("5 min", 5), ("15 min", 15), ("30 min", 30), ("Never", 0)] {
                    if ui.selectable_label(*sleep_minutes == mins, label).clicked() {
                        *sleep_minutes = mins;
                        match coordinator.set_sleep_timeout(mins) {
                            Ok(_) => {
                                *status_msg = Some((format!("Sleep timeout set to {}", label), true));
                            }
                            Err(e) => {
                                *status_msg = Some((format!("Failed to set sleep: {}", e), false));
                            }
                        }
                    }
                }
            });
        });
    });
}
