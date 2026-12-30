# 0004: Report what is missing, keep guesses in one place

Status: Accepted. Decided: 2026-12-12 (reporting), 2026-12-15 (one page for guesses).

## Context

A missing command that is quietly skipped looks the same as one that works, and the fault shows up much later. A guess in the code looks the same as something read from the program. Guesses used to be marked where they stood, in the docs and in code comments, which left no single list to work through.

## Decision

- An error in the VM, such as an unknown opcode, stops the run.
- A command, picture or option the runtime can't handle is reported once with its details and counted; the run goes on. It is never treated as done.
- Anything not confirmed in the original goes in [guesses.md](../guesses.md) with the reason it is open, and nowhere else. Other pages link there.

## Consequences

- The reports of a run are the to-do list for a new game.
- Settling a guess means removing its row and updating the page it belongs to.
- The player does not show these reports, so someone playing sees only the effect. `bsxx-tool` prints them.
