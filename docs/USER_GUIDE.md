# Ajazz AK820 Max — User Guide (v2.3.1)

This comprehensive guide covers using, configuring, building, and packaging the cross-platform software suite for the **Ajazz AK820 Max** mechanical keyboard on Linux and Windows.

---

## Table of Contents

1. [Software Suite Overview](#1-software-suite-overview)
2. [Native GUI Studio (`ak820-gui`)](#2-native-gui-studio-ak820-gui)
3. [CLI Reference (`ak820ctl`)](#3-cli-reference-ak820ctl)
4. [Background Daemon (`ak820d`)](#4-background-daemon-ak820d)
5. [Installation & Upgrade Workflows](#5-installation--upgrade-workflows)
   - [NixOS Flakes & Module](#51-nixos-flakes--module)
   - [Universal Makefile & Installer](#52-universal-makefile--installer)
   - [Arch Linux (PKGBUILD)](#53-arch-linux-pkgbuild)
   - [Debian / Ubuntu](#54-debian--ubuntu)
   - [Fedora / RHEL / openSUSE (RPM)](#55-fedora--rhel--opensuse-rpm)
6. [Troubleshooting & FAQ](#6-troubleshooting--faq)

---

## 1. Software Suite Overview

The Ajazz AK820 Max Linux suite consists of three tightly-integrated components:

1. **`ak820-gui`**: A graphical studio written in Rust using `egui` and `eframe`. Provides an interactive 75% 82-key visual canvas, per-key RGB custom painting, a 20-effect lighting studio, a real-time 10-band audio FFT spectrum analyzer, and battery/power hardware controls.
2. **`ak820ctl`**: A command-line control tool for fast status queries, shell scripts, hotkeys, and headless terminal usage.
3. **`ak820d`**: A background user daemon communicating over a Unix domain socket (`/run/user/$UID/ajazz-ak820.sock`) on Linux or Named Pipe (`\\.\pipe\ajazz-ak820-<user>`) on Windows, handling hardware state, typing-reactive capture, and continuous music visualization without requiring open terminals.

---

## 2. Native GUI Studio (`ak820-gui`)

Launch the GUI from your desktop application launcher or via command line:

```bash
ak820-gui

# Or specify an initial tab:
ak820-gui --tab music
ak820-gui --tab effects
ak820-gui --tab canvas
ak820-gui --tab keys
ak820-gui --tab hardware
```

### 2.1 Toolbar and preview

The toolbar shows the connection and, when available, battery level. Pick a view to open its settings beside the keyboard. On narrow windows the settings appear below the preview. Click **Keyboard preview** to collapse or expand it.

### 2.2 Lighting

Choose **Built-in** for firmware effects or **Typing** for effects triggered by keypresses. Adjust brightness, speed and direction where available. Choose **Solid** to use a swatch, color picker or hex code.

Typing effects use `ak820d` to stream colors to the keyboard even when Studio is in the background. Studio starts the bundled daemon on Windows or requests the `ak820d.service` user service on Linux when needed. If your Linux installation lacks the service, run `ak820d` manually and select **Apply to Keyboard**. The daemon needs permission to read keyboard events.

Save colors to reuse them in Lighting and Paint. Firmware effects use the nearest supported preset. For exact RGB values, use Paint. Scroll and Storm require the daemon to keep running.

Changes are sent live. **Apply to Keyboard** resends the settings, for example after reconnecting. **Pause Preview** only pauses the on-screen animation.

### 2.3 Audio

Select desktop audio or microphone input, choose a style and color, then click **Start Visualizer**. The spectrum displays 16 bands. Adjust sensitivity or expand **Advanced** for the noise gate, decay speed, peak hold and frame rate.

Choose a **Fullscreen graphic** and click **Party Fullscreen** or press **F11**. Chaos reads the selected input at display refresh. Chaos2 uses the original spectrum meters and bass pulse. Both use the live keyboard colors. Silk, Horizon and Warp react to sudden changes in bass and across the spectrum before the keyboard meters smooth them out. Each hit drives motion and color sweeps using your selected color mode. These scenes reproduce the original five keyboard styles. For newer keyboard styles, they use the original spectrum for screen colors while the LEDs keep the selected style.

| Key | Graphic | Response to music |
| --- | --- | --- |
| 1 | Chaos | Bass pulses the ring. Mids bend the inner traces, percussion sends a ripple outward and treble scatters rays. |
| 2 | Chaos2 | The original audio ball pulses with the bass and displays a mirrored spectrum. |
| 3 | Silk | Each beat sends two bright folds outward through the ribbons. High frequencies add fine ripples. |
| 4 | Horizon | Beats lift and expand the sun, sending a bright wave across the grid. The spectrum lifts the ridgelines. |
| 5 | Warp | Stars surge outward on each beat. Bass stretches their trails and treble lights the central flare. |

In fullscreen, press **1–5**, use the **left and right arrow keys**, or move the pointer to reveal the scene selector. Switching scenes keeps the audio and lighting running. Press **Esc**, press **F11** again or double-click the backdrop to return. Update and restart `ak820d` with the GUI to keep randomized colors in sync.

Switching to Lighting or a live Paint preview gives that view control of the keyboard and stops audio visualization.

### 2.4 Paint

Click keys to toggle selection, drag across a group or use the shortcuts below the keyboard. **Deselect** clears the selection.

- **Solid** applies a swatch or custom color to selected keys. With no selection, all keys are painted.
- **Gradient** blends two or three colors. Choose a direction and enable **Selected keys only** to limit the fill to your selection.
- **Themes** recolors the whole keyboard.

Turn off **Live preview on keyboard** to try edits on screen. Use **Save to Keyboard** for the running driver. To store the layout on the device, open **Keys → Onboard paint**.

### 2.5 Keys

Connect by USB and open **Keys**. Wait for **Keyboard data verified**. Reading a keyboard replaces the editor draft, so save offline work as a profile first.

- **Assignments** lets you select a layer, click a key or the knob, choose an action and assign it. The base Fn key stays reserved.
- **Macros** lets you record keys in the focused window, insert mouse or key events, edit delays and preview timing onscreen. Press **Esc** to stop recording. Assign the macro under **Assignments** to choose its repeat mode.
- **Profiles** saves the layers, macro library, timing and onboard paint together. Import and export use Studio JSON. Loading a profile replaces the draft.
- **Onboard paint** lets you import the current Paint canvas or copy the stored layout back to Paint. After applying, **Show onboard colors** activates that layout and stops live streaming.
- **Timing** offers sleep presets from 30 seconds to 30 minutes, Never, and debounce from 0 to 4 ms.

Choose **Review changes** and check each assignment. **Apply to keyboard** saves a local backup and writes the changes. **Discard changes** returns to the last read. If the board changed elsewhere, save the draft as a profile and reread it before trying again.

If Studio shows **Fn 1 needs repair**, an older sleep command has overwritten that layer. **Restore Fn 1 defaults** prepares a replacement. Review the changes and apply only if you want the default bindings. Existing backups are available under **Profiles → Automatic backups**.

### 2.6 Device

Choose automatic detection, USB, wireless or Bluetooth. Click **Refresh** to rescan. Open **Device path** for the device node and bus. The wireless sleep timer supports 5, 15 or 30 minutes, or Never.

**Reduce Motion** limits interface animations. Lighting effects and audio visualization continue. Device also includes the language selector, daemon startup option and optional update checks. On Windows, enable **Close to system tray** to hide Studio when closing its window. **Exit Studio** quits it. An update check looks for a newer GitHub release and leaves installation up to you.

---

## 3. CLI Reference (`ak820ctl`)

```bash
# Query status and battery
ak820ctl status

# List detected devices
ak820ctl devices

# Set effects
ak820ctl effect --mode breathing --brightness 5 --speed 4
ak820ctl effect --mode sine-wave --direction left
ak820ctl effect --mode spectrum

# Set solid static color
ak820ctl static --color "#00F2FE"

# Launch music sync
ak820ctl music --style spectrum --sensitivity 1.2 --fps 60

# Paint specific keys
ak820ctl key --name wasd --color "#00FF88"
ak820ctl key --name space --color "#A855F7"

# Set sleep timeout (0 = never)
ak820ctl sleep --minutes 15
```

---

## 4. Background Daemon (`ak820d`)

The daemon runs silently in the background, listening on `/run/user/$UID/ajazz-ak820.sock`.

```bash
# Start manually:
ak820d

# Enable and start via systemd user unit:
systemctl --user enable --now ak820d.service

# Check daemon logs:
journalctl --user -u ak820d.service -f
```

---

## 5. Installation & Upgrade Workflows

### 5.1 NixOS Flakes & Module

#### Direct execution with zero installation:
```bash
nix run github:AayamPokhrel/AJAZZ_AK820MAX_LINUX_DRIVER#gui
```

#### System configuration (`configuration.nix` or `flake.nix`):
```nix
{
  inputs.ajazz-ak820-max.url = "github:AayamPokhrel/AJAZZ_AK820MAX_LINUX_DRIVER";

  outputs = { self, nixpkgs, ajazz-ak820-max, ... }: {
    nixosConfigurations.myhostname = nixpkgs.lib.nixosSystem {
      modules = [
        ajazz-ak820-max.nixosModules.default
        {
          hardware.ajazz-ak820-max.enable = true;
          hardware.ajazz-ak820-max.daemon.enable = true;
        }
      ];
    };
  };
}
```

#### Updating on NixOS:
```bash
nix flake update ajazz-ak820-max
sudo nixos-rebuild switch
```

---

### 5.2 Universal Makefile & Installer

Works on any Linux distribution with Rust or Nix installed:

```bash
git clone https://github.com/AayamPokhrel/AJAZZ_AK820MAX_LINUX_DRIVER.git
cd AJAZZ_AK820MAX_LINUX_DRIVER

# Install binaries, udev rules, systemd service, desktop entry & icons
sudo make install

# Update to latest git release and re-install atomically:
sudo make update

# Uninstall cleanly:
sudo make uninstall
```

---

### 5.3 Arch Linux (PKGBUILD)

```bash
cd packaging/arch
makepkg -si
```

---

### 5.4 Debian / Ubuntu

Install required build dependencies:
```bash
sudo apt-get install build-essential pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev
```

Build and install via Makefile or generate `.deb`:
```bash
sudo make install
```

---

### 5.5 Fedora / RHEL / openSUSE (RPM)

Install RPM build tools:
```bash
sudo dnf install rpm-build cargo alsa-lib-devel systemd-devel wayland-devel libxkbcommon-devel
rpmbuild -ba packaging/rpm/ajazz-ak820-max.spec
```

---

## 6. Troubleshooting & FAQ

### Q: "Permission denied opening /dev/hidraw*"
Ensure the udev rule is installed and reloaded:
```bash
sudo cp nix/70-ajazz-ak820.rules /etc/udev/rules.d/
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
```
Unplug and replug the USB dongle or cable. Verify your user belongs to the `input` group:
```bash
groups | grep input
```

### Q: "Audio reactive mode does not react to desktop sound"
Make sure your audio server (PipeWire or PulseAudio) has a monitor device. In PipeWire, `pavucontrol` can verify your output sink has an active monitor stream.
You can also increase the sensitivity gain slider in `ak820-gui` or pass `--sensitivity 2.0` in CLI.

### Q: "Does the GUI work on Wayland?"
Yes! `ak820-gui` uses hardware-accelerated OpenGL (`glow`) and native Wayland protocol client libraries (`wayland-client`, `libxkbcommon`). It runs natively under GNOME Wayland, KDE Plasma Wayland, Hyprland, Sway, and Cosmic Desktop.
