//! AK820 MAX FW 24 feature reports. Board edits always preserve unrelated data.
use crate::{AjazzDevice, DeviceError, ProtocolVariant, Transport};
use ajazz_rgb::{Color, KEYS, TOTAL_LEDS};
use serde::{Deserialize, Serialize};
use std::time::Duration;
type Result<T> = std::result::Result<T, DeviceError>;

fn invalid(msg: &str) -> DeviceError {
    DeviceError::InvalidParameter(msg.into())
}

fn report(cmd: u8, bank: u8, len: usize) -> [u8; 520] {
    let mut packet = [0; 520];
    packet[..8].copy_from_slice(&[6, cmd, bank, 0, 1, 0, len as u8, (len >> 8) as u8]);
    packet
}

fn read<const N: usize>(io: &mut dyn Transport, cmd: u8, bank: u8) -> Result<[u8; N]> {
    let req = report(cmd | 0x80, bank, N);
    for _ in 0..3 {
        let mut answer = [0; 520];
        io.send_feature(&req)?;
        std::thread::sleep(Duration::from_millis(25));
        io.get_feature(6, &mut answer)?;
        if answer[..8] == req[..8] {
            return Ok(answer[8..8 + N].try_into().unwrap());
        }
    }
    Err(DeviceError::Protocol(format!(
        "Unexpected response for report {cmd:#x}, bank {bank}"
    )))
}

fn write<const N: usize>(io: &mut dyn Transport, cmd: u8, bank: u8, data: &[u8; N]) -> Result<()> {
    let mut packet = report(cmd, bank, N);
    packet[8..8 + N].copy_from_slice(data);
    io.send_feature(&packet)?;
    std::thread::sleep(Duration::from_millis(60));
    if read::<N>(io, cmd, bank)? != *data {
        return Err(DeviceError::Protocol(format!(
            "Could not verify report {cmd:#x}, bank {bank}"
        )));
    }
    Ok(())
}

pub(crate) fn config(io: &mut dyn Transport) -> Result<[u8; 128]> {
    let data = read::<128>(io, 4, 0)?;
    if data[126..] != [0x5a, 0xa5] {
        return Err(DeviceError::Protocol("Invalid settings trailer".into()));
    }
    Ok(data)
}

pub(crate) fn update_timing(
    io: &mut dyn Transport,
    sleep: Option<u16>,
    debounce: Option<u8>,
) -> Result<()> {
    let before = config(io)?;
    let mut next = before;
    if let Some(s) = sleep {
        if s % 30 != 0 || s > 7650 {
            return Err(invalid(
                "Sleep time must be a multiple of 30 seconds up to 7650",
            ));
        }
        next[24] = (s / 30) as u8;
    }
    if let Some(ms) = debounce {
        if ms > 4 {
            return Err(invalid("Debounce must be in the range 0 to 4"));
        }
        next[3] = ms;
    }
    if next != before {
        write(io, 4, 0, &next)?;
    }
    Ok(())
}

pub const LAYERS: [&str; 4] = ["Default", "Fn 1", "Fn 2", "Tap"];
pub const KNOB: usize = 90;
pub const FN: usize = 59;
pub const MOUSE: [(&str, u32); 8] = [
    ("Left click", 0x10101),
    ("Right click", 0x10301),
    ("Middle click", 0x10201),
    ("Forward", 0x10401),
    ("Back", 0x10501),
    ("Double click", 0x32030101),
    ("Scroll up", 0x901),
    ("Scroll down", 0x801),
];
pub const MEDIA: [(&str, u32); 20] = [
    ("Play / pause", 0xcd000002),
    ("Stop", 0xb7000002),
    ("Previous", 0xb6000002),
    ("Next", 0xb5000002),
    ("Volume up", 0xe9000002),
    ("Volume down", 0xea000002),
    ("Mute", 0xe2000002),
    ("Screen brighter", 0x6f000002),
    ("Screen dimmer", 0x70000002),
    ("Mail", 0x8a010002),
    ("Home page", 0x23020002),
    ("My computer", 0x94010002),
    ("Calculator", 0x92010002),
    ("Favorites", 0x2a020002),
    ("Media player", 0x83010002),
    ("Search", 0x21020002),
    ("Browser back", 0x24020002),
    ("Browser forward", 0x25020002),
    ("Browser stop", 0x26020002),
    ("Refresh", 0x27020002),
];
pub const COMMANDS: [(&str, u32); 12] = [
    ("Close window", 0x3d0400),
    ("Lock computer", 0x0f0800),
    ("Run", 0x150800),
    ("Show desktop", 0x70800),
    ("Zoom in", 0x2e0100),
    ("Zoom out", 0x2d0100),
    ("Task manager", 0x4c0500),
    ("Undo", 0x1d0100),
    ("Save", 0x160100),
    ("Lock Windows key", 0x01000007),
    ("Lock keyboard", 0x02000007),
    ("Reset", 0x04000007),
];

