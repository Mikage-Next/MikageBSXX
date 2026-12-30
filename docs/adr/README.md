# Architecture decisions

One page per decision: what was decided, why, and what follows from it. How the engine and the code work is in the other docs; these pages only say why the project is built this way.

| | Decision | Status |
| --- | --- | --- |
| [0001](0001-one-shared-engine.md) | One shared engine, no per-game modules | Accepted |
| [0002](0002-headless-deterministic-runtime.md) | The runtime has no window and no wall clock | Accepted |
| [0003](0003-compare-by-trace.md) | Compare with the original by trace first | Accepted |
| [0004](0004-report-gaps-list-guesses.md) | Report what is missing, keep guesses in one place | Accepted |
| [0005](0005-read-files-as-the-engine-does.md) | Read files as the engine reads them | Accepted |
| [0006](0006-disc-images-in-place.md) | Read disc images in place | Accepted |
| [0007](0007-original-save-format.md) | Use the original save format | Accepted |
| [0008](0008-saves-in-the-game-folder.md) | Keep saves in the game's folder | Accepted |
| [0009](0009-draw-on-the-cpu.md) | Draw on the CPU, use the GPU to present | Accepted |

These nine were written on 2026-12-30, after the fact, from the code, the docs, the commit log and the project's notes. "Decided" is the day the decision was made. Where nobody wrote a reason down, the page says so.

## Adding one

Write a page when a choice is hard to undo, or when someone would otherwise ask why it was made. Take the next number and use the same headings: Context, Decision, Consequences, and Open when something is unsettled.

Status is Draft, Accepted, or Superseded with a link to the page that replaces it. Don't rewrite an accepted decision; write a new page and mark the old one.
