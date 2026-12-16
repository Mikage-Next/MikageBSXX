// SPDX-License-Identifier: GPL-3.0-or-later
//! Log records for the host's callback (`bsxx_set_log_callback`).

use std::ffi::{c_char, c_void, CString};
use std::sync::Mutex;

pub type Callback = extern "C" fn(i32, *const c_char, *const c_char, *mut c_void);

struct Sink {
    cb: Callback,
    ctx: *mut c_void,
    max: i32,
}

// The host's context pointer is passed back as it is; the host says it may
// be used from any thread.
unsafe impl Send for Sink {}

static SINK: Mutex<Option<Sink>> = Mutex::new(None);

pub fn set(cb: Option<Callback>, ctx: *mut c_void, max: i32) {
    if let Ok(mut s) = SINK.lock() {
        *s = cb.map(|cb| Sink { cb, ctx, max });
    }
}

fn emit(level: i32, target: &str, message: &str) {
    let Ok(s) = SINK.lock() else { return };
    let Some(sink) = s.as_ref() else {
        if cfg!(debug_assertions) || cfg!(test) {
            eprintln!("bsxx-mobile [{level}] {target}: {message}");
        }
        return;
    };
    if level > sink.max {
        return;
    }
    let clean = |t: &str| CString::new(t.replace('\0', " ")).unwrap_or_default();
    let (t, m) = (clean(target), clean(message));
    (sink.cb)(level, t.as_ptr(), m.as_ptr(), sink.ctx);
}

pub fn error(target: &str, message: &str) {
    emit(1, target, message);
}

pub fn warn(target: &str, message: &str) {
    emit(2, target, message);
}

pub fn info(target: &str, message: &str) {
    emit(3, target, message);
}

pub fn debug(target: &str, message: &str) {
    emit(4, target, message);
}
