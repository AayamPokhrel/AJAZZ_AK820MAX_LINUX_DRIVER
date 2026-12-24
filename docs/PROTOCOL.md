# Ajazz AK820 Max USB/HID Protocol Specification

Reconstructed through static reverse engineering of `/home/aayam422h/AJAZ/AJAZZ_AK820_MAX_driver_V1.0/ajaz_ak820max.exe` (`OemDrv.exe` v2.00, `KB.ini`, `audiobar.txt`) and cross-referencing Linux reference implementations (`morluto/rea`, `prasoondev/ajazz-linux`, `gohv/EPOMAKER-Ajazz-AK820-Pro`). Validated against active hardware connected over Linux USB and 2.4GHz wireless.

---

## 1. Hardware Variants & Device Identification

The Ajazz AK820 Max series ships with two distinct USB/HID controller architectures across different manufacturing batches:

| Revision | Mode | USB VID:PID | Device String | Configuration Interface |
|---|---|---|---|---|
| **BY-COMBO (Current)** | Wired USB | `258A:010C` | "BY Tech Gaming Keyboard" | Interface 1 (`UsagePage 0xFF00, Usage 0x0001`), Feature Reports |
| **BY-COMBO (Current)** | 2.4GHz Wireless | `3554:FA09` | "Compx 2.4G Wireless Receiver" | Interface 1 (`UsagePage 0xFF02, Usage 0x0002`), Report ID `0x13` & Feature `0x06` |
| **Shinetek / EVision** | Wired USB | `1A2C:A036` | "Shinetek Technology AK820" | Interface 0 (`UsagePage 0xFF02, Usage 0x0002`), 64-byte framed reports |
| **Shinetek / EVision** | 2.4GHz Wireless | `1A2C:8FFF` | "2.4 Wireless Device" | Interface 0 (`UsagePage 0xFF02, Usage 0x0002`), 64-byte framed reports |

---

## 2. Protocol Specification: Revision BY-COMBO (`258A:010C` & `3554:FA09`)

### 2.1 2.4GHz Wireless Mode (`3554:FA09`)

#### Framing
Communication over the configuration interface (Report ID `0x13`) uses fixed 20-byte packets:
```
Offset  0:  0x13  (Report ID)
Offset  1:  0x15  (Header magic / Command group)
Offset  2:  Command byte (e.g., 0x88 for live RGB stream, 0x8E for custom RGB, 0x07 for effect)
Offset  3:  Chunk sequence counter (0, 1, 2, ...)
Offset 4..17: 14 bytes payload data
Offset 18:  Sub-parameter / padding (0x00)
Offset 19:  Checksum: modulo-256 sum of bytes 0..18
```
Checksum formula:
$$\text{Checksum} = \left(\sum_{i=0}^{18} \text{Packet}[i]\right) \pmod{256}$$

#### Battery & Status Query
Queried via **HID Feature Report ID 0x06** (8 bytes total):
```
Host -> Device (Get Feature 0x06):
Offset 0: 0x06

Device -> Host Reply:
Offset 0: 0x06 (Report ID)
Offset 1: 0x00
Offset 2: Power State (0x01 = Charging, 0x02 = On Battery, 0x03 = Fully Charged)
Offset 3: Battery Level (0x64 = 100%, 0x00..0x64)
Offset 4..7: Internal flags and CRC (e.g. 64 64 C9 6B)
```

#### Live Music RGB Streaming
- Stream command: `0x88`
- Total matrix: 108 LEDs $\times$ 3 bytes (R, G, B) = 324 bytes.
- Transmitted as 24 sequential 20-byte packets carrying 14 bytes of RGB payload each.
- Streaming frame rates: 20–60 FPS.

---

### 2.2 Wired USB mode (`258A:010C`)

The FW 24 USB editor uses **HID Feature Reports** with **Report ID 0x06** (520 bytes total). The onboard memory operations below have only been checked over USB.
Reference functions in the vendor application (`OemDrv.exe`, v2.00)
- `CDevG5KB::AccessData` at `0x0048abe0`
- `CDevG5KB::SetLED` at `0x0048b2d0`
- `CDevG5KB::GetLED` at `0x0048b320`
- `CDevG5KB::SetLedRgbTab` at `0x0048b970`
- `CDevG5KB::GetLedRgbTab` at `0x0048b9c0`
- `CDevG5KB::SetMatrix` at `0x0048ae20`
- `CDevG5KB::GetMatrix` at `0x0048ae70`
- `CDevG5KB::GetPassword` at `0x00487080` (Report ID 0x05, 6 bytes: `[0x05, 0x81, 0x02, 0x00, 0x01, 0x00]`)

