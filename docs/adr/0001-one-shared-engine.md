# 0001: One shared engine, no per-game modules

Status: Accepted. Decided: 2026-12-13.

## Context

[silky-rs](https://github.com/itsCheney/silky-rs), the model for this project, has a shared engine and a module per game. BSXX might have needed the same: its screens (title, map, config and so on) are native code in each game's program, and scripts only call them by name.

Comparing the named-command tables of ten programs showed that the games add no commands of their own. The tables differ between generations of the engine, not between games. The screens are classes of the engine, and each game sets them up through `bsxx.cfg` and layout files. See [engine.md](../engine.md).

## Decision

Port each engine screen and command once, in shared code. Positions, picture names and variables come from the game's files, never from constants in the code.

Differences between generations are told from the game's data: the script version, the keys in `bsxx.cfg` and whether it ships Lua scripts. The player does not look at the game's program.

## Consequences

- A fix for one game usually fixes others, and can also break them.
- A new game of a known generation should need little or no code.
- A few checks on the script version are in shared code, for example for map buttons and the museum.
- The script version alone cannot tell every generation apart: 3.3 is used by the engine of 2020 and by those from 2022 on. There the Lua `boot` script decides ([0007](0007-original-save-format.md)).
- If a later game does add its own commands or screens, this decision has to be looked at again.
