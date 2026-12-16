// SPDX-License-Identifier: GPL-3.0-or-later
//! The C interface of the BSXX runtime for app hosts (the Mikage iOS app).
//! The header is `platform/ios/include/bsxx_mobile.h`; what each call does
//! is written there. The game logic is the runtime's; `host.rs` opens and
//! steps a game for a host, as the player's window does.

pub mod host;
pub mod log;

// The player's font, save folder and sound queue code, shared as they are
// so this crate needs no window or sound device.
#[allow(dead_code, unexpected_cfgs)]
#[path = "../../bsxx-player/src/audio.rs"]
pub mod audio;
#[allow(dead_code)]
#[path = "../../bsxx-player/src/font.rs"]
pub mod font;
#[allow(dead_code)]
#[path = "../../bsxx-player/src/saves.rs"]
pub mod saves;

use host::{Host, Status};
use std::cell::RefCell;
use std::ffi::{c_char, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const ABI_VERSION: u32 = 1;

thread_local! {
    static LAST_ERROR: RefCell<CString> = RefCell::new(CString::default());
}

fn set_error(e: impl Into<String>) {
    let e = e.into().replace('\0', " ");
    LAST_ERROR.with(|l| *l.borrow_mut() = CString::new(e).unwrap_or_default());
}

fn panic_text(p: Box<dyn std::any::Any + Send>) -> String {
    p.downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

/// Runs `f`, turning a panic into `fallback` and an error message.
fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(v) => v,
        Err(p) => {
            let msg = format!("internal error: {}", panic_text(p));
            log::error("panic", &msg);
            set_error(msg);
            fallback
        }
    }
}

/// # Safety
/// `p` is NULL or a NUL-terminated string.
unsafe fn path_arg(p: *const c_char) -> Option<PathBuf> {
    if p.is_null() {
        return None;
    }
    let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    (!s.is_empty()).then(|| PathBuf::from(s))
}

/// The session the host holds.
pub struct BsxxSession {
    host: Host,
}

/// The sound output the host's audio thread holds.
pub struct BsxxAudio {
    pipe: Arc<Mutex<audio::Pipe>>,
    frames: Vec<[f32; 2]>,
}

#[repr(C)]
pub struct BsxxConfig {
    pub struct_size: u32,
    pub game_path: *const c_char,
    pub save_dir: *const c_char,
}

#[no_mangle]
pub extern "C" fn bsxx_abi_version() -> u32 {
    ABI_VERSION
}

#[no_mangle]
pub extern "C" fn bsxx_last_error() -> *const c_char {
    LAST_ERROR.with(|l| l.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn bsxx_set_log_callback(
    cb: Option<log::Callback>,
    ctx: *mut c_void,
    max_level: i32,
) {
    log::set(cb, ctx, max_level);
}

/// # Safety
/// `path` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn bsxx_register_font(path: *const c_char, face: u32, kind: u32) -> i32 {
    let Some(path) = (unsafe { path_arg(path) }) else {
        set_error("no font path");
        return -1;
    };
    guard(-1, || {
        let chinese = kind == 2 || kind == 3;
        let serif = kind == 1 || kind == 3;
        match host::register_font(&path, face, chinese, serif) {
            Ok(()) => 0,
            Err(e) => {
                log::warn("font", &e);
                set_error(e);
                -1
            }
        }
    })
}

#[no_mangle]
pub extern "C" fn bsxx_clear_fonts() {
    guard((), host::clear_fonts);
}

/// # Safety
/// `path` is a NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn bsxx_probe(path: *const c_char) -> i32 {
    let Some(path) = (unsafe { path_arg(path) }) else {
        return 0;
    };
    guard(0, || i32::from(host::find_game(&path).is_ok()))
}

/// # Safety
/// `config` points to a `BsxxConfig` whose strings are NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn bsxx_open(config: *const BsxxConfig) -> *mut BsxxSession {
    if config.is_null() {
        set_error("no config");
        return std::ptr::null_mut();
    }
    let c = unsafe { &*config };
    if (c.struct_size as usize) < std::mem::size_of::<BsxxConfig>() {
        set_error("config is too small (struct_size)");
        return std::ptr::null_mut();
    }
    let Some(game) = (unsafe { path_arg(c.game_path) }) else {
        set_error("no game path");
        return std::ptr::null_mut();
    };
    let save = unsafe { path_arg(c.save_dir) };
    guard(std::ptr::null_mut(), || {
        match Host::open(&game, save.as_deref()) {
            Ok(host) => Box::into_raw(Box::new(BsxxSession { host })),
            Err(e) => {
                log::error("open", &e);
                set_error(e);
                std::ptr::null_mut()
            }
        }
    })
}

/// # Safety
/// `s` comes from `bsxx_open`; `w` and `h` are NULL or writable.
#[no_mangle]
pub unsafe extern "C" fn bsxx_screen_size(s: *const BsxxSession, w: *mut u32, h: *mut u32) {
    let Some(s) = (unsafe { s.as_ref() }) else {
        return;
    };
    unsafe {
        if !w.is_null() {
            *w = s.host.size.0;
        }
        if !h.is_null() {
            *h = s.host.size.1;
        }
    }
}

fn status_code(s: Status) -> i32 {
    match s {
        Status::Running => 0,
        Status::Ended => 1,
        Status::Failed => 2,
    }
}

/// # Safety
/// `s` comes from `bsxx_open`.
#[no_mangle]
pub unsafe extern "C" fn bsxx_step(s: *mut BsxxSession, dt_ms: u32) -> i32 {
    let Some(s) = (unsafe { s.as_mut() }) else {
        set_error("no session");
        return 2;
    };
    guard(2, || {
        let st = s.host.step(u64::from(dt_ms));
        if st == Status::Failed {
            set_error(s.host.error().to_string());
        }
        status_code(st)
    })
}