#### Universal 8-Byte Framing Header
All 520-byte Feature Reports use the following header:
```
Offset 0: 0x06 (HID Report ID)
Offset 1: cmd (e.g. 0x04 SetLED, 0x84 GetLED, 0x0A SetLedRgbTab, 0x8A GetLedRgbTab, 0x03 SetMatrix, 0x83 GetMatrix)
Offset 2: command-specific subcommand (0x00 for factory GetLED and SetLED)
Offset 3: 0x00
Offset 4: total_chunks ((len + 511) / 512, normally 0x01)
Offset 5: chunk_index (0x00)
Offset 6: chunk_len & 0xFF
Offset 7: (chunk_len >> 8) & 0xFF
Offset 8..8+chunk_len: Payload data
Offset 8+chunk_len..520: 0x00 padding
```

#### Lighting Effects (cmd = 0x04 SetLED / 0x84 GetLED, 128 bytes payload)
```
payload[9]: 0x00 for built-in effects
payload[10]: Hardware effect ID
  0: Off
  1: Static (Fixed on)
  2: Breathing (Respire)
  3: Spectrum (Rainbow)
  4: Flash away
  5: Raindrops
  6: Kaleidoscope (Rainbow wheel)
  7: Ripple (Ripples shining)
  8: Twinkle (Stars twinkle)
  9: Shadow disappear (masked, do not select)
  10: Retro snake
  11: Neon stream
  12: Key reactive (Reaction)
  13: Sine wave
  14: Retinue scanning (masked, do not select)
  15: Windmill
  16: Waterfall
  17: Blossom
  18: Rotating storm (masked, do not select)
  21: Onboard paint (payload[9] = 1, payload[11] = 0x20)
  22: Live RGB stream
payload[56..58]: FF FF

Per-effect configuration at 0x3a + (hw_id - 1) * 2, except Off:
  byte 0: brightness (0..4)
  byte 1: (speed << 4) | palette_index
          speed 0..4, unused for Static
          0 red, 1 green, 2 blue, 3 yellow, 4 magenta, 5 cyan, 6 white, 7 rainbow

Magic trailer:
  payload[126]: 0x5A
  payload[127]: 0xA5
```

For the AK820 MAX, use the first column of each `LedOpt` in the Wired and Thr `KB.ini` profiles.
The second column selects the vendor preview. The label comes from the corresponding
`tc_kb_led` entry in `Text/en/text.xml`. The FW 24 configuration builder at `0x0048ce20`
in the supplied OemDrv.exe updates per-effect settings in the existing GetLED block.
Both profiles set `LedMask=0x22100`. OemDrv.exe at `0x0042d5c0` skips entries when
bit `index - 1` is set, excluding slots 9, 14 and 18. The keyboard can echo these
IDs without lighting the LEDs. For Scroll and Storm, ak820d sends live RGB frames
using mode 22 and the same animation clock as the preview.

Both profiles disable direction. Spectrum, Windmill, Waterfall and Blossom
also disable solid colors. Both legacy ripple names select the same key-triggered effect.

#### Live Music Frame Streaming (cmd = 0x08 SendMusicData, 378 bytes payload)
Reconstructed directly from `OemDrv.exe` `CDevG5KB::SendMusicData` (`0x0048bda0`) and `CDevG5KB::AccessData` (`0x0048abe0`):

```
Offset 0: 0x06 (HID Report ID 6)
Offset 1: 0x08 (Command: SendMusicData)
Offset 2: 0x01 (nOper: Write)
Offset 3: 0x00
Offset 4: 0x01 (total_chunks)
Offset 5: 0x00 (chunk_index)
Offset 6: 0x7A (len low: 122)
Offset 7: 0x01 (len high: 1 -> total length = 0x017A / 378 bytes = 126 key slots * 3)
Offset 8..385: 126 keys * 3 bytes (Interleaved R, G, B at hw_idx * 3)
Offset 386..519: Zero padding (No trailing magic bytes required for CMD 0x08)
```

Enter mode 22 before streaming. Each RGB triple starts at `3 * hw_idx`. The physical slots are sparse, so the order of keys on screen cannot be used as the slot number.

#### Onboard settings and storage

Offsets are relative to the payload after the eight-byte header. The bank is header byte 2. Read the existing data before editing and preserve unused slots and unrelated settings. The driver serializes transfers and checks readback after writes.

| Write / read | Function | Layout |
| --- | --- | --- |
| `04 / 84` | Settings, bank 0 | 128 bytes. Debounce in milliseconds at byte 3. Wireless sleep at byte 24 in 30-second units, with 0 for never. The final two bytes are `5A A5`. |
| `03 / 83` | Key assignments | Banks 0–3 hold Default, Fn 1, Fn 2 and Tap. Each bank is 512 bytes. A slot starts at `4 * hw_idx` and contains a little-endian 32-bit assignment. Bytes 510–511 are `5A A5`. |
| `05 / 85` | Macros | An offset and size per entry, both little-endian 16-bit integers. A byte length precedes each UTF-16LE name. Four-byte events encode an action, type, 20-bit delay and code. Studio limits the table to 4096 bytes and 100 entries. |
| `06 / 86` | Onboard paint | Bank 0 holds 384 bytes. Red, green and blue planes start at 0, 126 and 252. Preserve the remaining bytes. |
| `0A / 8A` | Effect palette | Seven RGB triples per 21-byte color group. Studio leaves the device palette intact. |

