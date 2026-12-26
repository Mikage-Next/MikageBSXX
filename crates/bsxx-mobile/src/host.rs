// SPDX-License-Identifier: GPL-3.0-or-later
//! One game for a host: opening it (folder or disc image, fonts, saves),
//! stepping it, its picture and its sound. No C types here; `lib.rs` is the
//! C interface around it, and the headless runner uses it directly.

use crate::audio::Pipe;
use crate::font::{self, Lang, Style};
use crate::log;
use bsxx_format::{game, iso, save, script};
use bsxx_runtime::picture::GameAssets;
use bsxx_runtime::screens::{Input, KeyCode};
use bsxx_runtime::session::{Config, Event, HostCommand, Session};
use bsxx_runtime::windows::text::FontFile;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The rate the host pulls the sound at.
pub const OUTPUT_RATE: u32 = 48_000;

/// The longest stretch of game time one step lets pass.
const MAX_STEP_MS: u64 = 100;

/// A font the host registered.
#[derive(Clone)]
pub struct HostFont {
    pub path: PathBuf,
    pub data: Arc<Vec<u8>>,
    pub face: u32,
    pub chinese: bool,
    pub style: Style,
}

static FONTS: Mutex<Vec<HostFont>> = Mutex::new(Vec::new());

/// Adds a font for the sessions opened later.
pub fn register_font(path: &Path, face: u32, chinese: bool, serif: bool) -> Result<(), String> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    ab_glyph::FontRef::try_from_slice_and_index(&data, face)
        .map_err(|e| format!("{}: not a font ({e})", path.display()))?;
    let style = if serif { Style::Serif } else { Style::Sans };
    let mut fonts = FONTS.lock().map_err(|_| "font list poisoned".to_string())?;
    fonts.retain(|f| !(f.path == path && f.face == face));
    fonts.push(HostFont {
        path: path.to_path_buf(),
        data: Arc::new(data),
        face,
        chinese,
        style,
    });
    Ok(())
}

pub fn clear_fonts() {
    if let Ok(mut f) = FONTS.lock() {
        f.clear();
    }
}

/// The registered faces in the order the text uses them: the faces of the
/// text's language first (for Chinese text the sans ones, else the style of
/// the face the game names), then the other style, then the other language.
pub fn order_fonts(fonts: &[HostFont], lang: Lang, named_style: Style) -> Vec<HostFont> {
    let chinese_first = lang == Lang::Chinese;
    let style = if chinese_first {
        Style::Sans
    } else {
        named_style
    };
    let mut out: Vec<HostFont> = Vec::new();
    for chinese in [chinese_first, !chinese_first] {
        for st in [
            style,
            if style == Style::Sans {
                Style::Serif
            } else {
                Style::Sans
            },
        ] {
            for f in fonts
                .iter()
                .filter(|f| f.chinese == chinese && f.style == st)
            {
                out.push(f.clone());
            }
        }
    }
    out
}

/// Where a game is: its folder or disc image, and the folders laid over it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameLocation {
    pub path: PathBuf,
    /// Folders whose files replace the game's, first one wins: a
    /// translation patch copied next to a disc image (see [`overlays_for`]).
    pub overlays: Vec<PathBuf>,
}

/// The game a path names. An image is the game. In a folder, the first
/// disc image (by name) that holds `bsxx.dat` is the game, with the folder
/// laid over it, so loose files there (a translation patch's `bsxx.dat`,
/// `bsxx.cfg`, ...) replace the image's. Without one, a folder with
/// `bsxx.dat` (below it too) is the game.
pub fn find_game(path: &Path) -> Result<GameLocation, String> {
    if !path.exists() {
        return Err(format!("{} does not exist", path.display()));
    }
    if !path.is_dir() {
        return if iso::is_iso_file(path) {
            Ok(GameLocation {
                path: path.to_path_buf(),
                overlays: path.parent().map(overlays_for).unwrap_or_default(),
            })
        } else {
            Err(format!(
                "{} is not a folder or a disc image",
                path.display()
            ))
        };
    }
    let mut images: Vec<PathBuf> = std::fs::read_dir(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_image_name(p) && iso::is_iso_file(p))
        .collect();
    images.sort();
    for image in images {
        if game::GameFiles::open(&image).is_ok_and(|g| g.exists("bsxx.dat")) {
            return Ok(GameLocation {
                path: image,
                overlays: overlays_for(path),
            });
        }
    }
    if game::GameFiles::open(path).is_ok_and(|g| g.exists("bsxx.dat")) {
        return Ok(GameLocation {
            path: path.to_path_buf(),
            overlays: Vec::new(),
        });
    }
    Err(format!(
        "{}: no bsxx.dat in the folder or in a disc image there",
        path.display()
    ))
}

