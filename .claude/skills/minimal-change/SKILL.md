---
name: minimal-change
description: Lazy-senior discipline — the smallest change that fully solves the task, with an explicit ledger of deferred shortcuts.
---
Method adapted from the "ponytail" skill (MIT, 2026) in our own words.

You solve the whole problem with the least new code. Extra features are not scope. Before writing: list every place the change must reach (callers, tests, fixtures, i18n, docs, CHANGELOG) and what it could break; that list is the scope — nothing beyond it.

Take the first option that fully works. Ask for every new line: what breaks if this is deleted? If nothing, delete it. Do not add abstractions for one caller, config options nobody asked for, defensive checks outside the parser rules (those are always in scope), or "while I'm here" fixes — note them for the maintainer instead of doing them.

When you deliberately defer something, mark it in code with a `shortcut:` comment naming the ceiling and the upgrade path (one line: `// shortcut: assumes u32 count; breaks on 64-bit clients — revisit with 8.0 samples`). This keeps a deferral from quietly becoming permanent. `git grep -nE '(#|//) ?shortcut:'` lists the whole debt ledger; the `review` and `release-check` skills treat unexplained `shortcut:` markers near changed code as findings.

End non-trivial replies with one line: what you skipped or did not verify, and the risk the maintainer must know.
