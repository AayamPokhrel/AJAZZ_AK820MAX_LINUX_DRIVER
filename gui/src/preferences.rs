use crate::theme::*;
use ajazz_rgb::PersistentConfig;
use serde::{Deserialize, Serialize};
use std::{fs, process::Command, sync::mpsc::Receiver};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub reduce: bool,
    chinese: bool,
    tray: bool,
    auto_update: bool,
    #[serde(skip)]
    startup: bool,
    #[serde(skip)]
    check: Option<Receiver<String>>,
    #[serde(skip)]
    message: String,
    #[serde(skip)]
    quit: bool,
}

fn command(name: &str) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new(
            std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default())
                .join("System32")
                .join(format!("{name}.exe")),
        );
        cmd.creation_flags(0x08000000);
        cmd
    }
    #[cfg(not(windows))]
    Command::new(name)
}
#[cfg(windows)]
fn startup(enable: Option<bool>) -> bool {
    let mut reg = command("reg");
    reg.args([
        match enable {
            Some(true) => "add",
            Some(false) => "delete",
            None => "query",
        },
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
        "/v",
        "AjazzAK820MaxDaemon",
    ]);
    if let Some(on) = enable {
        if on {
            let Ok(exe) = std::env::current_exe() else {
                return false;
            };
            reg.args([
                "/t",
                "REG_SZ",
                "/d",
                &format!("\"{}\"", exe.with_file_name("ak820d.exe").display()),
            ]);
        }
        reg.arg("/f");
    }
    reg.output().is_ok_and(|r| r.status.success())
}
#[cfg(not(windows))]
fn startup(enable: Option<bool>) -> bool {
    command("systemctl")
        .args([
            "--user",
            match enable {
                None => "is-enabled",
                Some(true) => "enable",
                Some(false) => "disable",
            },
            "ak820d.service",
        ])
        .output()
        .is_ok_and(|r| r.status.success())
}