/// The overlay folders for a disc image kept in `folder`: each direct
/// subfolder holding a loose `bsxx.dat` (a patch unpacked into a folder of
/// its own, by name), then the folder itself. Save folders are skipped.
pub fn overlays_for(folder: &Path) -> Vec<PathBuf> {
    let mut subs: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| {
                    let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase());
                    p.is_dir()
                        && !matches!(name.as_deref(), Some("savedata" | "save"))
                        && has_file(p, "bsxx.dat")
                })
                .collect()
        })
        .unwrap_or_default();
    subs.sort();
    subs.push(folder.to_path_buf());
    subs
}

fn has_file(dir: &Path, name: &str) -> bool {
    std::fs::read_dir(dir).is_ok_and(|rd| {
        rd.flatten().any(|e| {
            e.file_name().to_string_lossy().eq_ignore_ascii_case(name) && e.path().is_file()
        })
    })
}

/// Disc image names the folder search opens: `.iso`, `.img` and `.mdf`
/// (Alcohol's image of a DVD, 2048-byte sectors like an ISO). The volume
/// descriptor decides; a CD image with raw 2352-byte sectors is not read.
fn is_image_name(p: &Path) -> bool {
    p.extension().is_some_and(|e| {
        let e = e.to_string_lossy();
        ["iso", "img", "mdf"]
            .iter()
            .any(|x| e.eq_ignore_ascii_case(x))
    })
}

/// The game's own screen size ([main window] of bsxx.cfg), else 800x600.
fn game_size(game: &game::GameFiles) -> (u32, u32) {
    let from_cfg = game.config().ok().and_then(|c| {
        let m = c.section("main window")?;
        Some((
            u32::try_from(m.int("width")?).ok()?,
            u32::try_from(m.int("height")?).ok()?,
        ))
    });
    from_cfg
        .filter(|s| s.0 > 0 && s.1 > 0)
        .unwrap_or((800, 600))
}

/// The original's save folder for a game: `save` (any case) in the folder
/// with bsxx.dat, or next to an image.
fn original_save_dir(game_path: &Path, data_dir: Option<&Path>) -> Option<PathBuf> {
    let base = data_dir.map_or_else(|| crate::saves::game_folder(game_path), Path::to_path_buf);
    std::fs::read_dir(&base).ok()?.flatten().find_map(|e| {
        (e.file_name().to_string_lossy().eq_ignore_ascii_case("save") && e.path().is_dir())
            .then(|| e.path())
    })
}

/// The host's save folder: made when missing, and then filled with the
/// files of the original's save folder, so its saves load.
fn prepare_save_dir(dir: &Path, original: Option<&Path>) -> Result<(), String> {
    if dir.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let Some(from) = original.filter(|o| *o != dir) else {
        return Ok(());
    };
    let mut copied = 0;
    if let Ok(rd) = std::fs::read_dir(from) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_file() && std::fs::copy(&p, dir.join(e.file_name())).is_ok() {
                copied += 1;
            }
        }
    }
    log::info(
        "saves",
        &format!(
            "copied {copied} files of {} to {}",
            from.display(),
            dir.display()
        ),
    );
    Ok(())
}

/// What a host step reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Running,
    Ended,
    Failed,
}

/// A running game.
pub struct Host {
    pub session: Session,
    pub size: (u32, u32),
    status: Status,
    error: String,
    /// The last picture and its count of changes.
    frame: Vec<u8>,
    frame_dims: (u32, u32),
    changes: u64,
    served: u64,
    pipe: Arc<Mutex<Pipe>>,
    buttons: (bool, bool),
    /// Ctrl held by the app (its Skip quick action).
    ctrl: bool,
}