/// # Safety
/// `s` comes from `bsxx_open`; the out pointers are NULL or writable.
#[no_mangle]
pub unsafe extern "C" fn bsxx_frame(
    s: *mut BsxxSession,
    rgba: *mut *const u8,
    w: *mut u32,
    h: *mut u32,
) -> i32 {
    let Some(s) = (unsafe { s.as_mut() }) else {
        return 0;
    };
    let (pixels, (fw, fh), changed) = s.host.frame();
    unsafe {
        if !rgba.is_null() {
            *rgba = if pixels.is_empty() {
                std::ptr::null()
            } else {
                pixels.as_ptr()
            };
        }
        if !w.is_null() {
            *w = fw;
        }
        if !h.is_null() {
            *h = fh;
        }
    }
    i32::from(changed)
}

fn to_pixel(v: f32) -> i32 {
    if v.is_finite() {
        v.floor().clamp(-1_000_000.0, 1_000_000.0) as i32
    } else {
        -1_000_000
    }
}

/// # Safety
/// `s` comes from `bsxx_open`.
#[no_mangle]
pub unsafe extern "C" fn bsxx_pointer(s: *mut BsxxSession, phase: i32, x: f32, y: f32) {
    let Some(s) = (unsafe { s.as_mut() }) else {
        return;
    };
    guard((), || s.host.pointer(phase, to_pixel(x), to_pixel(y)));
}

/// # Safety
/// `s` comes from `bsxx_open`.
#[no_mangle]
pub unsafe extern "C" fn bsxx_wheel(s: *mut BsxxSession, notches: i32) {
    let Some(s) = (unsafe { s.as_mut() }) else {
        return;
    };
    guard((), || s.host.wheel(notches));
}

/// # Safety
/// `s` comes from `bsxx_open`.
#[no_mangle]
pub unsafe extern "C" fn bsxx_key(s: *mut BsxxSession, key: i32, down: i32) {
    let Some(s) = (unsafe { s.as_mut() }) else {
        return;
    };
    guard((), || s.host.key(key, down != 0));
}

/// # Safety
/// `s` comes from `bsxx_open`.
#[no_mangle]
pub unsafe extern "C" fn bsxx_command(s: *mut BsxxSession, command: i32) -> i32 {
    let Some(s) = (unsafe { s.as_mut() }) else {
        return 0;
    };
    guard(0, || i32::from(s.host.command(command)))
}

/// # Safety
/// `s` comes from `bsxx_open`.
#[no_mangle]
pub unsafe extern "C" fn bsxx_control_state(s: *const BsxxSession) -> u32 {
    let Some(s) = (unsafe { s.as_ref() }) else {
        return 0;
    };
    guard(0, || s.host.control_state())
}

/// # Safety
/// `s` comes from `bsxx_open`.
#[no_mangle]
pub unsafe extern "C" fn bsxx_set_focused(s: *mut BsxxSession, focused: i32) {
    let Some(s) = (unsafe { s.as_mut() }) else {
        return;
    };
    guard((), || s.host.set_focused(focused != 0));
}

/// # Safety
/// `s` comes from `bsxx_open`.
#[no_mangle]
pub unsafe extern "C" fn bsxx_audio(s: *mut BsxxSession) -> *mut BsxxAudio {
    let Some(s) = (unsafe { s.as_mut() }) else {
        return std::ptr::null_mut();
    };
    Box::into_raw(Box::new(BsxxAudio {
        pipe: s.host.pipe(),
        frames: Vec::new(),
    }))
}

#[no_mangle]
pub extern "C" fn bsxx_audio_sample_rate() -> u32 {
    host::OUTPUT_RATE
}

/// # Safety
/// `a` comes from `bsxx_audio`; `out` holds `2 * frames` floats.
#[no_mangle]
pub unsafe extern "C" fn bsxx_audio_render(a: *mut BsxxAudio, out: *mut f32, frames: u32) {
    if out.is_null() || frames == 0 {
        return;
    }
    let out = unsafe { std::slice::from_raw_parts_mut(out, frames as usize * 2) };
    let Some(a) = (unsafe { a.as_mut() }) else {
        out.fill(0.0);
        return;
    };
    let ok = catch_unwind(AssertUnwindSafe(|| {
        a.frames.resize(frames as usize, [0.0; 2]);
        match a.pipe.lock() {
            Ok(mut p) => p.pull(&mut a.frames),
            Err(_) => a.frames.fill([0.0; 2]),
        }
        for (o, f) in out.chunks_exact_mut(2).zip(&a.frames) {
            o[0] = f[0];
            o[1] = f[1];
        }
    }));
    if ok.is_err() {
        out.fill(0.0);
    }
}

/// # Safety
/// `a` comes from `bsxx_audio` and is not used again.
#[no_mangle]
pub unsafe extern "C" fn bsxx_audio_release(a: *mut BsxxAudio) {
    if !a.is_null() {
        drop(unsafe { Box::from_raw(a) });
    }
}

/// # Safety
/// `s` comes from `bsxx_open` and is not used again.
#[no_mangle]
pub unsafe extern "C" fn bsxx_close(s: *mut BsxxSession) {
    if s.is_null() {
        return;
    }
    let mut s = unsafe { Box::from_raw(s) };
    guard((), || {
        if s.host.status() == Status::Running {
            s.host.write_common();
        }
        drop(s);
    });
}