pub fn shortcut(mods: u8, first: u8, second: u8) -> u32 {
    let mut mask = mods;
    let mut keys = [0, 0];
    for code in [first, second] {
        if (0xe0..=0xe7).contains(&code) {
            mask |= 1 << (code - 0xe0);
        } else if code != 0 {
            keys = [keys[1], code];
        }
    }
    u32::from_le_bytes([0, mask, keys[0], keys[1]])
}

pub fn default_key(layer: usize, slot: usize) -> u32 {
    match layer {
        0 if slot == FN => 13,
        0 if slot == KNOB => 0xe2000002,
        0 => KEYS
            .iter()
            .find(|k| k.hw_idx == slot)
            .map(|k| shortcut(0, k.hid_code, 0))
            .unwrap_or(0),
        // The Fn table in KB.ini is stored in network byte order.
        1 => u32::swap_bytes(match slot {
            6 => 0x02000183,
            12 => 0x020000ea,
            18 => 0x020000e9,
            24 => 0x020000e2,
            30 => 0x020000b7,
            36 => 0x020000b6,
            42 => 0x020000cd,
            48 => 0x020000b5,
            54 => 0x0200018a,
            60 => 0x02000223,
            66 => 0x02000194,
            72 => 0x02000192,
            1 => 0x08070000,
            7 => 0x08092000,
            67 => 0x08040200,
            73 => 0x08040100,
            79 => 0x07000011,
            91 => 0x47,
            8 => 0x07000005,
            14 => 0x07000006,
            20 => 0x07000007,
            26 => 0x07000008,
            80 => 0x08000000,
            92 => 0x46,
            33 => 0x0700000a,
            93 => 0x48,
            // FW 24 readback corrects the truncated K61 value in KB.ini
            // and includes an Fn assignment for right Alt (K77).
            16 => 0x0700000b,
            53 => 0x0d000000,
            88 => 0x08030100,
            94 => 0x49,
            11 => 0x07000001,
            35 => 0x07000004,
            83 => 0x08010000,
            89 => 0x08030200,
            95 => 0x08020000,
            _ => 0,
        }),
        _ => 0,
    }
}

