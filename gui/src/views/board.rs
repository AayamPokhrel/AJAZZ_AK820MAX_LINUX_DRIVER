use super::keyboard_canvas::{draw_keyboard, KeyboardCanvasState};
use crate::{ipc::HardwareCoordinator, theme::*};
use ajazz_hid::board::*;
use ajazz_rgb::{
    find_key_by_hid, find_key_by_hw_idx, find_key_by_name, Color, PersistentConfig, KEYS,
    TOTAL_LEDS,
};
use egui::Ui;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, TryRecvError},
    time::Instant,
};

#[derive(Default)]
pub struct Editor {
    draft: Board,
    original: Option<Board>,
    pending: Option<Receiver<Result<Board, String>>>,
    requested: bool,
    review: bool,
    notice: Option<(String, bool)>,
    page: usize,
    layer: usize,
    slot: usize,
    category: usize,
    target: u8,
    extra: u8,
    mods: u8,
    action: u32,
    sequence: usize,
    repeat: u8,
    count: u8,
    recording: Option<Instant>,
    playing: Option<Instant>,
    held: Vec<u8>,
    event: usize,
    profile: String,
    path: String,
    folder: String,
    confirm: Option<String>,
    zoom: f32,
    drawing: KeyboardCanvasState,
}

fn slot_name(i: usize) -> String {
    if i == KNOB {
        return "Knob press".into();
    }
    find_key_by_hw_idx(i).map_or_else(|| format!("Key {i}"), |k| k.name.to_uppercase())
}
fn usage_name(c: u8) -> String {
    if c == 0 {
        return "None".into();
    }
    find_key_by_hid(c).map_or_else(
        || match c {
            0x46 => "Print screen".into(),
            0x47 => "Scroll lock".into(),
            0x48 => "Pause".into(),
            0x49 => "Insert".into(),
            0xe7 => "Right Win".into(),
            0x68..=0x73 => format!("F{}", c - 0x68 + 13),
            _ => format!("HID {c:02X}"),
        },
        |k| k.name.to_uppercase(),
    )
}
fn describe(value: u32, board: &Board) -> String {
    if value == 0 {
        return "Unassigned".into();
    }
    if value == 13 {
        return "Fn".into();
    }
    for &(name, v) in MOUSE.iter().chain(&MEDIA).chain(&COMMANDS) {
        if v == value {
            return name.into();
        }
    }
    let [kind, m, a, b] = value.to_le_bytes();
    if kind == 3 {
        return board
            .macros
            .get(b as usize)
            .map_or("Missing macro".into(), |s| format!("Macro / {}", s.name));
    }
    if kind != 0 {
        return format!("Firmware command {value:08X}");
    }
    let mut labels = Vec::new();
    for i in 0..8 {
        if m & (1 << i) != 0 {
            labels.push(usage_name(0xe0 + i));
        }
    }
    for c in [a, b] {
        if c != 0 {
            labels.push(usage_name(c));
        }
    }
    labels.join(" + ")
}
fn key_picker(ui: &mut Ui, label: &str, key: &mut u8, allow_none: bool) {
    let mut options: Vec<_> = KEYS
        .iter()
        .filter(|k| k.hw_idx != FN)
        .map(|k| k.hid_code)
        .collect();
    options.extend([0x46, 0x47, 0x48, 0x49, 0xe7]);
    options.extend(0x68..=0x73);
    if allow_none {
        options.insert(0, 0);
    }
    let names: Vec<_> = options.iter().map(|&v| usage_name(v)).collect();
    let items: Vec<_> = options
        .into_iter()
        .zip(names.iter().map(String::as_str))
        .collect();
    picker(ui, label, key, &items);
}

