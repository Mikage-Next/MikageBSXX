# What the Mikage fork adds

This is a fork of [bsxx-rs](https://github.com/itsCheney/bsxx-rs) (branch
`mikage`). Upstream's files stay as they are, so upstream can be merged
again; what the fork adds sits beside them. Mikage's code is
GPL-3.0-or-later, like bsxx-rs.

## bsxx-mobile

`crates/bsxx-mobile` is a C interface that lets the Mikage iOS app run a
game: it opens a game folder or a package disc image (`.iso`, `.img`,
`.mdf`; a folder holding such an image opens the image), steps it once per
display frame, hands back the screen as RGBA bytes and the sound as a
queue the app's audio thread pulls at 48 kHz. The header is
`platform/ios/include/bsxx_mobile.h`.

- `host.rs`: opening a game (fonts the app registers, ordered by the text's
  language and the named face's style; the save folder, into which the
  original's `save` folder is copied the first time), the step, the
  picture, input and the button bar.
- `lib.rs`: the C functions around it. No call unwinds into the app.
- The player's `font.rs`, `saves.rs` and `audio.rs` are compiled in as
  they are (`#[path]`), so the crate needs no window or sound device.
- `crates/bsxx-runtime/src/session/mikage.rs` (and one `mod` line in
  `session.rs`): the app's button bar commands (auto, skip, quick save and
  load, backlog, save and load screens) with the gates of the game menu's
  buttons.

- `crates/bsxx-format/src/game.rs`: overlay folders on `GameFiles`
  (`with_overlays`, marked `Mikage` in the file). A disc image kept in a
  folder is played with that folder laid over it, so a translation patch's
  loose files (`bsxx.dat`, `bsxx.cfg`, a `.bsa`) replace the image's
  without changing the image. A subfolder holding `bsxx.dat` (a patch
  unpacked into a folder of its own) comes first; `savedata` and `save`
  are never overlays.

Build for the app:

    cargo build -p bsxx-mobile --release --target aarch64-apple-ios

## Headless runner

`bsxx-mobile-run` drives the same host code without a window, with clicks
at a fixed interval and button bar commands at given frames, and writes the
last picture as a PNG:

    cargo run --release -p bsxx-mobile --bin bsxx-mobile-run -- GAME \
        --font /path/to/font.ttf --frames 1200 --click-every 30 --out shot.png

## Workflows

Upstream's GitHub workflows (tests, desktop and phone releases) are left
out on this branch; the Mikage app builds the framework itself.
- `third_party/lua-src`: lua-src 551.1.1 with only Lua 5.2, patched in through
  `[patch.crates-io]`. Its `os.execute` fails on iOS, which has no `system()`
  (stock Lua 5.2 does not compile for iOS). Drop it once lua-src handles iOS
  for 5.2.