**Compatibility warning.** Earlier builds sent a 20-byte sleep payload to command `03`, bank 1. This can replace Fn 1 with a short settings record. Studio recognizes that record by its layout, including the misplaced trailer at bytes 18–19. Opening Keys reads the keyboard. Only an explicit review and apply can write a repaired layer. The defaults cannot recover custom assignments lost before a backup was made.

The supplied `KB.ini` has an incomplete Fn+X entry and omits Fn+Right Alt. The connected keyboard reported `0x0B000007` at slot 16 and `0x0000000D` at slot 53. Studio uses those values for the FW 24 defaults. See the [vendor comparison](VENDOR_AUDIT.md) for test coverage.

---

## 3. Protocol Specification: Revision Shinetek (`1A2C:A036` & `1A2C:8FFF`)

### Framing
All communication is framed in 64-byte HID input/output reports with magic prefix `AA 55 CC 33`:
```
Offset 0..3:  AA 55 CC 33
Offset 4:     Command Byte
Offset 5..63: Payload (zero-padded)
```

### Commands Table
| Command Byte | Function | Payload Structure |
|---|---|---|
| `0x07` | Set Lighting | `[5]=mode-1, [6]=brightness-1 (0..4), [7]=speed-1 (0..4), [8]=dir, [9]=color` |
| `0x08` | Factory Reset | No payload |
| `0x09` | Stream Begin | Sent before streaming live RGB frames |
| `0x0B` | Custom Mode Prepare | Sent before transmitting custom stored RGB |
| `0x0C` | Sleep Time | `[5]=index` (0 = 5m, 1 = 15m, 2 = 30m, 3 = never) |
| `0x0D` | Debounce Time | `[5]=index` (0, 1, 2) |
| `0x0E` | Battery & Status | Reply: `[5]=battery % (<=100), [6]=power state (1=charge, 2=bat, 3=full)` |
| `0xF0`–`0xF5` | Live RGB Chunks | 6 chunks $\times$ 54 bytes = 18 LEDs $\times$ 3 (R,G,B) = 108 LEDs total |
| `0xF6`–`0xFB` | Custom RGB Chunks | 6 chunks $\times$ 54 bytes = 18 LEDs $\times$ 3 (R,G,B) stored in EEPROM |

---

## 4. Physical Layout, Hardware LED Matrix & Equalizer Mapping

### 4.1 BY-COMBO Hardware Matrix Table (`KB.ini`)
Extracted from `OemDrv.exe` configuration table parser:

| Key | HW Index | Key | HW Index | Key | HW Index | Key | HW Index |
|---|---|---|---|---|---|---|---|
| `Esc` | 0 | `F1` | 6 | `F2` | 12 | `F3` | 18 |
| `F4` | 24 | `F5` | 30 | `F6` | 36 | `F7` | 42 |
| `F8` | 48 | `F9` | 54 | `F10` | 60 | `F11` | 66 |
| `F12` | 72 | `Del` | 78 | `~ / \`` | 1 | `1` | 7 |
| `2` | 13 | `3` | 19 | `4` | 25 | `5` | 31 |
| `6` | 37 | `7` | 43 | `8` | 49 | `9` | 55 |
| `0` | 61 | `-_` | 67 | `+=` | 73 | `Backspace` | 79 |
| `Tab` | 2 | `Q` | 8 | `W` | 14 | `E` | 20 |
| `R` | 26 | `T` | 32 | `Y` | 38 | `U` | 44 |
| `I` | 50 | `O` | 56 | `P` | 62 | `[{` | 68 |
| `]}` | 74 | `\|` | 80 | `CapsLock` | 3 | `A` | 9 |
| `S` | 15 | `D` | 21 | `F` | 27 | `G` | 33 |
| `H` | 39 | `J` | 45 | `K` | 51 | `L` | 57 |
| `;:` | 63 | `'" ` | 69 | `Enter` | 76 | `LShift` | 4 |
| `Z` | 10 | `X` | 16 | `C` | 22 | `V` | 28 |
| `B` | 34 | `N` | 40 | `M` | 46 | `,<` | 52 |
| `.>` | 58 | `/?` | 64 | `RShift` | 70 | `LCtrl` | 5 |
| `LWin` | 11 | `LAlt` | 17 | `Space` | 35 | `RAlt` | 59 |
| `Fn` | 65 | `RCtrl` | 71 | `Left` | 77 | `Up` | 82 |
| `Down` | 83 | `Right` | 95 | `PgUp` | 90 | `PgDn` | 89 |
| `Home` | 91 | `End` | 85 | Knob | N/A | | |

