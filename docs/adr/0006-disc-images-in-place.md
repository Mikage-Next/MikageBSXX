# 0006: Read disc images in place

Status: Accepted. Decided: 2026-12-13.

## Context

Some games come as a disc image. The owner's requirement was that players should not have to unpack it.

## Decision

A game path can be a folder or an image. `GameFiles` in `bsxx-format` hides the difference, so archives and everything above them read from either. File data is read from the image when it is needed; nothing is unpacked to disk.

The reader is our own code. It covers ISO 9660, Joliet, UDF and images of raw sectors.

## Consequences

- New code has to open game files through `GameFiles`. Using a path directly works for folders and fails for images.
- Long file names may exist only in one of the disc's file trees, so the order matters: Joliet, then UDF, then plain ISO 9660. See [formats.md](../formats.md).
- An image can't be written to, so saves need a place outside it ([0008](0008-saves-in-the-game-folder.md)).
- A disc has no `bsxx.ini`, which the launcher writes on install, so its defaults have to come from elsewhere.
- Why we wrote a reader instead of using a library was not recorded.