fn base() -> Result<PathBuf, String> {
    let p = PersistentConfig::config_path()
        .ok_or("Missing settings folder")?
        .with_file_name("profiles");
    fs::create_dir_all(&p).map_err(|e| e.to_string())?;
    Ok(p)
}
fn save_new<T: serde::Serialize>(p: &Path, value: &T) -> Result<(), String> {
    use std::io::Write;
    let data = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(p)
        .map_err(|e| e.to_string())?;
    f.write_all(&data)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())
}
fn load<T: serde::de::DeserializeOwned>(p: &Path) -> Result<T, String> {
    let len = fs::metadata(p).map_err(|e| e.to_string())?.len();
    if len > 1_000_000 {
        return Err("File exceeds 1 MB".into());
    }
    serde_json::from_slice(&fs::read(p).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
fn profile_path(name: &str) -> Result<PathBuf, String> {
    let name = name.trim();
    if name.is_empty()
        || name.len() > 100
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || " _-".contains(c))
    {
        return Err("Enter a name using letters, numbers, spaces, dashes or underscores.".into());
    }
    Ok(base()?.join(format!("{name}.json")))
}
impl Editor {
    fn result(&mut self, r: Result<&str, String>) {
        self.notice = Some(match r {
            Ok(s) => (s.to_owned(), true),
            Err(e) => (e, false),
        });
    }
    fn request(&mut self, hw: &HardwareCoordinator, req: BoardRequest) {
        self.requested = true;
        self.review = false;
        self.pending = Some(hw.board(req));
        self.notice = None;
    }
    pub fn poll(&mut self, hw: &HardwareCoordinator, seconds: &mut u16) {
        if !self.requested {
            self.target = 4;
            self.repeat = 1;
            self.count = 1;
            self.zoom = 1.;
            self.profile = "My keyboard".into();
            self.path = base()
                .unwrap_or_default()
                .join("export.json")
                .display()
                .to_string();
            self.request(hw, BoardRequest::Read);
        }
        if let Some(rx) = &self.pending {
            match rx.try_recv() {
                Ok(Ok(board)) => {
                    *seconds = board.sleep_secs;
                    self.original = Some(board.clone());
                    self.draft = board;
                    self.sequence = 0;
                    self.result(Ok("Keyboard data verified."));
                }
                Ok(Err(e)) => self.result(Err(e)),
                Err(TryRecvError::Empty) => return,
                Err(_) => self.result(Err("The device worker stopped.".into())),
            }
            self.pending = None;
        }
    }
    fn changes(&self) -> Vec<String> {
        let mut items = vec![];
        if let Some(b) = &self.original {
            for (i, layer) in LAYERS.iter().enumerate() {
                let n = slots()
                    .filter(|&slot| b.layers[i][slot] != self.draft.layers[i][slot])
                    .count();
                if n > 0 || (i == 1 && b.damaged_fn != self.draft.damaged_fn) {
                    items.push(format!("{layer} · {n} keys"));
                }
            }
            if b.macros != self.draft.macros {
                items.push(format!(
                    "Macro library · {} macros",
                    self.draft.macros.len()
                ));
            }
            if b.paint != self.draft.paint {
                items.push("Onboard colors".into());
            }
            if b.sleep_secs != self.draft.sleep_secs || b.debounce != self.draft.debounce {
                items.push(format!(
                    "Sleep {} → {} sec, debounce {} → {} ms",
                    b.sleep_secs, self.draft.sleep_secs, b.debounce, self.draft.debounce
                ));
            }
        }
        items
    }
    pub fn controls(&mut self, ui: &mut Ui, hw: &HardwareCoordinator) {
        title(ui, "Keyboard");
        if self.pending.is_some() {
            ui.spinner();
            caption(ui, "Checking onboard memory…");
            return;
        }
        if self.recording.is_some() {
            caption(
                ui,
                "Stop recording before reading or applying keyboard settings.",
            );
            return;
        }
        if self.draft.damaged_fn {
            ui.colored_label(ERROR, "Fn 1 needs repair");
            caption(ui,"An older sleep setting replaced the Fn layer. Restore the vendor defaults, then review and apply.");
            if action(ui, "Restore Fn 1 defaults", false) {
                self.draft.reset_layer(1);
                self.layer = 1;
                self.review = false;
            }
        }
        let changes = self.changes();
        if changes.is_empty() {
            if action(ui, "Read keyboard", false) {
                self.request(hw, BoardRequest::Read);
            }
            if self.original.is_some() && action(ui, "Show onboard colors", false) {
                self.request(hw, BoardRequest::ShowPaint);
            }
        } else {
            caption(ui, "Pending changes");
            for change in &changes {
                ui.label(change);
            }
            if self.review {
                for (idx, name) in LAYERS.iter().enumerate() {
                    let original = self.original.as_ref().unwrap();
                    for slot in slots() {
                        let before = original.layers[idx][slot];
                        let after = self.draft.layers[idx][slot];
                        if before != after {
                            ui.small(format!(
                                "{name} / {}   {} → {}",
                                slot_name(slot),
                                describe(before, original),
                                describe(after, &self.draft)
                            ));
                        }
                    }
                }
                caption(ui,"This writes the listed settings to keyboard memory. A backup will be saved on this computer.");
                if action(ui, "Apply to keyboard", true) {
                    self.stop_recording();
                    let original = self.original.clone().unwrap();
                    let saved = (|| {
                        self.draft.validate().map_err(|e| e.to_string())?;
                        let dir = base()?.join("backups");
                        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                        let id = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_millis();
                        save_new(&dir.join(format!("{id}.json")), &original)
                    })();
                    match saved {
                        Ok(()) => self.request(
                            hw,
                            BoardRequest::Apply {
                                original: Box::new(original),
                                updated: Box::new(self.draft.clone()),
                            },
                        ),
                        Err(e) => self.result(Err(e)),
                    }
                }
                if ui.button(tr("Cancel")).clicked() {
                    self.review = false;
                }
            } else if action(ui, "Review changes", true) {
                self.review = true;
            }
            if ui.button(tr("Discard changes")).clicked() {
                self.stop_recording();
                self.draft = self.original.clone().unwrap();
                self.review = false;
                self.sequence = 0;
            }
        }
        notice(ui, &self.notice);
        divider(ui);
        ui.label(tr("Timing"));
        if picker(
            ui,
            "Wireless sleep",
            &mut self.draft.sleep_secs,
            &[
                (0, "Never"),
                (30, "30 seconds"),
                (60, "1 minute"),
                (90, "90 seconds"),
                (120, "2 minutes"),
                (180, "3 minutes"),
                (240, "4 minutes"),
                (300, "5 minutes"),
                (600, "10 minutes"),
                (900, "15 minutes"),
                (1200, "20 minutes"),
                (1800, "30 minutes"),
            ],
        ) {
            self.review = false;
        }
        let old_debounce = self.draft.debounce;
        slider(ui, "Debounce (ms)", &mut self.draft.debounce, 0..=4, 1.);
        if old_debounce != self.draft.debounce {
            self.review = false;
        }
        divider(ui);
        if ui.button(tr("Reset selected layer")).clicked() {
            self.draft.reset_layer(self.layer);
            self.review = false;
        }
        if ui.button(tr("Load factory defaults")).clicked() {
            self.stop_recording();
            self.draft = Board::default();
            self.sequence = 0;
            self.review = false;
        }
        caption(ui, "Changes stay in the editor until applied over USB.");
    }
    pub fn stage(&mut self, ui: &mut Ui, canvas: &mut KeyboardCanvasState) {
        if self.pending.is_some() {
            ui.spinner();
            return;
        }
        if segment(
            ui,
            "key-section",
            &mut self.page,
            &[
                (0, "Assignments"),
                (1, "Macros"),
                (2, "Profiles"),
                (3, "Onboard paint"),
            ],
        ) {
            self.stop_recording();
            self.confirm = None;
        }
        ui.add_space(12.);
        if self.original.is_none() {
            caption(ui,"Offline draft. Connect by USB and read the keyboard before editing onboard memory.");
        }
        let old = self.draft.clone();
        match self.page {
            0 => self.assignments(ui),
            1 => self.macros(ui),
            2 => self.profiles(ui),
            _ => {
                let frame: [Color; TOTAL_LEDS] = self.draft.paint.as_slice().try_into().unwrap();
                super::keyboard_canvas::render_keyboard(ui, &mut self.drawing, &frame, false);
                ui.add_space(18.);
                caption(
                    ui,
                    "Store one layout for Fn + 1. Use Paint to edit individual keys and gradients.",
                );
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Import from Paint")).clicked() {
                        self.draft.paint = canvas.custom_colors.to_vec();
                    }
                    if ui.button(tr("Copy to Paint")).clicked() {
                        canvas.custom_colors = frame;
                        self.result(Ok("Copied to Paint."));
                    }
                    if ui.button(tr("Default gaming layout")).clicked() {
                        self.draft.paint = Board::default().paint;
                    }
                });
            }
        }
        if self.draft != old {
            self.review = false;
        }
    }

    fn assignments(&mut self, ui: &mut Ui) {
        segment(
            ui,
            "key-layer",
            &mut self.layer,
            &[(0, "Default"), (1, "Fn 1"), (2, "Fn 2"), (3, "Tap")],
        );
        let mut colors = [Color::BLACK; TOTAL_LEDS];
        let map = &self.draft.layers[self.layer];
        for i in slots() {
            if map[i] != default_key(self.layer, i) {
                colors[i] = Color::new(70, 160, 255);
            } else if self.layer != 0 && map[i] != 0 {
                colors[i] = Color::new(85, 100, 116);
            }
        }
        draw_keyboard(ui, &mut self.drawing, &colors, false, Some(&mut self.slot));
        caption(
            ui,
            "Select a key or the knob. Blue marks custom assignments.",
        );
        ui.horizontal_wrapped(|ui| {
            ui.heading(slot_name(self.slot));
            let current = self.draft.layers[self.layer][self.slot];
            let factory = default_key(self.layer, self.slot);
            if self.layer == 1 && self.draft.damaged_fn {
                caption(ui, "Fn 1 unreadable");
            } else if current == factory {
                caption(ui, format!("Default · {}", describe(current, &self.draft)));
            } else {
                ui.label(format!("→ {}", describe(current, &self.draft)));
                caption(ui, format!("Default · {}", describe(factory, &self.draft)));
            }
            if ui.button(tr("Reset key")).clicked() {
                self.draft.layers[self.layer][self.slot] = default_key(self.layer, self.slot);
            }
        });
        if self.slot == FN && self.layer == 0 {
            caption(ui, "Fn is reserved for layer access.");
            return;
        }
        if self.layer == 1 && self.draft.damaged_fn {
            caption(ui, "Restore Fn 1 to edit this layer.");
            return;
        }
        picker(
            ui,
            "Assignment",
            &mut self.category,
            &[
                (0, "Keyboard"),
                (1, "Key combination"),
                (2, "Multimedia"),
                (3, "Mouse"),
                (4, "Commands"),
                (5, "Macro"),
                (6, "Disable"),
            ],
        );
        let value = match self.category {
            0 => {
                key_picker(ui, "Send key", &mut self.target, false);
                shortcut(0, self.target, 0)
            }
            1 => {
                ui.horizontal_wrapped(|ui| {
                    for (i, name) in [
                        "Ctrl", "Shift", "Alt", "Win", "R Ctrl", "R Shift", "R Alt", "R Win",
                    ]
                    .iter()
                    .enumerate()
                    {
                        let mut checked = self.mods & (1 << i) != 0;
                        if ui.checkbox(&mut checked, *name).changed() {
                            self.mods ^= 1 << i;
                        }
                    }
                });
                ui.columns(2, |u| {
                    key_picker(&mut u[0], "First key", &mut self.target, false);
                    key_picker(&mut u[1], "Second key", &mut self.extra, true);
                });
                shortcut(self.mods, self.target, self.extra)
            }
            2..=4 => {
                let choices: &[(&str, u32)] = match self.category {
                    2 => &MEDIA,
                    3 => &MOUSE,
                    _ => &COMMANDS,
                };
                let options = choices.iter().map(|&(n, v)| (v, n)).collect::<Vec<_>>();
                if !options.iter().any(|o| o.0 == self.action) {
                    self.action = options[0].0;
                }
                picker(ui, "Send", &mut self.action, &options);
                self.action
            }
            5 => {
                if !self.macro_picker(ui) {
                    return;
                }
                picker(
                    ui,
                    "Repeat",
                    &mut self.repeat,
                    &[
                        (1, "Cycle count"),
                        (2, "While held"),
                        (4, "Until another key"),
                    ],
                );
                if self.repeat == 1 {
                    slider(ui, "Cycles", &mut self.count, 1..=255, 1.);
                }
                u32::from_le_bytes([
                    3,
                    self.repeat,
                    if self.repeat == 1 { self.count } else { 1 },
                    self.sequence as u8,
                ])
            }
            _ => 0,
        };
        if ui
            .button(format!("Assign to {}", slot_name(self.slot)))
            .clicked()
        {
            self.draft.layers[self.layer][self.slot] = value;
            self.notice = None;
        }
    }

    fn macro_picker(&mut self, ui: &mut Ui) -> bool {
        if self.draft.macros.is_empty() {
            caption(ui, "Create a macro in Macros first.");
            return false;
        }
        self.sequence = self.sequence.min(self.draft.macros.len() - 1);
        let list: Vec<_> = self
            .draft
            .macros
            .iter()
            .enumerate()
            .map(|(i, m)| (i, m.name.as_str()))
            .collect();
        if picker(ui, "Macro", &mut self.sequence, &list) {
            self.playing = None;
            self.event = 0;
        }
        true
    }
    pub fn stop_recording(&mut self) {
        self.playing = None;
        if self.recording.take().is_some() {
            if let Some(m) = self.draft.macros.get_mut(self.sequence) {
                for c in self.held.drain(..).rev() {
                    m.steps.push(key_step(c, false));
                }
            }
        }
    }
    fn macros(&mut self, ui: &mut Ui) {
        if self.recording.is_some() {
            ui.heading(tr("Recording keys in this window"));
            caption(
                ui,
                "Press Esc to stop. Leaving the window or this page also stops recording.",
            );
            let mut stop = ui.button(tr("Stop recording")).clicked() || !ui.input(|i| i.focused);
            let m = &mut self.draft.macros[self.sequence];
            if !stop {
                ui.input(|i| {
                    for ev in &i.events {
                        if let egui::Event::Key {
                            key,
                            physical_key,
                            pressed,
                            repeat: false,
                            modifiers,
                            ..
                        } = ev
                        {
                            if *key == egui::Key::Escape {
                                stop = true;
                                break;
                            }
                            let Some(code) = event_usage(physical_key.unwrap_or(*key)) else {
                                continue;
                            };
                            let mut add = vec![];
                            for (flag, c) in [
                                (modifiers.ctrl, 0xe0),
                                (modifiers.shift, 0xe1),
                                (modifiers.alt, 0xe2),
                                (modifiers.mac_cmd, 0xe3),
                            ] {
                                if flag != self.held.contains(&c) {
                                    add.push((c, flag));
                                }
                            }
                            if *pressed != self.held.contains(&code) {
                                add.push((code, *pressed));
                            }
                            for (c, down) in add {
                                if m.steps.len() >= 990 {
                                    stop = true;
                                    break;
                                }
                                if down {
                                    self.held.push(c);
                                } else {
                                    self.held.retain(|v| *v != c);
                                }
                                let now = Instant::now();
                                if let Some(last) = m.steps.last_mut() {
                                    last.delay =
                                        (now - self.recording.unwrap()).as_millis().min(0xfffff)
                                            as u32;
                                }
                                self.recording = Some(now);
                                m.steps.push(key_step(c, down));
                            }
                        }
                    }
                });
            }
            ui.label(format!("{} events", m.steps.len()));
            if stop {
                self.stop_recording();
            }
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("New macro")).clicked() && self.draft.macros.len() < 100 {
                self.sequence = self.draft.macros.len();
                self.event = 0;
                let folder = self.folder.trim();
                self.draft.macros.push(Sequence {
                    name: format!(
                        "{}Macro {}",
                        if folder.is_empty() {
                            String::new()
                        } else {
                            format!("{folder}/")
                        },
                        self.sequence + 1
                    ),
                    steps: vec![],
                });
            }
            ui.label(tr("Folder"));
            ui.add(
                egui::TextEdit::singleline(&mut self.folder)
                    .hint_text("Games / Work")
                    .desired_width(135.)
                    .char_limit(16),
            );
        });
        if !self.macro_picker(ui) {
            return;
        }
        let idx = self.sequence;
        let in_use = self
            .draft
            .layers
            .iter()
            .flatten()
            .any(|word| *word as u8 == 3 && (*word >> 24) as usize == idx);
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Duplicate")).clicked() && self.draft.macros.len() < 100 {
                let mut m = self.draft.macros[idx].clone();
                m.name.push_str(" copy");
                self.sequence = self.draft.macros.len();
                self.draft.macros.push(m);
            }
            if ui
                .add_enabled(!in_use, egui::Button::new("Delete"))
                .on_disabled_hover_text("Remove assignments to this macro first")
                .clicked()
            {
                self.draft.macros.remove(idx);
                for word in self.draft.layers.iter_mut().flatten() {
                    if *word as u8 == 3 && (*word >> 24) as usize > idx {
                        *word -= 1 << 24;
                    }
                }
                self.sequence = 0;
                self.event = 0;
            }
        });
        if idx != self.sequence || idx >= self.draft.macros.len() {
            return;
        }
        let m = &mut self.draft.macros[idx];
        ui.horizontal(|ui| {
            ui.label(tr("Name"));
            ui.add(egui::TextEdit::singleline(&mut m.name).char_limit(30));
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Record keys")).clicked() {
                self.playing = None;
                self.recording = Some(Instant::now());
                ui.memory_mut(|mem| mem.stop_text_input());
            }
            if ui.button(tr("Insert key pair")).clicked() {
                let i = (self.event + 1).min(m.steps.len());
                self.event = i;
                m.steps.splice(
                    i..i,
                    [key_step(self.target, true), key_step(self.target, false)],
                );
            }
            if ui.button(tr("Insert click")).clicked() {
                let i = (self.event + 1).min(m.steps.len());
                self.event = i;
                m.steps.splice(
                    i..i,
                    [true, false].map(|down| Step {
                        kind: 2,
                        code: 1,
                        down,
                        delay: 50,
                    }),
                );
            }
            for (name, kind) in [("Move X", 3), ("Move Y", 4), ("Wheel", 5)] {
                if ui.button(name).clicked() {
                    let i = (self.event + 1).min(m.steps.len());
                    self.event = i;
                    m.steps.insert(
                        i,
                        Step {
                            kind,
                            code: 1,
                            down: false,
                            delay: 50,
                        },
                    );
                }
            }
        });
        if m.steps.is_empty() {
            caption(
                ui,
                "Record a sequence or insert events. Recording only reads focused window events.",
            );
            return;
        }
        self.event = self.event.min(m.steps.len() - 1);
        let total: u64 = m.steps.iter().map(|s| u64::from(s.delay)).sum();
        ui.horizontal(|ui| {
            caption(ui, format!("{} events · {} ms", m.steps.len(), total));
            ui.add(egui::Slider::new(&mut self.zoom, 0.5..=4.).text("Scale"));
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(tr(if self.playing.is_some() {
                    "Stop preview"
                } else {
                    "Preview macro"
                }))
                .clicked()
            {
                self.playing = if self.playing.is_some() {
                    None
                } else {
                    Some(Instant::now())
                };
            }
            if let Some(start) = self.playing {
                let elapsed = start.elapsed().as_millis() as u64;
                let mut end = 0u64;
                let mut active = vec![];
                for (i, step) in m.steps.iter().enumerate() {
                    if step.kind < 3 {
                        let key = if step.kind < 2 {
                            usage_name(step.code)
                        } else {
                            format!("Mouse {}", step.code)
                        };
                        if step.down {
                            active.push(key);
                        } else {
                            active.retain(|k| *k != key);
                        }
                    } else {
                        active.push(format!(
                            "{} {}",
                            ["X", "Y", "Wheel"]
                                .get(step.kind as usize - 3)
                                .unwrap_or(&"Unknown"),
                            step.code as i8
                        ));
                    }
                    end += step.delay as u64;
                    if end > elapsed {
                        self.event = i;
                        break;
                    }
                }
                if elapsed >= total {
                    self.playing = None;
                } else {
                    ui.label(format!("{elapsed} ms   {}", active.join(" + ")));
                    ui.ctx().request_repaint();
                }
            } else {
                caption(ui, "Preview runs here without sending keystrokes.");
            }
        });
        egui::ScrollArea::horizontal()
            .id_salt("timeline")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (i, s) in m.steps.iter().enumerate() {
                        let name = match s.kind {
                            0 | 1 => usage_name(s.code),
                            2 => format!("Mouse {}", s.code),
                            3 => "X".into(),
                            4 => "Y".into(),
                            _ => "Wheel".into(),
                        };
                        let state = if s.kind >= 3 {
                            format!("{}", s.code as i8)
                        } else if s.down {
                            "down".into()
                        } else {
                            "up".into()
                        };
                        if ui
                            .add_sized(
                                [(s.delay as f32 * self.zoom * 0.65).clamp(84., 500.), 54.],
                                egui::SelectableLabel::new(
                                    i == self.event,
                                    format!("{name} {state}\n{} ms", s.delay),
                                ),
                            )
                            .clicked()
                        {
                            self.event = i;
                        }
                    }
                });
            });
        if let Some((start, hold)) = press_timing(&m.steps, self.event) {
            caption(
                ui,
                format!(
                    "Start {start} ms   ·   Hold {hold} ms   ·   End {} ms",
                    start + hold
                ),
            );
        }
        let step = &mut m.steps[self.event];
        if step.kind < 2 {
            key_picker(ui, "Key", &mut step.code, false);
            step.kind = u8::from(step.code >= 0xe0);
        } else if step.kind == 2 {
            picker(
                ui,
                "Button",
                &mut step.code,
                &[
                    (1, "Left"),
                    (2, "Right"),
                    (4, "Middle"),
                    (8, "Back"),
                    (16, "Forward"),
                ],
            );
        } else {
            let mut amount = step.code as i8;
            ui.add(
                egui::DragValue::new(&mut amount)
                    .range(-127..=127)
                    .prefix("Distance "),
            );
            step.code = amount as u8;
        }
        if step.kind < 3 {
            segment(
                ui,
                "edge",
                &mut step.down,
                &[(true, "Press"), (false, "Release")],
            );
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Delay after event"));
            ui.add(
                egui::DragValue::new(&mut m.steps[self.event].delay)
                    .range(0..=0xfffff)
                    .suffix(" ms"),
            );
            let i = self.event;
            if ui.button(tr("Earlier")).clicked() && i > 0 {
                m.steps.swap(i, i - 1);
                self.event -= 1;
            }
            if ui.button(tr("Later")).clicked() && i + 1 < m.steps.len() {
                m.steps.swap(i, i + 1);
                self.event += 1;
            }
            if ui.button(tr("Remove")).clicked() {
                m.steps.remove(i);
            }
        });
        caption(
            ui,
            "Assign the macro to a key to set repeat count or hold behavior.",
        );
    }

    fn profiles(&mut self, ui: &mut Ui) {
        caption(ui,"Profiles store all four key layers, macros, timing and onboard paint. Loading a profile only changes the draft.");
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Profile name"));
            ui.text_edit_singleline(&mut self.profile);
            if ui.button(tr("Save as new")).clicked() {
                self.result(
                    profile_path(&self.profile)
                        .and_then(|p| save_new(&p, &self.draft))
                        .map(|_| "Profile saved."),
                );
            }
        });
        let Ok(root) = base() else { return };
        let mut files = fs::read_dir(&root)
            .into_iter()
            .flatten()
            .flatten()
            .map(|f| f.path())
            .filter(|f| f.extension().is_some_and(|x| x == "json"))
            .collect::<Vec<_>>();
        files.sort();
        for file in files {
            let name = file.file_stem().unwrap().to_string_lossy().to_string();
            ui.push_id(&name, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(&name);
                    if ui.button(tr("Load")).clicked() {
                        self.load_profile(&file);
                    }
                    if ui.button(tr("Copy")).clicked() {
                        self.result(
                            profile_path(&format!("{name} copy"))
                                .and_then(|p| save_new(&p, &load::<Board>(&file)?))
                                .map(|_| "Copied."),
                        );
                    }
                    if ui
                        .button(tr("Rename"))
                        .on_hover_text("Use the profile name entered above")
                        .clicked()
                    {
                        let r = profile_path(&self.profile).and_then(|to| {
                            if to.exists() {
                                Err("Name in use.".into())
                            } else {
                                fs::rename(&file, to).map_err(|e| e.to_string())
                            }
                        });
                        self.result(r.map(|_| "Renamed."));
                    }
                    if ui.button(tr("Delete")).clicked() {
                        self.confirm = Some(name.clone());
                    }
                    if self.confirm.as_ref() == Some(&name) {
                        if ui.button(tr("Confirm")).clicked() {
                            self.result(
                                fs::remove_file(&file)
                                    .map(|_| "Deleted.")
                                    .map_err(|e| e.to_string()),
                            );
                            self.confirm = None;
                        }
                        if ui.button(tr("Cancel")).clicked() {
                            self.confirm = None;
                        }
                    }
                });
            });
        }
        divider(ui);
        ui.label(tr("Import or export a Studio JSON file"));
        ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(f32::INFINITY));
        let path = PathBuf::from(self.path.trim().trim_matches('"'));
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Import profile")).clicked() {
                self.load_profile(&path);
            }
            if ui.button(tr("Export draft")).clicked() {
                self.result(save_new(&path, &self.draft).map(|_| "Exported."));
            }
            if ui.button(tr("Import macro")).clicked() {
                match load::<Sequence>(&path) {
                    Ok(m)
                        if self.draft.macros.len() < 100
                            && m.steps.len() <= 1023
                            && m.steps.iter().all(|s| s.kind <= 5) =>
                    {
                        self.sequence = self.draft.macros.len();
                        self.draft.macros.push(m);
                        self.result(Ok("Macro imported. Review it in Macros."));
                    }
                    Ok(_) => self.result(Err("Invalid macro or library full.".into())),
                    Err(e) => self.result(Err(e)),
                }
            }
            if let Some(m) = self.draft.macros.get(self.sequence) {
                if ui.button(tr("Export selected macro")).clicked() {
                    self.result(save_new(&path, m).map(|_| "Macro exported."));
                }
            }
        });
        caption(ui, format!("Profile folder  {}", root.display()));
        ui.collapsing("Automatic backups", |ui| {
            let mut entries: Vec<_> = fs::read_dir(root.join("backups"))
                .into_iter()
                .flatten()
                .flatten()
                .map(|f| f.path())
                .collect();
            entries.sort();
            for file in entries.into_iter().rev() {
                if ui
                    .button(format!(
                        "Load {}",
                        file.file_stem().unwrap().to_string_lossy()
                    ))
                    .clicked()
                {
                    self.load_profile(&file);
                }
            }
        });
    }
    fn load_profile(&mut self, path: &Path) {
        match load::<Board>(path).and_then(|b| {
            b.validate().map_err(|e| e.to_string())?;
            Ok(b)
        }) {
            Ok(b) => {
                self.draft = b;
                self.sequence = 0;
                self.review = false;
                self.result(Ok("Profile loaded into draft."));
            }
            Err(e) => self.result(Err(e)),
        }
    }
}
fn key_step(code: u8, down: bool) -> Step {
    Step {
        kind: u8::from(code >= 0xe0),
        code,
        down,
        delay: 50,
    }
}
fn event_usage(k: egui::Key) -> Option<u8> {
    use egui::Key::*;
    let name = match k {
        Delete => "del",
        PageUp => "pgup",
        PageDown => "pgdn",
        Backtick => "grave",
        OpenBracket => "lbracket",
        CloseBracket => "rbracket",
        Equals => "equal",
        _ => k.name(),
    };
    find_key_by_name(name).map(|k| k.hid_code)
}

