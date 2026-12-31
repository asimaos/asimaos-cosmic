//! Reading Linux evdev input devices without libinput: keyboards and mice/touchscreens under
//! /dev/input/event*. Only the events the Rescue UI needs (keys, relative and absolute motion,
//! mouse buttons).

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::unix::io::AsRawFd;

const EV_KEY: u16 = 1;
const EV_REL: u16 = 2;
const EV_ABS: u16 = 3;
const EV_SYN: u16 = 0;
const REL_X: u16 = 0;
const REL_Y: u16 = 1;
const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    /// Linux key code, value: 0 release, 1 press, 2 repeat.
    Key(u16, i32),
    /// Relative mouse motion.
    Rel(i32, i32),
    /// Absolute position (touchscreen, tablet) in device units (mapped by the caller).
    Abs(f32, f32),
    /// Mouse button (Linux BTN_* code) and value.
    Button(u16, i32),
}

#[derive(Debug)]
pub struct EvdevEvent {
    pub kind: Kind,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct InputEvent {
    tv_sec: libc::c_long,
    tv_usec: libc::c_long,
    type_: u16,
    code: u16,
    value: i32,
}

/// One opened input device, read without blocking.
pub struct Device {
    file: File,
    pending_rel_x: i32,
    pending_rel_y: i32,
    rel_active: bool,
    /// For absolute devices: their coordinate range (from EVIOCGABS), mapped to the screen.
    abs_max_x: Option<(f32, f32)>,
    abs_max_y: Option<(f32, f32)>,
}

/// All readable input devices under /dev/input.
pub struct Input {
    devices: Vec<Device>,
}

fn open_nonblocking(path: std::path::PathBuf) -> Option<File> {
    let file = OpenOptions::new().read(true).open(path).ok()?;
    let fd = file.as_raw_fd();
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags >= 0 {
        unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) };
    }
    Some(file)
}

impl Input {
    pub fn open() -> Self {
        let mut devices = Vec::new();
        if let Ok(entries) = std::fs::read_dir("/dev/input") {
            for e in entries.flatten() {
                let name = e.file_name();
                if !name.to_string_lossy().starts_with("event") {
                    continue;
                }
                if let Some(file) = open_nonblocking(e.path()) {
                    let (abs_max_x, abs_max_y) = abs_ranges(&file);
                    devices.push(Device {
                        file,
                        pending_rel_x: 0,
                        pending_rel_y: 0,
                        rel_active: false,
                        abs_max_x,
                        abs_max_y,
                    });
                }
            }
        }
        Self { devices }
    }

    pub fn is_empty(&self) -> bool {
        self.devices.is_empty()
    }

    /// Reads every ready event (non-blocking). A mouse's X/Y motion pair is delivered once both
    /// axes arrived (at the SYN_REPORT).
    pub fn poll(&mut self) -> Vec<EvdevEvent> {
        let mut out = Vec::new();
        for dev in &mut self.devices {
            let mut buf = [0u8; std::mem::size_of::<InputEvent>() * 32];
            loop {
                match dev.file.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        for chunk in buf[..n].as_chunks::<24>().0 {
                            let ev: InputEvent = unsafe {
                                std::ptr::read_unaligned(chunk.as_ptr() as *const InputEvent)
                            };
                            match ev.type_ {
                                EV_KEY => out.push(EvdevEvent {
                                    kind: Kind::Key(ev.code, ev.value),
                                }),
                                EV_REL if ev.code == REL_X => {
                                    dev.pending_rel_x += ev.value;
                                    dev.rel_active = true;
                                }
                                EV_REL if ev.code == REL_Y => {
                                    dev.pending_rel_y += ev.value;
                                    dev.rel_active = true;
                                }
                                EV_ABS if ev.code == ABS_X => {
                                    let (max, _) = dev.abs_max_x.unwrap_or((1.0, 0.0));
                                    out.push(EvdevEvent {
                                        kind: Kind::Abs(ev.value as f32 / max, -1.0),
                                    });
                                }
                                EV_ABS if ev.code == ABS_Y => {
                                    let (max, _) = dev.abs_max_y.unwrap_or((1.0, 0.0));
                                    out.push(EvdevEvent {
                                        kind: Kind::Abs(-1.0, ev.value as f32 / max),
                                    });
                                }
                                EV_SYN if ev.code == 0 && dev.rel_active => {
                                    out.push(EvdevEvent {
                                        kind: Kind::Rel(dev.pending_rel_x, dev.pending_rel_y),
                                    });
                                    dev.rel_active = false;
                                    dev.pending_rel_x = 0;
                                    dev.pending_rel_y = 0;
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }
        out
    }
}

/// EVIOCGABS(abs) → (max, current value for a device without a range we can't use).
type AxisRange = Option<(f32, f32)>;

fn abs_ranges(file: &File) -> (AxisRange, AxisRange) {
    #[repr(C)]
    #[derive(Default)]
    struct AbsInfo {
        value: i32,
        minimum: i32,
        maximum: i32,
        fuzz: i32,
        flat: i32,
        resolution: i32,
    }
    let fd = file.as_raw_fd();
    let query = |axis: u32| -> AxisRange {
        let mut info: AbsInfo = Default::default();
        let req = 0x80184540u64 | ((axis as u64) << 8);
        let rc = unsafe { libc::ioctl(fd, req as _, &mut info) };
        if rc == 0 && info.maximum > info.minimum {
            Some((info.maximum as f32, info.minimum as f32))
        } else {
            None
        }
    };
    (query(0), query(1))
}

/// A small sleep so the input poll doesn't spin the CPU while the UI is idle.
pub fn idle_sleep() {
    std::thread::sleep(std::time::Duration::from_millis(16));
}
