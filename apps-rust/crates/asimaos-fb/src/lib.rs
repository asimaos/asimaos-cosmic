//! Asima OS Cosmic: the software UI shell for the firmware framebuffer (D87), used by Asima Rescue
//! in its RAM system (no X11, no Wayland). iced's tiny-skia renderer draws the same Asima UI
//! widgets as the desktop apps; input comes from evdev (keyboards, mice, touchscreens); the pixels
//! go straight to `/dev/fb0` (or to an in-memory frame for screenshots and tests).

use iced_core::keyboard::key::{Key, Named, NativeCode, Physical};
use iced_core::keyboard::Location;
use iced_core::keyboard::{Event as KeyEvent, Modifiers};
use iced_core::mouse::{self, Button as MouseButton, Cursor};
use iced_core::renderer;
use iced_core::{Event, Point, Size};
use iced_runtime::user_interface::{self, UserInterface};
use iced_tiny_skia::Renderer;
use std::fs::{File, OpenOptions};
use std::os::unix::fs::FileExt;
use std::path::Path;

mod evdev;
mod keymap;

pub use evdev::{idle_sleep, EvdevEvent, Input, Kind as EvdevKind};
pub use keymap::linux_keycode;

/// The framebuffer: `/dev/fb0` (or an in-memory frame of the same size).
pub struct Framebuffer {
    width: u32,
    height: u32,
    stride: u32,
    bpp: u32,
    pixels: Vec<u8>,
    file: Option<File>,
}

impl Framebuffer {
    /// Opens `/dev/fb0` and draws straight into it; falls back to an in-memory 1280×800 frame when
    /// the device isn't there (screenshots, CI).
    pub fn open() -> Self {
        if let Some(fb) = Self::open_device(Path::new("/dev/fb0")) {
            return fb;
        }
        Self::memory(1280, 800)
    }

    pub fn memory(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            stride: width * 4,
            bpp: 32,
            pixels: vec![0; (width * height * 4) as usize],
            file: None,
        }
    }

    fn open_device(path: &Path) -> Option<Self> {
        let file = OpenOptions::new().read(true).write(true).open(path).ok()?;
        let (w, h, bpp, stride) = fb_info(&file)?;
        let pixels = vec![0; (stride as usize) * (h as usize)];
        Some(Self {
            width: w,
            height: h,
            stride,
            bpp,
            pixels,
            file: Some(file),
        })
    }

    pub fn width(&self) -> u32 {
        self.width
    }
    pub fn height(&self) -> u32 {
        self.height
    }
    pub fn is_memory(&self) -> bool {
        self.file.is_none()
    }
    pub fn size(&self) -> Size {
        Size::new(self.width as f32, self.height as f32)
    }

    /// The pixel buffer as tiny-skia expects it (u32 pixels in native order; tiny-skia's RGBA u8
    /// bytes are B,G,R,A per pixel).
    pub fn pixmap_mut(&mut self) -> tiny_skia::PixmapMut<'_> {
        tiny_skia::PixmapMut::from_bytes(&mut self.pixels, self.width, self.height)
            .expect("framebuffer bounds")
    }

    /// Copies the frame to the screen (memory frames have nothing to do).
    pub fn flush(&mut self) -> std::io::Result<()> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        if self.bpp == 32 {
            let visible = (self.width * 4) as usize;
            for y in 0..self.height {
                let off = (y * self.stride) as usize;
                file.write_all_at(&self.pixels[off..off + visible], off as u64)?;
            }
            return Ok(());
        }
        let mut out = Vec::new();
        for y in 0..self.height {
            out.clear();
            let row = (y * self.stride) as usize;
            for x in 0..self.width {
                let i = row + (x * 4) as usize;
                let (b, g, r) = (self.pixels[i], self.pixels[i + 1], self.pixels[i + 2]);
                match self.bpp {
                    16 => {
                        let v = ((r as u16 >> 3) << 11) | ((g as u16 >> 2) << 5) | (b as u16 >> 3);
                        out.extend_from_slice(&v.to_le_bytes());
                    }
                    24 => out.extend_from_slice(&[b, g, r]),
                    _ => out.extend_from_slice(&[b, g, r, 0]),
                }
            }
            file.write_all_at(&out, (y * self.stride) as u64)?;
        }
        Ok(())
    }

    /// Saves the frame as a PNG (screenshots and tests).
    pub fn save_png(&self, path: &Path) -> std::io::Result<()> {
        let mut img = image::RgbaImage::new(self.width, self.height);
        for y in 0..self.height {
            for x in 0..self.width {
                let i = ((y * self.stride) + x * 4) as usize;
                img.put_pixel(
                    x,
                    y,
                    image::Rgba([self.pixels[i + 2], self.pixels[i + 1], self.pixels[i], 255]),
                );
            }
        }
        img.save(path)
            .map_err(|e| std::io::Error::other(e.to_string()))
    }
}

