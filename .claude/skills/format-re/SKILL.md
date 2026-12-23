---
name: format-re
description: Triage-first reverse engineering of an unknown Allods Online file format, building toward a docs/formats note.
---
Method adapted from published reverse-engineering practice (method only, our own words).

Triage before tools: identify the container by magic bytes, size, entropy and structure before guessing. Work headless: the agent never receives game files — ask the maintainer for a hex dump of the relevant bytes (first 64–256 bytes, then targeted slices around a suspected table). Back every claim with an offset: "count at 0x08, entries start 0x0C" not "there is a table somewhere".

Loop: hypothesis → predict what bytes it implies → check against the dump → refine. Prefer boring layouts (u32 count + array of fixed-size records) over clever ones until proven otherwise. Compare several dumps of the same format to find invariants vs. variable fields; use diffs between file versions to locate where a layout changed.

Name a field only when sample comparison or a spec establishes it; report the rest raw with offsets, labeled observed / inferred / unknown. Check every claimed field boundary against all samples, not one: a field that ends at its NUL terminator in every example can still be shorter than assumed. List stored byte ranges as extractable entries when they are useful to hash, compare or extract; call a range encrypted only when the format declares it — bytes that merely look opaque keep a neutral name and a limitation note.

Anchor on known values: strings, texture sizes, color tuples, timestamps, counts that match visible content. Check endianness and compression explicitly (FSB4/CELT-style headers may nest). When a field is unexplained, mark it `unknown` — never invent a meaning; see the `format-note` skill for writing the result up with per-claim status.

Cross-check against existing study material the project already has (docs/reference/tools-study.md, docs/REFERENCES.md, notes on AO SOFT sources) before starting from scratch. No live game, no network capture of the client, no unpacking of third-party binaries beyond formats documented for interoperability.