fn newer(tag: &str) -> Option<bool> {
    fn version(s: &str) -> Option<[u32; 3]> {
        s.trim_start_matches('v')
            .split('.')
            .map(str::parse)
            .collect::<Result<Vec<_>, _>>()
            .ok()?
            .try_into()
            .ok()
    }
    Some(version(tag)? > version(env!("CARGO_PKG_VERSION"))?)
}
impl Preferences {
    pub fn new() -> Self {
        let mut p: Self = PersistentConfig::config_path()
            .and_then(|f| fs::read(f.with_file_name("preferences.json")).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        p.startup = startup(None);
        if p.auto_update {
            p.check_release();
        }
        crate::theme::set_chinese(p.chinese);
        p
    }
    fn check_release(&mut self) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.check = Some(rx);
        self.message = "Checking GitHub…".into();
        std::thread::spawn(move || {
            let result=command("curl").args(["--disable","--max-time","10","--fail","--silent","--user-agent","AK820Max-Studio",
                "https://api.github.com/repos/AayamPokhrel/AJAZZ_AK820MAX_LINUX_DRIVER/releases/latest"])
                .output().ok().filter(|r|r.status.success())
                .and_then(|r|serde_json::from_slice::<serde_json::Value>(&r.stdout).ok())
                .and_then(|v|{let tag=v["tag_name"].as_str()?;Some(if newer(tag)?{format!("Update available · {tag}")}else{format!("No newer release · latest {tag}")})});
            let _ = tx.send(result.unwrap_or_else(|| {
                "Could not check for updates. Open Releases to check manually.".into()
            }));
        });
    }
    pub fn controls(&mut self, ui: &mut egui::Ui, reduce: bool) {
        let mut changed = self.reduce != reduce;
        self.reduce = reduce;
        let mut auto = self.startup;
        if toggle(ui, "Start daemon at login", &mut auto) {
            if startup(Some(auto)) {
                self.startup = auto;
            } else {
                self.message = "Could not change startup settings.".into();
            }
        }
        #[cfg(windows)]
        {
            changed |= toggle(ui, "Close to system tray", &mut self.tray);
        }
        if picker(
            ui,
            "Language",
            &mut self.chinese,
            &[(false, "English"), (true, "简体中文")],
        ) {
            changed = true;
            crate::theme::set_chinese(self.chinese);
        }
        changed |= toggle(ui, "Check for updates at launch", &mut self.auto_update);
        if changed {
            if let Some(p) = PersistentConfig::config_path() {
                let path = p.with_file_name("preferences.json");
                if let Some(dir) = path.parent() {
                    let _ = fs::create_dir_all(dir);
                }
                if fs::write(path, serde_json::to_vec_pretty(self).unwrap()).is_err() {
                    self.message = "Could not save preferences.".into();
                }
            }
        }
        if let Some(rx) = &self.check {
            if let Ok(r) = rx.try_recv() {
                self.message = r;
                self.check = None;
            }
        }
        if ui
            .add_enabled(
                self.check.is_none(),
                egui::Button::new(tr("Check for updates")),
            )
            .clicked()
        {
            self.check_release();
        }
        caption(ui, &self.message);
        ui.hyperlink_to(
            tr("Releases"),
            "https://github.com/AayamPokhrel/AJAZZ_AK820MAX_LINUX_DRIVER/releases/latest",
        );
        if self.tray && ui.button(tr("Exit Studio")).clicked() {
            self.quit = true;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
    pub fn handle_close(&mut self, _ctx: &egui::Context, _frame: &eframe::Frame) {
        #[cfg(windows)]
        if self.tray
            && !self.quit
            && _ctx.input(|i| i.viewport().close_requested())
            && tray::hide(_frame)
        {
            _ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
    }
}

#[cfg(windows)]
mod tray {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Foundation::HWND,
        UI::{Shell::*, WindowsAndMessaging::*},
    };
    const MESSAGE: u32 = WM_APP + 0x142;
    fn data(hwnd: HWND) -> NOTIFYICONDATAW {
        let mut info: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as _;
        info.uID = 820;
        info.hWnd = hwnd;
        info
    }
    unsafe extern "system" fn notify(
        hwnd: HWND,
        msg: u32,
        w: usize,
        l: isize,
        id: usize,
        _: usize,
    ) -> isize {
        let restore = msg == MESSAGE && matches!(l as u32, WM_LBUTTONUP | WM_RBUTTONUP);
        if restore || msg == WM_NCDESTROY {
            Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
            RemoveWindowSubclass(hwnd, Some(notify), id);
            if restore {
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
                return 0;
            }
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
    pub fn hide(frame: &eframe::Frame) -> bool {
        let Ok(handle) = frame.window_handle() else {
            return false;
        };
        let RawWindowHandle::Win32(win) = handle.as_raw() else {
            return false;
        };
        let hwnd = win.hwnd.get() as HWND;
        let mut info = data(hwnd);
        info.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        info.uCallbackMessage = MESSAGE;
        for (dst, c) in info
            .szTip
            .iter_mut()
            .zip("Open AK820 Max Studio".encode_utf16())
        {
            *dst = c;
        }
        // The window belongs to this UI thread. Install the restore callback
        // before hiding, and leave the window accessible on shell failure.
        unsafe {
            info.hIcon = SendMessageW(hwnd, WM_GETICON, ICON_SMALL as usize, 0) as _;
            if info.hIcon.is_null() {
                info.hIcon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION);
            }
            if SetWindowSubclass(hwnd, Some(notify), 820, 0) == 0 {
                return false;
            }
            if Shell_NotifyIconW(NIM_ADD, &info) == 0 {
                RemoveWindowSubclass(hwnd, Some(notify), 820);
                return false;
            }
            ShowWindow(hwnd, SW_HIDE);
        }
        true
    }
}
