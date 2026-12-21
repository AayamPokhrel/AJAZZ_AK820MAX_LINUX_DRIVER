# Ajazz AK820 Max — User Guide (v3.0.0)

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
ak820-gui --tab hardware
```

### 2.1 Toolbar and preview

The floating toolbar shows the connection and, when available, battery level. Pick a view to open its settings beside the keyboard. On narrow windows the settings appear below the preview. Click **Keyboard preview** to collapse or expand it.

### 2.2 Lighting

Click a miniature keyboard below the preview to switch directly to Spectrum, Sine wave, Horizontal ripple or Twinkle. The samples show the default colors. Changing the effect keeps your brightness and color settings.

Choose **Built-in** for firmware effects or **Typing** for effects triggered by keypresses. Typing effects on the physical keyboard require `ak820d`. Adjust brightness, speed and direction where available. Choose **Solid** to use a swatch, color picker or hex code.

Changes are sent live. **Apply to Keyboard** resends the settings, for example after reconnecting. **Pause Preview** only pauses the on-screen animation. Use **Device → Reduce Motion** to stop the background animation and interface transitions while keeping the keyboard preview live.

### 2.3 Audio

Select desktop audio or microphone input, choose a style and color, then click **Start Visualizer**. The spectrum displays 16 bands. Adjust sensitivity or expand **Advanced** for the noise gate, decay speed, peak hold and frame rate.

Click **Party Fullscreen** or press **F11** for the bass-reactive ring. Press **Esc**, press **F11** again or double-click to return while keeping the visualizer running. Update and restart `ak820d` with the GUI to keep randomized colors in sync.

Switching to Lighting or a live Paint preview gives that view control of the keyboard and stops audio visualization.

### 2.4 Paint

Click keys to toggle selection, drag across a group or use the shortcuts below the keyboard. **Deselect** clears the selection.

- **Solid** applies a swatch or custom color to selected keys. With no selection, all keys are painted.
- **Gradient** blends two or three colors. Choose a direction and enable **Selected keys only** to limit the fill to your selection.
- **Themes** recolors the whole keyboard.

Turn off **Live preview on keyboard** to try edits on screen. Use **Save to Keyboard** to upload the layout.

### 2.5 Device

Choose automatic detection, USB, wireless or Bluetooth. Click **Refresh** to rescan. Open **Device path** for the device node and bus. The wireless sleep timer supports 5, 15 or 30 minutes, or Never.

**Reduce Motion** disables the toolbar and switch animations for this session. Lighting effects and audio visualization continue.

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