### 4.2 Audio Equalizer Bands & Height Stages (Derived from `audiobar.txt`)
The 82 physical keys are mapped to 10 distinct equalizer frequency bands and 6 vertical height stages (0=bottom, 5=top):

| Band | Frequency Range | Physical Key Column (Bottom to Top) |
|---|---|---|
| **0** | Sub-Bass (40–100 Hz) | `LCtrl` (0), `LShift` (1), `CapsLock` (2), `Tab` (3), `Q` (4), `~` (4), `1` (5), `Esc` (5), `F1` (5) |
| **1** | Bass (100–250 Hz) | `LWin` (0), `LAlt` (0), `Z` (1), `A` (2), `S` (2), `W` (3), `2` (4), `3` (4), `F2` (5), `F3` (5) |
| **2** | Low-Mids (250–500 Hz) | `X` (1), `C` (1), `D` (2), `E` (3), `R` (3), `4` (4), `F4` (4) |
| **3** | Mids (500–1000 Hz) | `V` (1), `F` (2), `G` (2), `T` (3), `5` (4), `6` (4), `F5` (4) |
| **4** | Mid-Highs (1–2 kHz) | `Space` (0), `B` (1), `N` (1), `H` (2), `Y` (3), `U` (3), `7` (4), `F6` (5), `F7` (5) |
| **5** | Presence (2–4 kHz) | `M` (1), `J` (2), `K` (2), `I` (3), `8` (4), `9` (4), `F8` (4) |
| **6** | Brilliance (4–6 kHz) | `RAlt` (0), `,<` (1), `.>` (1), `L` (2), `O` (3), `P` (3), `0` (4), `F9` (5) |
| **7** | Treble (6–8 kHz) | `Fn` (0), `/?` (1), `;:` (2), `'" ` (2), `[{` (3), `-_` (4), `+=` (4), `F10` (5), `F11` (5) |
| **8** | High Treble (8–12 kHz) | `RCtrl` (0), `Left` (0), `Down` (0), `RShift` (1), `Up` (1), `Enter` (2), `]}` (3), `\|` (3), `Backspace` (4), `Del` (5), `F12` (5) |
| **9** | Air (12–16 kHz) | `Right` (0), `End` (1), `PgDn` (2), `PgUp` (3), `Home` (4) |

---

## 5. Linux Audio Pipeline Architecture

```
                  ┌────────────────────────────────────────┐
                  │ System Audio Playback (Spotify, MPV,   │
                  │ Browser, Steam, Discord, Games)        │
                  └───────────────────┬────────────────────┘
                                      │ Audio stream
                                      ▼
                  ┌────────────────────────────────────────┐
                  │ PipeWire / PulseAudio Output Sink      │
                  └───────────────────┬────────────────────┘
                                      │ Monitor Stream
                                      ▼
                  ┌────────────────────────────────────────┐
                  │ libpulse-simple-binding                │
                  │ Target: @DEFAULT_MONITOR@              │
                  └───────────────────┬────────────────────┘
                                      │ 48 kHz / 16-bit PCM (Ring Buffer)
                                      ▼
                  ┌────────────────────────────────────────┐
                  │ SpectrumAnalyzer (ajazz-audio)         │
                  │ 1024-pt Radix-4 FFT + Hann Window      │
                  │ Fast Attack + Exponential Decay Ballist│
                  │ Peak Hold Ticks + Dynamic Noise Gate   │
                  └───────────────────┬────────────────────┘
                                      │ 10-band Levels [0.0..1.0]
                                      ▼
                  ┌────────────────────────────────────────┐
                  │ MusicRenderer (ajazz-audio)            │
                  │ Palettes: Classic, Cyberpunk, Thermal, │
                  │ Oceanic, Custom Dual-Color Gradient    │
                  │ Styles: Spectrum, Pulse, Wave, Passion │
                  └─────────┬────────────────────┬─────────┘
                            │                    │
          Rendered Frame    │                    │ Rendered Frame
          [Color; 108]      ▼                    ▼ [Color; 108]
           ┌─────────────────────┐    ┌──────────────────────────┐
           │ ak820-gui Canvas    │    │ USB / HID Driver Layer   │
           │ Synchronized 82-Key │    │ CMD 0x08 (SendMusicData) │
           │ Live Keycap Display │    │ Report ID 6 (520 bytes)  │
           └─────────────────────┘    └────────────┬─────────────┘
                                                   │
                                                   ▼
                                      ┌──────────────────────────┐
                                      │ Physical AK820 Max LEDs  │
                                      │ (Hardware Synced @ 50FPS)│
                                      └──────────────────────────┘
```