/// Delays follow events. Other keys may be pressed while this one is held.
fn press_timing(steps: &[Step], index: usize) -> Option<(u64, u64)> {
    let step = steps.get(index)?;
    if step.kind >= 3 || !step.down {
        return None;
    }
    let span = steps[index + 1..]
        .iter()
        .position(|s| s.kind == step.kind && s.code == step.code && !s.down)?;
    let duration = |events: &[Step]| events.iter().map(|s| u64::from(s.delay)).sum();
    Some((
        duration(&steps[..index]),
        duration(&steps[index..=index + span]),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_counts_overlapping_keys_without_release_delay() {
        let steps = [
            key_step(0xe0, true),
            key_step(4, true),
            key_step(4, false),
            key_step(0xe0, false),
        ];
        assert_eq!(press_timing(&steps, 0), Some((0, 150)));
        assert_eq!(press_timing(&steps, 1), Some((50, 50)));
        assert_eq!(press_timing(&steps, 2), None);
        assert_eq!(press_timing(&steps[..3], 0), None);
    }

    #[test]
    fn stopping_recording_releases_held_keys_once() {
        let mut editor = Editor::default();
        editor.draft.macros.push(Sequence {
            name: "Test".into(),
            steps: vec![key_step(0xe0, true), key_step(4, true)],
        });
        editor.held = vec![0xe0, 4];
        editor.recording = Some(Instant::now());
        editor.stop_recording();
        editor.stop_recording();
        let steps = &editor.draft.macros[0].steps;
        assert_eq!(&steps[2..], &[key_step(4, false), key_step(0xe0, false)]);
        editor.draft.validate().unwrap();
    }
}
