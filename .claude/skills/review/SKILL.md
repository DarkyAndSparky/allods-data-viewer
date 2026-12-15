---
name: review
description: Read-only focused code review of staged and unstaged changes.
---
Inspect the diff, callers and tests. Read the code the diff touches, not only the changed lines; when a signature or behavior changes, check every caller. Order findings: correct, safe (bounds, traversal, bombs), holds under load, tested, fast, lean — every added line must earn its keep. Flag `shortcut:` markers near changed code that lack a ceiling and upgrade path. Check bounds and overflow, allocation limits, decompression caps, path traversal, panics, error context, license and asset leaks, docs/formats consistency, test coverage of failure paths, i18n completeness (every new user-visible string exists in both ru and en via `web/src/i18n.ts`), and compatibility with docs/SUPPORTED-VERSIONS.md. Report only actionable findings ordered by severity with location, scenario, impact and fix. State scope and limits.
