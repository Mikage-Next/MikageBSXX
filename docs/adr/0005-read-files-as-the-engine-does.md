# 0005: Read files as the engine reads them

Status: Accepted. Decided: 2026-12-15.

## Context

Game files are not always tidy. A script can carry a table size that runs past the end of the file, a font size can be written `16.5` where a whole number is meant, and two games leave out a comma in a menu line. The original runs all of these. A strict reader refuses the file, or silently loses the text or the button.

## Decision

The original engine decides what is valid. If it reads a file, ours reads it too and gets the same result. A field the engine never looks at is no reason to refuse a file.

## Consequences

- When a file looks broken, the first step is to read how the engine parses it, not to add a special case for that game.
- The readers copy the engine's odd rules, such as taking only the integer a value starts with, and splitting menu lines at blanks as well as commas.
- `bsxx-tool check` passing means the engine's rules are met, not that the file is well formed.
