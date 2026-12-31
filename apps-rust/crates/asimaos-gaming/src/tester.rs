//! Live view of one game controller (port of apps/asimaos-gaming/src/controllertester.cpp):
//! buttons, sticks and triggers read from its evdev node (`/dev/input/eventN`), and force-feedback
//! rumble. Demo mode animates sample input.

use std::collections::HashMap;
use std::ffi::CString;
use std::time::{Duration, Instant};

const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const EV_FF: u16 = 0x15;

const ABS_X: u16 = 0;
const ABS_Y: u16 = 1;
const ABS_Z: u16 = 2;
const ABS_RX: u16 = 3;
const ABS_RY: u16 = 4;
const ABS_RZ: u16 = 5;
const ABS_GAS: u16 = 9;
const ABS_BRAKE: u16 = 10;
const ABS_HAT0X: u16 = 16;
const ABS_HAT0Y: u16 = 17;

const BTN_SOUTH: u16 = 0x130;
const BTN_EAST: u16 = 0x131;
const BTN_NORTH: u16 = 0x133;
const BTN_WEST: u16 = 0x134;
const BTN_TL: u16 = 0x136;
const BTN_TR: u16 = 0x137;
const BTN_TL2: u16 = 0x138;
const BTN_TR2: u16 = 0x139;
const BTN_SELECT: u16 = 0x13a;
const BTN_START: u16 = 0x13b;
const BTN_MODE: u16 = 0x13c;
const BTN_THUMBL: u16 = 0x13d;
const BTN_THUMBR: u16 = 0x13e;
const BTN_DPAD_UP: u16 = 0x220;
const BTN_DPAD_DOWN: u16 = 0x221;
const BTN_DPAD_LEFT: u16 = 0x222;
const BTN_DPAD_RIGHT: u16 = 0x223;

