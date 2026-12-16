// SPDX-License-Identifier: GPL-3.0-or-later
//! Mikage: the commands of a host's own button bar (the Mikage app's game
//! menu and quick actions). They do what the game menu's buttons do, with
//! the same gates, for games whose menu lacks the button or is hidden.

use super::*;

/// A command of the host's button bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostCommand {
    /// Turns auto mode on or off.
    Auto,
    /// Starts skip, or stops it while it runs.
    Skip,
    QuickSave,
    QuickLoad,
    /// Opens the backlog.
    Backlog,
    /// Opens the save screen.
    Save,
    /// Opens the load screen.
    Load,
}

impl Session {
    /// Whether the command would do something now: the gates of the game
    /// menu's buttons (no screen open; the engine at a message, a choice or
    /// the map; no scene replay for the save commands).
    pub fn host_can(&self, command: HostCommand) -> bool {
        if !self.screens.is_empty() || self.quit {
            return false;
        }
        let replay = self.replay.is_some();
        match command {
            HostCommand::Skip => {
                self.skip || (self.wait == Wait::Message && !self.ui_hidden && !self.auto)
            }
            HostCommand::Auto => self.auto || self.wait == Wait::Message,
            HostCommand::QuickSave | HostCommand::Save | HostCommand::Load => {
                self.menu_idle() && !replay
            }
            HostCommand::QuickLoad => self.menu_idle() && !replay && self.has_quick_save(),
            HostCommand::Backlog => self.menu_idle(),
        }
    }

    /// Runs the command. Returns whether it did something; a refused
    /// command changes nothing.
    pub fn host_command(&mut self, command: HostCommand) -> bool {
        if !self.host_can(command) {
            return false;
        }
        let done = match command {
            HostCommand::Skip => self.skip_button(),
            HostCommand::Auto => {
                self.auto = !self.auto;
                if self.auto {
                    if self.skip {
                        self.stop_skip();
                    }
                    self.set_auto_deadline();
                } else {
                    self.auto_deadline = None;
                }
                true
            }
            HostCommand::QuickSave => self.host_quick_save(),
            HostCommand::QuickLoad => match self.quick_load() {
                Ok(()) => true,
                Err(e) => {
                    self.report(format!("quick load: {e}"));
                    false
                }
            },
            HostCommand::Backlog => self.open_named("open backlog"),
            HostCommand::Save => self.open_named("open save"),
            HostCommand::Load => self.open_named("open load"),
        };
        if done && matches!(command, HostCommand::QuickSave | HostCommand::QuickLoad) {
            self.play_sys("done");
        }
        done
    }

    /// Whether auto mode is on.
    pub fn host_auto(&self) -> bool {
        self.auto
    }

    /// Whether skip runs (the toggled skip, or skip held by Ctrl).
    pub fn host_skip(&self) -> bool {
        self.skip
    }

    /// The quick save, with a thumbnail of the screen, as the game menu's
    /// button makes it.
    fn host_quick_save(&mut self) -> bool {
        if self.options.save_dir.is_none() {
            self.report("quick save: the save folder is not set");
            return false;
        }
        let size = crate::screens::saveload::thumbnail_size(
            self.game_cfg(),
            (self.config.width, self.config.height),
        );
        let scene = self.snapshot_final();
        let thumbnail = crate::screens::saveload::make_thumbnail(&scene, size);
        match self.quick_save(thumbnail) {
            Ok(()) => true,
            Err(e) => {
                self.report(format!("quick save: {e}"));
                false
            }
        }
    }
}