const FBIOGET_VSCREENINFO: libc::c_ulong = 0x4600;
const FBIOGET_FSCREENINFO: libc::c_ulong = 0x4602;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct FbBitfield {
    offset: u32,
    length: u32,
    msb_right: u32,
}

#[repr(C)]
struct FbVarScreenInfo {
    xres: u32,
    yres: u32,
    xres_virtual: u32,
    yres_virtual: u32,
    xoffset: u32,
    yoffset: u32,
    bits_per_pixel: u32,
    _rest: [u8; 64],
    red: FbBitfield,
    green: FbBitfield,
    blue: FbBitfield,
    transp: FbBitfield,
    _rest2: [u8; 64],
}

#[repr(C)]
struct FbFixScreenInfo {
    id: [u8; 16],
    smem_start: usize,
    smem_len: u32,
    fb_type: u32,
    type_aux: u32,
    visual: u32,
    xpanstep: u16,
    ypanstep: u16,
    ywrapstep: u16,
    _pad: u16,
    line_length: u32,
    _rest: [u8; 64],
}

fn fb_info(file: &File) -> Option<(u32, u32, u32, u32)> {
    use std::os::fd::AsRawFd;
    let fd = file.as_raw_fd();
    let mut v: FbVarScreenInfo = unsafe { std::mem::zeroed() };
    let mut f: FbFixScreenInfo = unsafe { std::mem::zeroed() };
    let r1 = unsafe { libc::ioctl(fd, FBIOGET_VSCREENINFO as _, &mut v) };
    let r2 = unsafe { libc::ioctl(fd, FBIOGET_FSCREENINFO as _, &mut f) };
    if r1 != 0 || r2 != 0 || v.xres == 0 || v.yres == 0 || f.line_length == 0 {
        return None;
    }
    Some((v.xres, v.yres, v.bits_per_pixel, f.line_length))
}

/// What the keymap and pointer need to know between events.
#[derive(Debug, Default)]
pub struct InputState {
    pub cursor: Point,
    pub shift: bool,
    pub altgr: bool,
    pub modifiers: Modifiers,
}

fn named_key(name: &str) -> Option<Named> {
    Some(match name {
        "Enter" | "Return" | "KP_Enter" => Named::Enter,
        "Backspace" | "BackSpace" => Named::Backspace,
        "Escape" => Named::Escape,
        "Tab" => Named::Tab,
        "ArrowUp" | "Up" => Named::ArrowUp,
        "ArrowDown" | "Down" => Named::ArrowDown,
        "ArrowLeft" | "Left" => Named::ArrowLeft,
        "ArrowRight" | "Right" => Named::ArrowRight,
        "Delete" => Named::Delete,
        "Home" => Named::Home,
        "End" => Named::End,
        "PageUp" | "Page_Up" => Named::PageUp,
        "PageDown" | "Page_Down" => Named::PageDown,
        "Insert" => Named::Insert,
        _ => return None,
    })
}

/// Turns evdev input into iced events. Key presses/releases come with a logical key (the character
/// for this layout, or a named key); Shift and AltGr track the modifiers.
pub fn evdev_to_iced(ev: &EvdevEvent, state: &mut InputState, bounds: Size) -> Option<Event> {
    match ev.kind {
        EvdevKind::Key(code, value) => {
            if code == 42 || code == 54 {
                state.shift = value != 0;
                if value != 2 {
                    state.modifiers = if state.shift {
                        Modifiers::SHIFT
                    } else {
                        Modifiers::empty()
                    };
                }
                state.modifiers.set(Modifiers::SHIFT, state.shift);
                return Some(Event::Keyboard(KeyEvent::ModifiersChanged(state.modifiers)));
            }
            if code == 100 {
                state.altgr = value != 0;
            }
            let mapped = linux_keycode(code, state.shift, state.altgr)?;
            if value == 0 {
                return Some(Event::Keyboard(KeyEvent::KeyReleased {
                    key: key_from(&mapped),
                    modified_key: key_from(&mapped),
                    physical_key: Physical::Unidentified(NativeCode::Unidentified),
                    location: Location::Standard,
                    modifiers: state.modifiers,
                }));
            }
            let key = key_from(&mapped);
            let text = match &key {
                Key::Character(c) => Some(c.clone()),
                _ => None,
            };
            Some(Event::Keyboard(KeyEvent::KeyPressed {
                key: key.clone(),
                modified_key: key,
                physical_key: Physical::Unidentified(NativeCode::Unidentified),
                location: Location::Standard,
                modifiers: state.modifiers,
                text,
                repeat: value == 2,
            }))
        }
        EvdevKind::Rel(dx, dy) => {
            let p = state.cursor;
            state.cursor = Point::new(
                (p.x + dx as f32 / 2.0).clamp(0.0, bounds.width),
                (p.y + dy as f32 / 2.0).clamp(0.0, bounds.height),
            );
            Some(Event::Mouse(mouse::Event::CursorMoved {
                position: state.cursor,
            }))
        }
        EvdevKind::Abs(x, y) => {
            let p = state.cursor;
            state.cursor = Point::new(
                if x >= 0.0 { x * bounds.width } else { p.x },
                if y >= 0.0 { y * bounds.height } else { p.y },
            );
            Some(Event::Mouse(mouse::Event::CursorMoved {
                position: state.cursor,
            }))
        }
        EvdevKind::Button(code, value) => {
            let button = match code {
                0x110 => MouseButton::Left,
                0x111 => MouseButton::Right,
                0x112 => MouseButton::Middle,
                _ => return None,
            };
            let event = if value == 0 {
                mouse::Event::ButtonReleased(button)
            } else {
                mouse::Event::ButtonPressed(button)
            };
            Some(Event::Mouse(event))
        }
    }
}

