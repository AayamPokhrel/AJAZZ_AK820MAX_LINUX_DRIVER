# AK820 Max vendor comparison

Windows v2.3.0, 24 December 2026. This comparison covers the supplied AK820MAX package and a wired `258A:010C` keyboard. It distinguishes options enabled for this model from text shared across other products. It does not certify identical hardware behavior.

## Evidence

- The installed and extracted `OemDrv.exe` match. SHA-256 is `fc7109b0467602a7624b2a83402bae12255ad5ad2e9483a2c4750c584231c06c`.
- The package uses `Cfg.ini`, `Dev/kb/{Wired,Thr}/KB.ini` and English and Simplified Chinese text resources. Both keyboard profiles specify protocol family `Fw=24`. The receiver is `3554:FA09`.
- REA and Ghidra identified profile parsing at `0x410860`, lighting filters at `0x42d5c0`, the apply path at `0x48d1d0`, settings at `0x48ce20`, key encoding at `0x48be30`, matrix and macro layout at `0x48c8e0`, and events at `0x48c510`. See the [protocol notes](PROTOCOL.md#22-wired-usb-mode-258a010c).
- USB reads checked the settings, key layers, paint, default palette and empty macro library. The latest read matched all four Studio default maps, including the knob and 35 Fn 1 assignments. It showed 300 seconds of sleep and 2 ms of debounce. Fn 2 and Tap were empty. Key and macro writes were tested with a simulated transport. Physical playback and retention across power cycles still need testing.

## Settings and coverage

| Vendor feature | Studio equivalent | Scope and differences |
| --- | --- | --- |
| Model, device detection and version | Device, connection indicator, refresh and path | USB firmware field comes from the device version descriptor. Battery and charging are unavailable without a power report, including during streaming. |
| Lighting | Lighting → Built-in | The 15 unmasked numbered effects, Off and the user-defined layout are represented. Retro snake and Neon stream are new. Scroll and Storm use live frames. Slot 9 is masked. |
| Speed, brightness, color and direction | Lighting → Built-in | Five levels where supported. The model disables direction. Spectrum, Windmill, Waterfall and Blossom disable solid color. Arbitrary colors use the nearest preset for firmware effects. Saved swatches are local, and Paint supports exact RGB. Firmware palette editing remains unverified. |
| Color groups and selection | Paint → Solid, Gradient and Themes | Drag or select groups, save and remove swatches, randomize or clear. Use Keys → Onboard paint for the single configured gaming layout. |
| Music | Audio → Keyboard style | Ten audio-reactive styles, gain through Sensitivity, smoothing through decay and peak controls, source selection, colors and five fullscreen scenes. These are original visual approximations. |
| Keyboard, shortcuts and disabled keys | Keys → Assignments | Default, Fn 1, Fn 2 and Tap, including the knob press. Base Fn is reserved. Physical activation of Fn 2 and Tap remains unverified. |
| Mouse, multimedia and commands | Keys → Assignments | Eight mouse actions, 20 media and system controls, and the 12 named commands. The vendor's command entry 10 is blank. OS support for individual shortcuts varies. |
| Macro library and editor | Keys → Macros | Focused-window recording, manual key and mouse events, movement, delays, timeline scale, timing preview, rename, copy and delete. Folder names are prefixes. Choose cycle count, while held or until another key when assigning. Preview does not send input. |
| Profile operations | Keys → Profiles | Save, load, copy, rename, delete, import, export and automatic local backups. Studio JSON covers key layers, macros, timing and onboard paint. Vendor binary files and audio preferences are outside this format. |
| Sleep and debounce | Keys → Timing, Device quick presets | Never or timed sleep and 0–4 ms debounce. Hardware edits in Keys require USB. The old erroneous Fn 1 write has been removed. |
| Apply and restore | Keys → Review changes | Apply verifies the original snapshot, saves a local backup, writes changed blocks and checks readback. On failure it attempts rollback. Reset a key, a layer or the editable board settings. This does not reflash firmware or erase the entire device. |
| Global options | Device | Login startup, Windows tray behavior, English and partial Simplified Chinese, reduced motion, manual and optional launch checks for driver releases. Checks do not install updates. |

## Boundaries

The shared strings also refer to mouse DPI, extra gaming banks and firmware upgrades. This keyboard profile selects one gaming bank. Cloud support and local updates are disabled and the update directory is commented out. No firmware flashing or cloud service was added. The new onboard editor requires a wired connection. Wireless onboard transfers, proprietary file compatibility, full translation coverage and Linux hardware behavior have not been verified.

## Testing on a keyboard

1. Open **Keys** over USB. Wait for verification and save the current state in **Profiles**. If an older build damaged Fn 1, the repair action appears only for the recognized pattern.
2. In **Macros**, create a short sequence, preview the timing, and try JSON export and import. Review or discard changes without writing to the device.
3. For a physical test, use a spare key for a harmless single-key assignment. Review, apply, reread and test it in an empty editor. Restore the saved profile afterward. Test a short macro the same way.
4. Change only the sleep timer, apply it and reread. Check that Fn shortcuts still work. Restore the original timing.
5. Check Retro snake and Neon stream. Import a Paint layout, review and apply it, then try **Show onboard colors**. Compare with the saved profile before restoring it.
6. Try the ten Audio styles against the same input and check the keyboard alongside each fullscreen scene. Check the Windows tray, language and startup controls under **Device**.