impl Host {
    /// Opens the game at `path` (a folder or an image, see [`find_game`]).
    /// `save_dir` None: the game's own save folder.
    pub fn open(path: &Path, save_dir: Option<&Path>) -> Result<Host, String> {
        let location = find_game(path)?;
        let game_path = location.path;
        let files = game::GameFiles::open(&game_path)
            .map_err(|e| e.to_string())?
            .with_overlays(location.overlays);
        log::info("open", &format!("game {}", files.describe()));
        for dir in files.overlays() {
            log::info("open", &format!("overlay {}", dir.display()));
        }
        let data_dir = files.root_dir().map(Path::to_path_buf);
        let dat = files
            .read("bsxx.dat")
            .map_err(|e| format!("{}: no bsxx.dat ({e})", game_path.display()))?;
        let script = script::Script::parse(dat).map_err(|e| e.to_string())?;
        let messages: Vec<String> = (0..script.string_count(script::MESSAGE_TABLE).min(4000))
            .filter_map(|i| script.message(i).ok())
            .collect();
        let lang = font::probe(messages.iter().map(String::as_str));
        let hash = script.save_hash();
        let vm = bsxx_vm::Vm::new(script).map_err(|e| e.to_string())?;
        let size = game_size(&files);

        let face = files
            .config()
            .ok()
            .and_then(|c| {
                c.get("default font", "fontface")
                    .map(|s| s.trim().to_string())
            })
            .unwrap_or_default();
        let registered = FONTS.lock().map(|f| f.clone()).unwrap_or_default();
        let ordered = order_fonts(&registered, lang, font::style_of(&face));
        log::info(
            "open",
            &format!(
                "text {lang:?}, face {face:?} ({:?}), fonts {}",
                font::style_of(&face),
                ordered
                    .iter()
                    .map(|f| format!("{}#{}", f.path.display(), f.face))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        );
        if ordered.is_empty() {
            return Err("no font registered".into());
        }
        let font: Vec<FontFile> = ordered
            .iter()
            .map(|f| FontFile {
                data: f.data.as_ref().clone(),
                index: f.face,
            })
            .collect();

        let sounds = bsxx_audio::GameSounds::scan(&files).map_err(|e| e.to_string())?;
        let config = Config {
            width: size.0,
            height: size.1,
            font,
            // One script frame per display frame (60 Hz), as the player.
            frame_ms: 16,
            ..Config::default()
        };
        let mut session = Session::new(vm, Box::new(GameAssets::new(files)), config);
        session.set_sound(bsxx_audio::Sound::new(Box::new(sounds), crate::audio::RATE));
        session.capture_audio(true);
        // The player's start values when there is no common.dat: master
        // 30%, the rest 50%.
        {
            let o = &mut session.options;
            o.master_volume = 0.3;
            o.bgm_volume = 0.5;
            o.attenuated_bgm = 0.5;
            o.se_volume = 0.5;
            o.bgs_volume = 0.5;
            o.voice_volume = 0.5;
            o.bgv_volume = 0.5;
        }
        let dir = match save_dir {
            Some(d) => {
                let original = original_save_dir(&game_path, data_dir.as_deref());
                prepare_save_dir(d, original.as_deref()).map(|()| d.to_path_buf())
            }
            None => crate::saves::save_dir(&game_path, data_dir.as_deref(), &hash),
        };
        match dir {
            Ok(dir) => {
                if let Ok(data) = std::fs::read(dir.join("common.dat")) {
                    let loaded = session
                        .common_layout_for(&data)
                        .map_err(|e| e.to_string())
                        .and_then(|l| save::CommonSave::read(&data, &l).map_err(|e| e.to_string()))
                        .and_then(|c| session.load_common(&c).map_err(|e| e.to_string()));
                    if let Err(e) = loaded {
                        log::warn("saves", &format!("common.dat not used: {e}"));
                    }
                }
                log::info("saves", &format!("saves in {}", dir.display()));
                session.options.save_dir = Some(dir);
            }
            Err(e) => log::warn("saves", &format!("saves are off: {e}")),
        }

        let mut host = Host {
            session,
            size,
            status: Status::Running,
            error: String::new(),
            frame: Vec::new(),
            frame_dims: (0, 0),
            changes: 0,
            served: 0,
            pipe: Arc::new(Mutex::new(Pipe::new(OUTPUT_RATE))),
            buttons: (false, false),
            ctrl: false,
        };
        host.capture_frame();
        Ok(host)
    }

    pub fn error(&self) -> &str {
        &self.error
    }

    pub fn status(&self) -> Status {
        self.status
    }

    /// The sound queue the host's audio thread pulls from.
    pub fn pipe(&self) -> Arc<Mutex<Pipe>> {
        Arc::clone(&self.pipe)
    }

    fn fail(&mut self, e: String) {
        log::error("step", &e);
        self.error = e;
        self.status = Status::Failed;
    }

    /// Lets `dt_ms` pass in the game, queues the sound and takes the
    /// picture.
    pub fn step(&mut self, dt_ms: u64) -> Status {
        if self.status != Status::Running {
            return self.status;
        }
        // A held Ctrl key repeats on Windows, and the game starts skip at
        // the next message wait on each repeat. The app sends one key down,
        // so it repeats here: skip starts once the game reaches a message,
        // and starts again after a choice or a screen stopped it.
        if self.ctrl {
            self.session.set_ctrl(true);
        }
        if let Err(e) = self.session.advance(dt_ms.min(MAX_STEP_MS)) {
            self.fail(e.to_string());
            return self.status;
        }
        for e in self.session.take_events() {
            match e {
                Event::Unsupported(t) => log::warn("runtime", &format!("unsupported: {t}")),
                Event::System(t) => log::debug("runtime", &t),
                _ => {}
            }
        }
        let audio = self.session.take_audio();
        if !audio.is_empty() {
            if let Ok(mut p) = self.pipe.lock() {
                p.push(&audio);
            }
        }
        if self.session.has_quit() {
            if let Err(e) = self.session.write_common() {
                log::warn("saves", &format!("common.dat not written: {e}"));
            }
            self.status = Status::Ended;
            log::info("step", "the game quit");
            return self.status;
        }
        self.capture_frame();
        self.status
    }

    fn capture_frame(&mut self) {
        let canvas = self.session.snapshot();
        let dims = (canvas.width, canvas.height);
        if dims != self.frame_dims || canvas.rgba != self.frame {
            self.frame = canvas.rgba;
            self.frame_dims = dims;
            self.changes += 1;
        }
    }

    /// The picture, and whether it changed since the last call.
    pub fn frame(&mut self) -> (&[u8], (u32, u32), bool) {
        let changed = self.served != self.changes;
        self.served = self.changes;
        (&self.frame, self.frame_dims, changed)
    }

    fn inside(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as u32) < self.size.0 && (y as u32) < self.size.1
    }