pub fn slots() -> impl Iterator<Item = usize> {
    KEYS.iter().map(|k| k.hw_idx).chain(std::iter::once(KNOB))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Step {
    // 0 key, 1 modifier, 2 button, 3 X, 4 Y, 5 wheel
    pub kind: u8,
    pub code: u8,
    pub down: bool,
    pub delay: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Sequence {
    pub name: String,
    pub steps: Vec<Step>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Board {
    pub layers: Vec<Vec<u32>>,
    pub macros: Vec<Sequence>,
    pub sleep_secs: u16,
    pub debounce: u8,
    pub paint: Vec<Color>,
    pub damaged_fn: bool,
}

impl Default for Board {
    fn default() -> Self {
        let mut b = Board {
            layers: vec![vec![0; TOTAL_LEDS]; 4],
            macros: vec![],
            sleep_secs: 300,
            debounce: 1,
            paint: vec![Color::BLACK; TOTAL_LEDS],
            damaged_fn: false,
        };
        for layer in 0..4 {
            b.reset_layer(layer);
        }
        for i in [0, 9, 14, 15, 21, 83, 88, 89, 95] {
            b.paint[i] = Color::BLUE;
        }
        b
    }
}

impl Board {
    pub fn reset_layer(&mut self, layer: usize) {
        for slot in slots() {
            self.layers[layer][slot] = default_key(layer, slot);
        }
        if layer == 1 {
            self.damaged_fn = false;
        }
    }

    pub fn validate(&self) -> Result<()> {
        if self.layers.len() != 4
            || self.layers.iter().any(|m| m.len() != TOTAL_LEDS)
            || self.paint.len() != TOTAL_LEDS
            || self.macros.len() > 100
            || self.debounce > 4
            || self.sleep_secs % 30 != 0
            || self.sleep_secs > 7650
        {
            return Err(invalid("Invalid AK820 Max profile"));
        }
        if self.layers[0][FN] != 13 {
            return Err(invalid("Keep the physical Fn key assigned"));
        }
        for (layer, map) in self.layers.iter().enumerate() {
            for i in slots() {
                let word = map[i];
                let [kind, mode, count, idx] = word.to_le_bytes();
                if word == default_key(layer, i) || word == 0 {
                    continue;
                }
                match kind {
                    0 if [count, idx]
                        .iter()
                        .all(|v| *v == 0 || (4..=0x73).contains(v)) => {}
                    1 | 2 if MOUSE.iter().chain(&MEDIA).any(|a| a.1 == word) => {}
                    3 if matches!(mode, 1 | 2 | 4)
                        && count > 0
                        && (idx as usize) < self.macros.len() => {}
                    _ if COMMANDS.iter().any(|a| a.1 == word) => {}
                    _ => {
                        return Err(invalid(&format!(
                            "Unsupported assignment on {} at slot {i}",
                            LAYERS[layer]
                        )))
                    }
                }
            }
        }
        encode_macros(&self.macros)?;
        Ok(())
    }
}

const MACRO_CAP: usize = 4096;
fn encode_macros(list: &[Sequence]) -> Result<Vec<u8>> {
    if list.len() > 100 {
        return Err(invalid("Too many macros"));
    }
    let mut data = vec![0; list.len() * 4];
    for (i, m) in list.iter().enumerate() {
        let start = data.len();
        let name: Vec<_> = m.name.encode_utf16().collect();
        if name.is_empty() || name.len() > 30 || m.steps.is_empty() || m.steps.len() > 1023 {
            return Err(invalid(
                "Each macro needs a name of up to 30 characters and at least one event",
            ));
        }
        data.push((name.len() * 2) as u8);
        for c in name {
            data.extend(c.to_le_bytes());
        }
        let mut held = std::collections::HashSet::new();
        for step in &m.steps {
            let code = step.code;
            let ok = match step.kind {
                0 => (4..=0x73).contains(&code),
                1 => (0xe0..=0xe7).contains(&code),
                2 => matches!(code, 1 | 2 | 4 | 8 | 16),
                3..=5 => code != 0,
                _ => false,
            };
            if !ok || step.delay > 0xfffff {
                return Err(invalid("Invalid macro event or delay"));
            }
            if step.kind < 3 {
                let key = (step.kind, code);
                let ok = if step.down {
                    held.insert(key)
                } else {
                    held.remove(&key)
                };
                if !ok {
                    return Err(invalid("Pair each macro press with its release"));
                }
            }
            let flag = if step.kind < 3 && step.down { 0x80 } else { 0 };
            data.extend([
                flag | step.kind << 4 | (step.delay >> 16) as u8,
                (step.delay >> 8) as u8,
                step.delay as u8,
                code,
            ]);
        }
        if !held.is_empty() {
            return Err(invalid("Release all pressed macro keys before saving"));
        }
        if data.len() > MACRO_CAP {
            return Err(invalid("Macros exceed the 4096-byte editor limit"));
        }
        let len = data.len() - start;
        data[i * 4..i * 4 + 2].copy_from_slice(&(start as u16).to_le_bytes());
        data[i * 4 + 2..i * 4 + 4].copy_from_slice(&(len as u16).to_le_bytes());
    }
    Ok(data)
}

fn decode_macros(data: &[u8]) -> Result<Vec<Sequence>> {
    let bad = || invalid("Unrecognized macro table. No keys were written.");
    let offset = |i: usize| -> Result<usize> {
        Ok(u16::from_le_bytes(data.get(i..i + 2).ok_or_else(bad)?.try_into().unwrap()) as usize)
    };
    let header = offset(0)?;
    if header == 0 || header == 65535 {
        return Ok(vec![]);
    }
    if header % 4 != 0 || header > 400 {
        return Err(bad());
    }
    let mut list = Vec::new();
    for i in (0..header).step_by(4) {
        let start = offset(i)?;
        let entry = data.get(start..start + offset(i + 2)?).ok_or_else(bad)?;
        let name_len = *entry.first().ok_or_else(bad)? as usize;
        if name_len % 2 != 0 || name_len + 1 > entry.len() || (entry.len() - name_len - 1) % 4 != 0
        {
            return Err(bad());
        }
        let name = String::from_utf16(
            &entry[1..1 + name_len]
                .chunks_exact(2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .collect::<Vec<_>>(),
        )
        .map_err(|_| bad())?;
        let steps = entry[name_len + 1..]
            .chunks_exact(4)
            .map(|b| Step {
                down: b[0] & 0x80 != 0,
                kind: (b[0] >> 4) & 7,
                code: b[3],
                delay: u32::from_be_bytes([0, b[0] & 15, b[1], b[2]]),
            })
            .collect();
        list.push(Sequence { name, steps });
    }
    Ok(list)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BoardRequest {
    Read,
    Apply {
        original: Box<Board>,
        updated: Box<Board>,
    },
    ShowPaint,
}

struct Snapshot {
    state: Board,
    maps: [[u8; 512]; 4],
    paint: [u8; 384],
    config: [u8; 128],
    macros: Vec<u8>,
}

fn macro_transfer(io: &mut dyn Transport, data: &mut [u8], writing: bool) -> Result<()> {
    let pages = data.len().div_ceil(512) as u8;
    for (i, chunk) in data.chunks_mut(512).enumerate() {
        let mut pkt = report(if writing { 5 } else { 0x85 }, 0, chunk.len());
        pkt[4] = pages;
        pkt[5] = i as u8;
        if writing {
            pkt[8..8 + chunk.len()].copy_from_slice(chunk);
        }
        io.send_feature(&pkt)?;
        std::thread::sleep(Duration::from_millis(25));
        if !writing {
            let mut reply = [0; 520];
            io.get_feature(6, &mut reply)?;
            if reply[..8] != pkt[..8] {
                return Err(DeviceError::Protocol("Invalid macro page".into()));
            }
            chunk.copy_from_slice(&reply[8..8 + chunk.len()]);
        }
    }
    Ok(())
}

fn read_macros(io: &mut dyn Transport) -> Result<Vec<u8>> {
    let first = read::<512>(io, 5, 0)?;
    let mut data = first.to_vec();
    let header = u16::from_le_bytes([first[0], first[1]]) as usize;
    if header == 0 || header == 65535 {
        return Ok(data);
    }
    if header > 400 || header % 4 != 0 {
        return Err(invalid("Unsupported onboard macro header"));
    }
    let last = &first[header - 4..header];
    let len = usize::from(u16::from_le_bytes([last[0], last[1]]))
        + usize::from(u16::from_le_bytes([last[2], last[3]]));
    if len > MACRO_CAP {
        return Err(invalid("Onboard macros exceed the supported size"));
    }
    if len > 512 {
        data.resize(len, 0);
        macro_transfer(io, &mut data, false)?;
    }
    Ok(data)
}

fn damaged_fn(map: &[u8; 512]) -> bool {
    // Earlier versions wrote a 20-byte sleep packet into layer 1.
    map[18..20] == [0x5a, 0xa5]
        && map[20..].iter().all(|&v| v == 0)
        && map[..2] == [0, 0]
        && map[4..18].iter().all(|&v| v == 0)
}

impl Snapshot {
    fn load(io: &mut dyn Transport) -> Result<Self> {
        let config = config(io)?;
        let mut state = Board {
            sleep_secs: u16::from(config[24]) * 30,
            debounce: config[3],
            ..Default::default()
        };
        let mut maps = [[0; 512]; 4];
        for (layer, bytes) in maps.iter_mut().enumerate() {
            *bytes = read(io, 3, layer as u8)?;
            if layer == 1 && damaged_fn(bytes) {
                state.damaged_fn = true;
                state.layers[1].fill(0);
                continue;
            }
            if bytes[510..] != [0x5a, 0xa5] {
                return Err(DeviceError::Protocol(format!(
                    "Invalid {} layer trailer",
                    LAYERS[layer]
                )));
            }
            for i in slots() {
                state.layers[layer][i] =
                    u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
            }
        }
        let paint = read::<384>(io, 6, 0)?;
        for i in slots() {
            state.paint[i] = Color::new(paint[i], paint[126 + i], paint[252 + i]);
        }
        let macros = read_macros(io)?;
        state.macros = decode_macros(&macros)?;
        Ok(Self {
            state,
            maps,
            paint,
            config,
            macros,
        })
    }

    fn apply(&self, io: &mut dyn Transport, next: &Board) -> Result<()> {
        next.validate()?;
        let mut changed = Vec::new();
        let macros_changed = self.state.macros != next.macros;
        let paint_changed = self.state.paint != next.paint;
        let timing_changed =
            self.state.sleep_secs != next.sleep_secs || self.state.debounce != next.debounce;
        let mut wrote_macros = false;
        let mut wrote_paint = false;
        let mut wrote_timing = false;
        let result = (|| {
            if macros_changed {
                let mut data = encode_macros(&next.macros)?;
                if data.is_empty() {
                    data.resize(4, 0);
                }
                wrote_macros = true;
                macro_transfer(io, &mut data, true)?;
                if decode_macros(&read_macros(io)?)? != next.macros {
                    return Err(DeviceError::Protocol("Macro readback mismatch".into()));
                }
            }
            for layer in 0..4 {
                if next.layers[layer] == self.state.layers[layer]
                    && !(layer == 1 && self.state.damaged_fn && !next.damaged_fn)
                {
                    continue;
                }
                if layer == 1 && next.damaged_fn {
                    return Err(invalid("Reset Fn 1 before editing this damaged layer"));
                }
                let mut map = self.maps[layer];
                if layer == 1 && self.state.damaged_fn {
                    map.fill(0);
                }
                for i in slots() {
                    map[i * 4..i * 4 + 4].copy_from_slice(&next.layers[layer][i].to_le_bytes());
                }
                map[510..].copy_from_slice(&[0x5a, 0xa5]);
                changed.push(layer);
                write(io, 3, layer as u8, &map)?;
            }
            if paint_changed {
                let mut data = self.paint;
                for i in slots() {
                    let c = next.paint[i];
                    data[i] = c.r;
                    data[126 + i] = c.g;
                    data[252 + i] = c.b;
                }
                wrote_paint = true;
                write(io, 6, 0, &data)?;
            }
            if timing_changed {
                wrote_timing = true;
                update_timing(io, Some(next.sleep_secs), Some(next.debounce))?;
            }
            Ok(())
        })();
        if let Err(error) = result {
            let mut restored = true;
            if wrote_timing {
                restored &= write(io, 4, 0, &self.config).is_ok();
            }
            if wrote_paint {
                restored &= write(io, 6, 0, &self.paint).is_ok();
            }
            for layer in changed.into_iter().rev() {
                restored &= write(io, 3, layer as u8, &self.maps[layer]).is_ok();
            }
            if wrote_macros {
                restored &= macro_transfer(io, &mut self.macros.clone(), true).is_ok();
            }
            if !restored {
                return Err(DeviceError::Protocol(format!(
                    "{error}. Restore incomplete. Reconnect and read the keyboard."
                )));
            }
            return Err(error);
        }
        Ok(())
    }
}

impl AjazzDevice {
    pub fn board(&self, req: BoardRequest) -> Result<Board> {
        if self.info().protocol != ProtocolVariant::ByComboWired {
            return Err(invalid(
                "Connect the AK820 Max by USB to edit onboard memory",
            ));
        }
        let mut lock = self.transport.lock().unwrap();
        let io = lock.as_mut();
        let current = Snapshot::load(io)?;
        match req {
            BoardRequest::Read => {}
            BoardRequest::ShowPaint => {
                let mut cfg = current.config;
                cfg[9] = 1;
                cfg[10] = 21;
                cfg[11] = 0x20;
                write(io, 4, 0, &cfg)?;
            }
            BoardRequest::Apply { original, updated } => {
                if *original != current.state {
                    return Err(invalid(
                        "The keyboard changed. Read it again before writing.",
                    ));
                }
                current.apply(io, &updated)?;
                return Ok(*updated);
            }
        }
        Ok(current.state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    #[derive(Default)]
    struct Mock {
        data: HashMap<(u8, u8), Vec<u8>>,
        packet: Vec<u8>,
        writes: Vec<(u8, u8)>,
        fail_once: Option<(u8, u8)>,
    }
    impl Mock {
        fn new() -> Self {
            let mut m = Mock::default();
            let b = Board::default();
            for i in 0..4 {
                let mut page = vec![0; 512];
                for j in slots() {
                    page[j * 4..j * 4 + 4].copy_from_slice(&b.layers[i][j].to_le_bytes());
                }
                page[510..].copy_from_slice(&[0x5a, 0xa5]);
                m.data.insert((3, i as u8), page);
            }
            let mut cfg = vec![0; 128];
            cfg[3] = 2;
            cfg[24] = 10;
            cfg[126..].copy_from_slice(&[0x5a, 0xa5]);
            m.data.insert((4, 0), cfg);
            m.data.insert((6, 0), vec![0; 384]);
            m.data.insert((5, 0), vec![0; MACRO_CAP]);
            m
        }
    }
    impl Transport for Mock {
        fn write_packet(&mut self, _: &[u8]) -> Result<()> {
            unreachable!()
        }
        fn read_packet(&mut self, _: Duration) -> Result<Option<Vec<u8>>> {
            unreachable!()
        }
        fn send_feature(&mut self, p: &[u8]) -> Result<()> {
            self.packet = p.to_vec();
            if p[1] < 128 {
                let id = (p[1], p[2]);
                self.writes.push(id);
                let pos = p[5] as usize * 512;
                let n = u16::from_le_bytes([p[6], p[7]]) as usize;
                self.data.get_mut(&id).unwrap()[pos..pos + n].copy_from_slice(&p[8..8 + n]);
                if self.fail_once == Some(id) {
                    self.fail_once = None;
                    return Err(DeviceError::Disconnected);
                }
            }
            Ok(())
        }
        fn get_feature(&mut self, _: u8, p: &mut [u8]) -> Result<()> {
            p.copy_from_slice(&self.packet);
            let pos = p[5] as usize * 512;
            let n = u16::from_le_bytes([p[6], p[7]]) as usize;
            let page = &self.data[&(p[1] & 127, p[2])];
            p[8..8 + n].copy_from_slice(&page[pos..pos + n]);
            Ok(())
        }
    }

    #[test]
    fn sleep_and_debounce_never_write_a_key_layer() {
        let mut m = Mock::new();
        let mut expected = m.data.clone();
        let cfg = expected.get_mut(&(4, 0)).unwrap();
        cfg[3] = 4;
        cfg[24] = 30;
        update_timing(&mut m, Some(900), Some(4)).unwrap();
        assert_eq!(m.writes, [(4, 0)]);
        assert_eq!(m.data, expected);
        assert!(update_timing(&mut m, Some(29), None).is_err());
        assert!(update_timing(&mut m, None, Some(5)).is_err());
        assert_eq!(m.writes.len(), 1);
    }
    #[test]
    fn fw24_fn_defaults_match_the_keyboard() {
        let board = Board::default();
        assert_eq!(board.layers[1][16], 0x0b000007);
        assert_eq!(board.layers[1][53], 13);
        assert_eq!(board.layers[1].iter().filter(|&&v| v != 0).count(), 35);
        board.validate().unwrap();
    }

    #[test]
    fn repair_is_opt_in_and_isolated() {
        let mut m = Mock::new();
        let original = m.data.clone();
        let bad = m.data.get_mut(&(3, 1)).unwrap();
        bad.fill(0);
        bad[2..4].copy_from_slice(&300u16.to_le_bytes());
        bad[18..20].copy_from_slice(&[0x5a, 0xa5]);
        let s = Snapshot::load(&mut m).unwrap();
        assert!(s.state.damaged_fn);
        assert!(m.writes.is_empty());
        let mut next = s.state.clone();
        next.reset_layer(1);
        s.apply(&mut m, &next).unwrap();
        assert_eq!(m.writes, [(3, 1)]);
        assert_eq!(m.data, original);
    }
    #[test]
    fn interrupted_apply_rolls_back_layers_and_colors() {
        let mut m = Mock::new();
        let original = m.data.clone();
        let s = Snapshot::load(&mut m).unwrap();
        let mut next = s.state.clone();
        next.layers[0][9] = shortcut(1, 6, 0);
        next.paint[9] = Color::RED;
        m.fail_once = Some((6, 0));
        assert!(s.apply(&mut m, &next).is_err());
        assert_eq!(m.data, original);
    }

    fn pair() -> Vec<Step> {
        vec![
            Step {
                kind: 0,
                code: 4,
                down: true,
                delay: 300,
            },
            Step {
                kind: 0,
                code: 4,
                down: false,
                delay: 70000,
            },
        ]
    }
    #[test]
    fn vendor_table_has_utf16_offsets_and_twenty_bit_delay() {
        let m = Sequence {
            name: "A".into(),
            steps: pair(),
        };
        let raw = encode_macros(std::slice::from_ref(&m)).unwrap();
        assert_eq!(
            raw,
            [4, 0, 11, 0, 2, 65, 0, 0x80, 1, 44, 4, 1, 0x11, 0x70, 4]
        );
        assert_eq!(decode_macros(&raw).unwrap(), [m]);
        assert!(decode_macros(&[4, 0, 30, 0]).is_err());
    }
    #[test]
    fn multi_page_macros_roundtrip() {
        let mut m = Mock::new();
        let s = Snapshot::load(&mut m).unwrap();
        let mut next = s.state.clone();
        next.macros.push(Sequence {
            name: "Test".into(),
            steps: (0..80).flat_map(|_| pair()).collect(),
        });
        next.layers[0][12] = u32::from_le_bytes([3, 1, 2, 0]);
        s.apply(&mut m, &next).unwrap();
        assert_eq!(Snapshot::load(&mut m).unwrap().state, next);
    }

    #[test]
    fn invalid_import_cannot_write() {
        let mut m = Mock::new();
        let s = Snapshot::load(&mut m).unwrap();
        let mut next = s.state.clone();
        next.layers[0][FN] = 0;
        assert!(s.apply(&mut m, &next).is_err());
        next.reset_layer(0);
        next.macros.push(Sequence {
            name: "held".into(),
            steps: vec![pair()[0].clone()],
        });
        assert!(s.apply(&mut m, &next).is_err());
        next.layers.clear();
        assert!(s.apply(&mut m, &next).is_err());
        assert!(m.writes.is_empty());
    }
}