fn key_from(name: &str) -> Key {
    if let Some(n) = named_key(name) {
        Key::Named(n)
    } else {
        Key::Character(name.into())
    }
}

/// A rendered frame of the program, kept in a cache between passes.
pub type Cache = user_interface::Cache;

/// Draws a view (the whole screen) into `fb`: the same iced widget tree and tiny-skia renderer
/// the desktop apps use, without a window. Runs the input events through the tree and returns the
/// messages they produce. The caller updates its state and draws again when something changed.
///
/// `view` is `iced::Element<'a, Message, iced::Theme, Renderer>`; `theme` is the app's theme;
/// `style` from `theme.base()` (the background and default text colour).
#[allow(clippy::too_many_arguments)]
pub fn draw<'a, Message: 'a>(
    fb: &mut Framebuffer,
    cache: &mut Cache,
    renderer_: &mut Renderer,
    theme: &iced_core::Theme,
    background: iced_core::Color,
    view: impl FnOnce() -> iced_core::Element<'a, Message, iced_core::Theme, Renderer>,
    events: &[Event],
    cursor: Cursor,
    messages: &mut Vec<Message>,
) {
    let size = fb.size();
    let mut ui = UserInterface::build(view(), size, std::mem::take(cache), renderer_);
    let mut clipboard = iced_core::clipboard::Null;
    let _ = ui.update(events, cursor, renderer_, &mut clipboard, messages);
    let style = renderer::Style {
        text_color: iced_core::theme::Base::base(theme).text_color,
    };
    ui.draw(renderer_, theme, &style, cursor);
    *cache = ui.into_cache();

    let (w, h) = (fb.width, fb.height);
    let mut pixmap = fb.pixmap_mut();
    let mut clip = tiny_skia::Mask::new(w, h).expect("clip mask");
    let viewport = iced_graphics::Viewport::with_physical_size(Size::new(w, h), 1.0);
    renderer_.draw(
        &mut pixmap,
        &mut clip,
        &viewport,
        &[iced_core::Rectangle::with_size(size)],
        background,
    );
    let _ = pixmap;
    let _ = fb.flush();
}

/// Saves a frame of `width`×`height` directly from the renderer's layers (screenshots/tests).
pub fn draw_to_memory<'a, Message: 'a>(
    width: u32,
    height: u32,
    renderer_: &mut Renderer,
    theme: &iced_core::Theme,
    view: impl FnOnce() -> iced_core::Element<'a, Message, iced_core::Theme, Renderer>,
) -> Framebuffer {
    let mut fb = Framebuffer::memory(width, height);
    let mut cache = Cache::new();
    let _ = &mut cache;
    let mut messages = Vec::new();
    draw(
        &mut fb,
        &mut cache,
        renderer_,
        theme,
        iced_core::theme::Base::base(theme).background_color,
        view,
        &[],
        Cursor::Unavailable,
        &mut messages,
    );
    let _ = messages;
    fb
}

/// Draws the UI straight into the framebuffer (the app loop's one step): view → iced tree →
/// tiny-skia → `/dev/fb0`. Returns the messages from the input events.
pub fn present<'a, Message: 'a>(
    fb: &mut Framebuffer,
    cache: &mut Cache,
    renderer: &mut Renderer,
    theme: &iced_core::Theme,
    view: impl FnOnce() -> iced_core::Element<'a, Message, iced_core::Theme, Renderer>,
    events: &[Event],
    cursor: Cursor,
) -> Vec<Message> {
    let mut messages = Vec::new();
    draw(
        fb,
        cache,
        renderer,
        theme,
        iced_core::theme::Base::base(theme).background_color,
        view,
        events,
        cursor,
        &mut messages,
    );
    messages
}