    /// The pointer, in game pixels: 0 move, 1 left down, 2 left up, 3 right
    /// down, 4 right up. A press outside the screen only moves the pointer
    /// (a left up always goes through, to end a drag).
    pub fn pointer(&mut self, phase: i32, x: i32, y: i32) {
        if self.status != Status::Running {
            return;
        }
        let inside = self.inside(x, y);
        let s = &mut self.session;
        match phase {
            0 => s.input(Input::Move(x, y)),
            1 if inside => {
                self.buttons.0 = true;
                s.set_buttons(self.buttons.0, self.buttons.1);
                s.left_down(x, y);
            }
            2 => {
                if self.buttons.0 {
                    self.buttons.0 = false;
                    s.set_buttons(self.buttons.0, self.buttons.1);
                    s.left_up(x, y);
                }
            }
            3 if inside => {
                self.buttons.1 = true;
                s.set_buttons(self.buttons.0, self.buttons.1);
                s.input(Input::RightDown(x, y));
            }
            4 => {
                self.buttons.1 = false;
                s.set_buttons(self.buttons.0, self.buttons.1);
            }
            _ => s.input(Input::Move(x, y)),
        }
    }

    pub fn wheel(&mut self, notches: i32) {
        if self.status != Status::Running || notches == 0 {
            return;
        }
        let step = notches.signum();
        for _ in 0..notches.unsigned_abs().min(10) {
            self.session.input(Input::Wheel(step));
        }
    }

    /// A key of `bsxx_mobile.h` (BSXX_KEY_*), down or up.
    pub fn key(&mut self, key: i32, down: bool) {
        if self.status != Status::Running {
            return;
        }
        let code = match key {
            1 => KeyCode::Enter,
            2 => KeyCode::Escape,
            3 => KeyCode::Up,
            4 => KeyCode::Down,
            5 => KeyCode::Left,
            6 => KeyCode::Right,
            7 => KeyCode::Space,
            8 => KeyCode::Tab,
            9 => KeyCode::PageUp,
            10 => KeyCode::PageDown,
            11 => {
                self.ctrl = down;
                self.session.set_ctrl(down);
                return;
            }
            // VK_F6: the status screen.
            12 => KeyCode::Other(0x75),
            13 => KeyCode::Other(bsxx_runtime::session::KEY_F7),
            _ => return,
        };
        if down {
            self.session.key_down(code);
        }
    }

    /// A button bar command (the app's GameCommand raw values).
    pub fn command(&mut self, command: i32) -> bool {
        if self.status != Status::Running {
            return false;
        }
        command_of(command).is_some_and(|c| self.session.host_command(c))
    }

    /// The control bits of `bsxx_mobile.h`.
    pub fn control_state(&self) -> u32 {
        if self.status != Status::Running {
            return 0;
        }
        let s = &self.session;
        let mut bits = 0u32;
        if s.host_auto() {
            bits |= 1;
        }
        if s.host_skip() {
            bits |= 1 << 1;
        }
        for (i, c) in [
            HostCommand::Auto,
            HostCommand::Skip,
            HostCommand::QuickSave,
            HostCommand::QuickLoad,
            HostCommand::Backlog,
            HostCommand::Save,
            HostCommand::Load,
        ]
        .into_iter()
        .enumerate()
        {
            if s.host_can(c) {
                bits |= 1 << (8 + i);
            }
        }
        bits
    }

