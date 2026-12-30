# 0008: Keep saves in the game's folder

Status: Accepted. Decided: 2026-12-15.

## Context

The original's launcher usually points the game at a folder under `%LOCALAPPDATA%\BISHOP`. Without that setting the game writes `save` in its own folder. Our player first used a folder in the user's data directory. The owner asked for saves to stay with the game and never go to the user's own folders.

## Decision

Saves go to the `save` folder next to `bsxx.dat`. One that exists is reused, whatever its letter case; it is created only when missing. For a disc image the folder is made next to the image, or in a folder with the image's name when another game's saves are already there. The rules are in [player.md](../player.md#saves).

## Consequences

- Copying a game folder to another computer or a phone takes the saves along.
- Saves the original keeps under `%LOCALAPPDATA%` are not found; they have to be copied into the `save` folder.
- In a read-only folder saving is off, and the player says so at start.
- On Android 11 and later the app needs access to all files, since the games and their saves are in shared storage.