const FF_RUMBLE: u16 = 0x50;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AbsInfo {
    value: i32,
    minimum: i32,
    maximum: i32,
    fuzz: i32,
    flat: i32,
    resolution: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct TimeVal {
    sec: i64,
    usec: i64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct InputEvent {
    time: TimeVal,
    type_: u16,
    code: u16,
    value: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FfTrigger {
    button: u16,
    interval: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FfReplay {
    length: u16,
    delay: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FfEffect {
    type_: u16,
    id: i16,
    direction: u16,
    trigger: FfTrigger,
    replay: FfReplay,
    pad: u16,
    union: [u8; 32],
}

fn eviocgabs(code: u16) -> u64 {
    0x8018_4540 + code as u64
}

fn eviocsff() -> u64 {
    debug_assert_eq!(std::mem::size_of::<FfEffect>(), 48);
    0x4030_4580
}

fn eviocrmff() -> u64 {
    0x4004_4581
}

fn button_name(code: u16, swap_xy: bool) -> Option<&'static str> {
    Some(match code {
        BTN_SOUTH => "a",
        BTN_EAST => "b",
        // Linux gamepad spec: NORTH = top, WEST = left. Xbox drivers report X/Y the other way round.
        BTN_NORTH => {
            if swap_xy {
                "x"
            } else {
                "y"
            }
        }
        BTN_WEST => {
            if swap_xy {
                "y"
            } else {
                "x"
            }
        }
        BTN_TL => "lb",
        BTN_TR => "rb",
        BTN_TL2 => "ltButton",
        BTN_TR2 => "rtButton",
        BTN_SELECT => "select",
        BTN_START => "start",
        BTN_MODE => "home",
        BTN_THUMBL => "ls",
        BTN_THUMBR => "rs",
        BTN_DPAD_UP => "up",
        BTN_DPAD_DOWN => "down",
        BTN_DPAD_LEFT => "left",
        BTN_DPAD_RIGHT => "right",
        _ => return None,
    })
}

#[derive(Debug, Clone, Default)]
pub struct PadState {
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
    pub lb: bool,
    pub rb: bool,
    pub ls: bool,
    pub rs: bool,
    pub start: bool,
    pub select: bool,
    pub home: bool,
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub lx: f64,
    pub ly: f64,
    pub rx: f64,
    pub ry: f64,
    pub lt: f64,
    pub rt: f64,
}

impl PadState {
    fn set_bool(&mut self, key: &str, value: bool) {
        match key {
            "a" => self.a = value,
            "b" => self.b = value,
            "x" => self.x = value,
            "y" => self.y = value,
            "lb" => self.lb = value,
            "rb" => self.rb = value,
            "ls" => self.ls = value,
            "rs" => self.rs = value,
            "start" => self.start = value,
            "select" => self.select = value,
            "home" => self.home = value,
            "up" => self.up = value,
            "down" => self.down = value,
            "left" => self.left = value,
            "right" => self.right = value,
            _ => {}
        }
    }
}

pub struct Tester {
    demo: bool,
    pub active: bool,
    pub path: String,
    swap_xy: bool,
    fd: i32,
    ranges: HashMap<u16, (i32, i32)>,
    pub state: PadState,
    demo_tick: i64,
    demo_timer: Instant,
}

impl Tester {
    pub fn new(demo: bool) -> Self {
        Self {
            demo,
            active: false,
            path: String::new(),
            swap_xy: false,
            fd: -1,
            ranges: HashMap::new(),
            state: PadState::default(),
            demo_tick: 0,
            demo_timer: Instant::now(),
        }
    }

    fn reset_state(&mut self) {
        self.state = PadState::default();
    }

    pub fn start(&mut self, path: &str, kind: &str) -> Result<(), String> {
        self.stop();
        self.swap_xy = kind == "xbox";
        if self.demo {
            self.path = path.to_string();
            self.demo_tick = 0;
            self.demo_timer = Instant::now();
            self.active = true;
            self.reset_state();
            return Ok(());
        }
        let c = CString::new(path).map_err(|_| "Can't read the controller.".to_string())?;
        let fd = unsafe {
            libc::open(
                c.as_ptr(),
                libc::O_RDONLY | libc::O_NONBLOCK | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            let err = std::io::Error::last_os_error();
            return Err(format!(
                "Can't read the controller ({}).",
                err.to_string()
                    .split(" (os error")
                    .next()
                    .unwrap_or("error")
            ));
        }
        self.ranges.clear();
        for code in [
            ABS_X, ABS_Y, ABS_RX, ABS_RY, ABS_Z, ABS_RZ, ABS_HAT0X, ABS_HAT0Y, ABS_GAS, ABS_BRAKE,
        ] {
            let mut info = AbsInfo::default();
            let rc = unsafe { libc::ioctl(fd, eviocgabs(code) as _, &mut info) };
            if rc == 0 && info.maximum > info.minimum {
                self.ranges.insert(code, (info.minimum, info.maximum));
            }
        }
        self.fd = fd;
        self.path = path.to_string();
        self.active = true;
        self.reset_state();
        Ok(())
    }

    pub fn stop(&mut self) {
        if self.fd >= 0 {
            unsafe { libc::close(self.fd) };
            self.fd = -1;
        }
        if self.active {
            self.active = false;
            self.path.clear();
            self.reset_state();
        }
    }

    fn normalized(&self, code: u16, value: i32, centred: bool) -> f64 {
        let (min, max) = self.ranges.get(&code).copied().unwrap_or((-32768, 32767));
        let span = (max - min) as f64;
        if span <= 0.0 {
            return 0.0;
        }
        if !centred {
            return ((value - min) as f64 / span).clamp(0.0, 1.0);
        }
        let v = (value as f64 - (max + min) as f64 / 2.0) / (span / 2.0);
        if v.abs() < 0.06 {
            0.0
        } else {
            v.clamp(-1.0, 1.0)
        }
    }

    fn handle_event(&mut self, e: &InputEvent) {
        if e.type_ == EV_KEY {
            if let Some(name) = button_name(e.code, self.swap_xy) {
                self.state.set_bool(name, e.value != 0);
            }
        } else if e.type_ == EV_ABS {
            match e.code {
                ABS_X => {
                    let v = self.normalized(e.code, e.value, true);
                    self.state.lx = v;
                }
                ABS_Y => {
                    let v = self.normalized(e.code, e.value, true);
                    self.state.ly = v;
                }
                ABS_RX => {
                    let v = self.normalized(e.code, e.value, true);
                    self.state.rx = v;
                }
                ABS_RY => {
                    let v = self.normalized(e.code, e.value, true);
                    self.state.ry = v;
                }
                ABS_Z | ABS_BRAKE => {
                    let v = self.normalized(e.code, e.value, false);
                    self.state.lt = v;
                }
                ABS_RZ | ABS_GAS => {
                    let v = self.normalized(e.code, e.value, false);
                    self.state.rt = v;
                }
                ABS_HAT0X => {
                    self.state.left = e.value < 0;
                    self.state.right = e.value > 0;
                }
                ABS_HAT0Y => {
                    self.state.up = e.value < 0;
                    self.state.down = e.value > 0;
                }
                _ => {}
            }
        }
    }

    fn demo_step(&mut self) {
        self.demo_tick += 1;
        let t = self.demo_tick as f64 * 0.07;
        self.state.lx = 0.75 * t.cos();
        self.state.ly = 0.75 * t.sin();
        self.state.rx = 0.5 * (t * 1.4).sin();
        self.state.ry = -0.4 * (t * 0.9).cos();
        self.state.lt = (t * 0.8).sin() + 1.0;
        self.state.lt /= 2.0;
        self.state.rt = 0.85;
        const SEQUENCE: [&str; 10] = [
            "a", "b", "y", "x", "rb", "up", "right", "down", "left", "start",
        ];
        let active = (self.demo_tick / 12) % 10;
        for (i, name) in SEQUENCE.iter().enumerate() {
            self.state.set_bool(name, i as i64 == active);
        }
        self.state.rb = true;
    }

    /// Called from the UI loop: reads the controller's events or advances the demo animation.
    /// Returns a message for people when the controller was disconnected.
    pub fn poll(&mut self) -> Option<String> {
        if !self.active {
            return None;
        }
        if self.demo {
            if self.demo_timer.elapsed() >= Duration::from_millis(50) {
                self.demo_timer = Instant::now();
                self.demo_step();
            }
            return None;
        }
        if self.fd < 0 {
            return None;
        }
        let mut buf = [0u8; std::mem::size_of::<InputEvent>() * 64];
        loop {
            let n = unsafe { libc::read(self.fd, buf.as_mut_ptr() as *mut _, buf.len()) };
            if n > 0 {
                let size = std::mem::size_of::<InputEvent>();
                let count = n as usize / size;
                for i in 0..count {
                    let off = i * size;
                    let ev: InputEvent = unsafe {
                        std::ptr::read_unaligned(buf.as_ptr().add(off) as *const InputEvent)
                    };
                    self.handle_event(&ev);
                }
            } else if n == 0 {
                break;
            } else {
                let err = std::io::Error::last_os_error();
                let raw = err.raw_os_error().unwrap_or(0);
                if raw == libc::EAGAIN || raw == libc::EWOULDBLOCK {
                    break;
                }
                self.stop();
                return Some("The controller was disconnected.".into());
            }
        }
        None
    }

    /// Rumbles for `milliseconds`; Ok(false) when the play command couldn't be sent.
    pub fn rumble(&self, path: &str, milliseconds: i32) -> Result<bool, String> {
        if self.demo {
            return Ok(true);
        }
        let c =
            CString::new(path).map_err(|_| "Can't reach the controller to rumble.".to_string())?;
        let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDWR | libc::O_CLOEXEC) };
        if fd < 0 {
            return Err("Can't reach the controller to rumble.".into());
        }
        let mut effect = FfEffect {
            type_: FF_RUMBLE,
            id: -1,
            replay: FfReplay {
                length: milliseconds.clamp(50, 2000) as u16,
                delay: 0,
            },
            ..Default::default()
        };
        effect.union[0] = 0x00;
        effect.union[1] = 0xC0;
        effect.union[2] = 0x00;
        effect.union[3] = 0x80;
        if unsafe { libc::ioctl(fd, eviocsff() as _, &effect) } < 0 {
            unsafe { libc::close(fd) };
            return Err("This controller can't rumble.".into());
        }
        let id = effect.id;
        let play = InputEvent {
            time: TimeVal::default(),
            type_: EV_FF,
            code: id as u16,
            value: 1,
        };
        let written = unsafe {
            libc::write(
                fd,
                &play as *const InputEvent as *const libc::c_void,
                std::mem::size_of::<InputEvent>(),
            )
        };
        let ok = written as usize == std::mem::size_of::<InputEvent>();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis((milliseconds + 250) as u64));
            unsafe {
                libc::ioctl(fd, eviocrmff() as _, &id);
                libc::close(fd);
            }
        });
        Ok(ok)
    }
}

impl Drop for Tester {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evdev_structs_match_the_kernel() {
        assert_eq!(std::mem::size_of::<AbsInfo>(), 24);
        assert_eq!(std::mem::size_of::<InputEvent>(), 24);
        assert_eq!(std::mem::size_of::<FfEffect>(), 48);
    }

    #[test]
    fn xbox_swaps_face_buttons() {
        assert_eq!(button_name(BTN_NORTH, false), Some("y"));
        assert_eq!(button_name(BTN_NORTH, true), Some("x"));
        assert_eq!(button_name(BTN_WEST, true), Some("y"));
        assert_eq!(button_name(0x999, true), None);
    }

    #[test]
    fn demo_animates_and_stops_cleanly() {
        let mut t = Tester::new(true);
        t.start("/dev/input/event0", "xbox").unwrap();
        assert!(t.active);
        t.demo_step();
        assert!(t.state.lt >= 0.0 && t.state.rt > 0.8);
        assert!(t.state.rb);
        t.stop();
        assert!(!t.active);
        assert_eq!(t.state.rt, 0.0);
    }
}