    /// Going to the background lets go of everything held and writes the
    /// settings, since the system may end a background app.
    pub fn set_focused(&mut self, focused: bool) {
        if focused {
            return;
        }
        self.buttons = (false, false);
        self.session.set_buttons(false, false);
        self.ctrl = false;
        self.session.set_ctrl(false);
        self.write_common();
    }

    pub fn write_common(&mut self) {
        if self.session.options.save_dir.is_none() {
            return;
        }
        if let Err(e) = self.session.write_common() {
            log::warn("saves", &format!("common.dat not written: {e}"));
        }
    }
}

fn command_of(command: i32) -> Option<HostCommand> {
    Some(match command {
        1 => HostCommand::Auto,
        2 => HostCommand::Skip,
        3 => HostCommand::QuickSave,
        4 => HostCommand::QuickLoad,
        5 => HostCommand::Backlog,
        6 => HostCommand::Save,
        7 => HostCommand::Load,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(name: &str, chinese: bool, style: Style) -> HostFont {
        HostFont {
            path: PathBuf::from(name),
            data: Arc::new(Vec::new()),
            face: 0,
            chinese,
            style,
        }
    }

    fn names(v: &[HostFont]) -> Vec<String> {
        v.iter().map(|f| f.path.display().to_string()).collect()
    }

    #[test]
    fn fonts_follow_language_and_style() {
        let all = [
            f("pingfang", true, Style::Sans),
            f("hiragino-sans", false, Style::Sans),
            f("hiragino-mincho", false, Style::Serif),
        ];
        assert_eq!(
            names(&order_fonts(&all, Lang::Japanese, Style::Serif)),
            ["hiragino-mincho", "hiragino-sans", "pingfang"]
        );
        assert_eq!(
            names(&order_fonts(&all, Lang::Japanese, Style::Sans)),
            ["hiragino-sans", "hiragino-mincho", "pingfang"]
        );
        assert_eq!(
            names(&order_fonts(&all, Lang::Chinese, Style::Serif)),
            ["pingfang", "hiragino-sans", "hiragino-mincho"]
        );
    }

    #[test]
    fn missing_paths_are_not_games() {
        assert!(find_game(Path::new("/no/such/game")).is_err());
        let dir = std::env::temp_dir().join(format!("bsxx-mobile-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("x.iso"), b"not an image").unwrap();
        assert!(find_game(&dir).is_err());
        std::fs::write(dir.join("BSXX.DAT"), b"").unwrap();
        assert_eq!(find_game(&dir).unwrap().path, dir);
        assert!(find_game(&dir).unwrap().overlays.is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_patch_next_to_an_image_is_laid_over_it() {
        use bsxx_format::iso::build::{image, Item};
        let dir = std::env::temp_dir().join(format!("bsxx-mobile-overlay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("savedata")).unwrap();
        std::fs::create_dir_all(dir.join("CHS")).unwrap();
        let data = image(&[Item::File("BSXX.DAT", b"original")], true, 1 << 20);
        std::fs::write(dir.join("Game.iso"), &data).unwrap();
        std::fs::write(dir.join("savedata/bsxx.dat"), b"not a patch").unwrap();
        // A patch copied into the game folder: the folder holds both the
        // image and a loose bsxx.dat, and the image is still the game.
        std::fs::write(dir.join("bsxx.dat"), b"patched").unwrap();
        let found = find_game(&dir).unwrap();
        assert_eq!(found.path, dir.join("Game.iso"));
        assert_eq!(found.overlays, [dir.clone()]);
        // A patch unpacked into a folder of its own wins over loose files.
        std::fs::write(dir.join("CHS/bsxx.dat"), b"chs").unwrap();
        let found = find_game(&dir.join("Game.iso")).unwrap();
        assert_eq!(found.overlays, [dir.join("CHS"), dir.clone()]);
        let files = bsxx_format::game::GameFiles::open(&found.path)
            .unwrap()
            .with_overlays(found.overlays);
        assert_eq!(files.read("bsxx.dat").unwrap(), b"chs");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn commands_match_the_app() {
        assert_eq!(command_of(1), Some(HostCommand::Auto));
        assert_eq!(command_of(7), Some(HostCommand::Load));
        assert_eq!(command_of(8), None);
    }
}
