# 0003: Compare with the original by trace first

Status: Accepted. Decided: 2026-12-12.

## Context

Behaviour can be checked against the original by comparing screenshots or by comparing what the engine is asked to do. BSXX scripts are byte code with labels and jumps, so most mistakes show up as a different call or a different branch. A trace shows the first one exactly, and comparing two traces is cheap.

## Decision

The main check is a trace: the engine calls with their arguments, the messages and the labels reached, in order. A probe records it from the original program under Wine, `bsxx-tool` records ours in the same format, and `bsxx-tool diff` finds where they part. See [trace.md](../trace.md).

Screenshots are for what a trace can't show: layer positions, blending, transitions and text.

## Consequences

- The probe needs addresses for each build. They are kept in the tables under [builds/](../builds/snskdl-2023.md).
- A protected program can't be traced this way. We don't unpack it; 館 is checked through other builds of the engine.
- Agreeing traces say nothing about how the picture looks.
- Coverage is small so far: two runs, 696 calls of 侵蝕 and 143 of 放課後3, both from the title to early in the game.
