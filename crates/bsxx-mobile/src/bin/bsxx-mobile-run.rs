// SPDX-License-Identifier: GPL-3.0-or-later
//! Headless runner for the C interface's host code: opens a game (folder or
//! disc image) as the app does, steps it at 60 Hz with clicks at a fixed
//! interval, pulls its sound, and writes the last picture as a PNG.
//!
//! bsxx-mobile-run GAME --font FILE[:KIND] ... [--frames N] [--click-every N]
//!     [--save-dir DIR] [--command N@FRAME] [--out FILE.png]
//!
//! KIND is js (Japanese sans, the default), jm (Japanese serif), cs or cm.

use bsxx_mobile::host::{self, Host, Status};
use std::path::PathBuf;

extern "C" fn print_log(
    level: i32,
    target: *const std::ffi::c_char,
    message: *const std::ffi::c_char,
    _ctx: *mut std::ffi::c_void,
) {
    let s = |p: *const std::ffi::c_char| unsafe { std::ffi::CStr::from_ptr(p) }.to_string_lossy();
    eprintln!("[{level}] {}: {}", s(target), s(message));
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut game = None;
    let (mut frames, mut click_every) = (600u32, 0u32);
    let (mut out, mut save_dir) = (PathBuf::from("bsxx-mobile-run.png"), None);
    let mut commands: Vec<(u32, i32)> = Vec::new();
    bsxx_mobile::log::set(Some(print_log), std::ptr::null_mut(), 3);
    while let Some(a) = args.next() {
        let mut val = || args.next().expect("missing value");
        match a.as_str() {
            "--font" => {
                let v = val();
                let (p, kind) = v
                    .rsplit_once(':')
                    .filter(|(_, k)| k.len() == 2)
                    .unwrap_or((&v, "js"));
                host::register_font(p.as_ref(), 0, kind.starts_with('c'), kind.ends_with('m'))
                    .expect("font");
            }
            "--frames" => frames = val().parse().expect("frames"),
            "--click-every" => click_every = val().parse().expect("click-every"),
            "--out" => out = val().into(),
            "--save-dir" => save_dir = Some(PathBuf::from(val())),
            "--command" => {
                let v = val();
                let (c, f) = v.split_once('@').expect("N@FRAME");
                commands.push((f.parse().expect("frame"), c.parse().expect("command")));
            }
            _ => game = Some(PathBuf::from(a)),
        }
    }
    let game = game.expect("game path");
    let mut h = Host::open(&game, save_dir.as_deref()).unwrap_or_else(|e| panic!("open: {e}"));
    eprintln!("screen {}x{}", h.size.0, h.size.1);
    let pipe = h.pipe();
    let mut sound = vec![[0f32; 2]; 800];
    let mut loud = 0usize;
    let (cx, cy) = (h.size.0 as i32 / 2, h.size.1 as i32 * 3 / 4);
    for f in 0..frames {
        for &(at, c) in &commands {
            if at == f {
                eprintln!(
                    "frame {f}: command {c} -> {} (state {:#x})",
                    h.command(c),
                    h.control_state()
                );
            }
        }
        if click_every > 0 && f % click_every == click_every - 1 {
            h.pointer(0, cx, cy);
            h.pointer(1, cx, cy);
            h.pointer(2, cx, cy);
        }
        match h.step(16) {
            Status::Running => {}
            Status::Ended => {
                eprintln!("ended at frame {f}");
                break;
            }
            Status::Failed => panic!("failed at frame {f}: {}", h.error()),
        }
        pipe.lock().unwrap().pull(&mut sound);
        loud += sound.iter().filter(|s| s[0].abs() > 0.01).count();
    }
    eprintln!(
        "audible output frames: {loud}; control state {:#x}",
        h.control_state()
    );
    let (rgba, (w, hgt), _) = h.frame();
    let file = std::fs::File::create(&out).expect("out");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, hgt);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().expect("png");
    let opaque: Vec<u8> = rgba
        .chunks_exact(4)
        .flat_map(|p| [p[0], p[1], p[2], 255])
        .collect();
    wr.write_image_data(&opaque).expect("png");
    h.write_common();
    eprintln!("wrote {}", out.display());
}
