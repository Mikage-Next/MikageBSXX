# 0002: The runtime has no window and no wall clock

Status: Accepted. Decided: 2026-12-12.

## Context

Our runs are compared with the original call by call ([0003](0003-compare-by-trace.md)). That only works if the same script and the same input give the same run every time, and if a run needs no screen or sound device.

## Decision

- `bsxx-vm` runs arithmetic, jumps and calls, and hands every engine opcode back to its caller. It has no clock and no random numbers.
- `bsxx-runtime` carries those opcodes out. Its clock is a counter that moves by a fixed step per frame, and its random numbers come from a seed. It takes input and gives back a picture, mixed sound and events.
- `bsxx-player` adds the window, the devices and real time. `bsxx-tool` drives the same runtime without a window. Neither has game logic of its own.

## Consequences

- Tests run small scripts through the whole runtime in CI, and `bsxx-tool snap` plays a real game without a window and writes the screen as a PNG.
- The desktop player and the phone apps share one runtime.
- Frame counts can't be compared with the original, which runs on the wall clock with no fixed step.
- Two places still read the system clock. The date stamped on a save can be fixed with an option; `os.time` and `os.date` in a game's Lua scripts can't, so a run that depends on them is not repeatable.
