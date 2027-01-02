# 0007: Use the original save format

Status: Accepted. Decided: 2026-12-13.

## Context

The owner asked whether saves of the original could be supported. The files turned out to be plain binary, with no encryption or compression, and tied to a script by a hash. A format of our own would have been simpler, but progress could then not move between the two engines.

## Decision

The player has no save format of its own. It reads and writes the original's `common.dat` and slot files. Fields we don't understand are kept as they were read and written back.

New files are written in the layout of the game's own engine. The script version decides it, and for script 3.3 whether the game ships a Lua `boot` script. See [saves.md](../saves.md#how-the-layout-is-chosen).

## Consequences

- Saves are meant to work in both directions, original to ours and back.
- A save belongs to one version of the script. If the script's code changes, its saves no longer load, as in the original.
- The runtime's state has to fit into the original's fields. State the original doesn't save has nowhere to go.
- A change to the save code has to be checked per generation; a file that loads in our player may still not load in the original.
- Versions up to 0.2.0 wrote new files of every 3.x game in the 2022 layout, which the older engines don't load. Such files are converted when they are loaded and saved again.
- Checked in the original under Wine, in both directions: 黒の教室, 恥辱の制服, 放課後3, 支配の教壇 and 支配の教壇II.

## Open

- Saves of the 2012 engine follow its program only; no original file has been seen.
- For script 3.2 and later the extra window has another form in a slot, which is not written. No game at hand uses it.
