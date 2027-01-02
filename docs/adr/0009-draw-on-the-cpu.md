# 0009: Draw on the CPU, use the GPU to present

Status: Accepted. Decided: 2026-12-13 (drawing), 2026-12-16 (presenting).

## Context

The original draws in memory and copies the finished picture to its window. Its blending has its own integer rounding, and many transitions have their own pixel code. The runtime also has to draw without a window ([0002](0002-headless-deterministic-runtime.md)).

The player first copied the picture to the window in software. That can't wait for the display, and the owner asked for v-sync with at most 60 frames per second.

## Decision

`bsxx-runtime` draws every layer, transition and window on the CPU, at the game's own size, with the original's arithmetic. The player uploads the finished picture as one texture; `wgpu` scales it and shows it with v-sync. Without a usable GPU the player falls back to software output.

No comparison with drawing on the GPU was recorded.

## Consequences

- `bsxx-tool snap`, the tests and the player get the same picture from the same code, on any machine.
- An effect is ported once, and there are no shaders to keep in step with it.
- The cost of a frame grows with the game's resolution and its layers, and it falls on the CPU. This has not been measured on phones.
- Scaling to the window belongs to the player, not to the engine part.
