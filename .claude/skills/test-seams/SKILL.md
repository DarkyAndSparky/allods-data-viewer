---
name: test-seams
description: Choose test seams — the public boundaries where tests observe behavior — before writing tests for a feature or fix.
---
Method adapted from Matt Pocock's TDD skill (MIT, 2026) in our own words.

A seam is a public boundary where behavior is observable without reaching inside: for this repo the agreed seams are the `adv-core` public API, the `adv` CLI process boundary (args, stdout/stderr, exit code, written files), and the web UI against the mock backend. Tests live at seams, never against internals — internal restructuring must not break them.

Before writing any test for non-trivial work, name the seams under test and confirm them with the maintainer in one line each: what this seam catches, what it misses. Do not write tests at unconfirmed seams. Prefer the highest existing seam that observes the behavior; a new seam needs a reason the existing ones cannot see the defect.

A good test reads like a specification of a capability ("extract rejects a truncated FSB4 with an offset-annotated error"), not like a walkthrough of the implementation. Fixture values must distinguish correct behavior from a plausible defect; derive expectations independently of the code under test. A roundtrip alone can miss a defect shared by encoder and decoder — see `rust-cli-quality` for the process-boundary bar and `implement` for the synthetic/truncated/corrupted triple.

When refactoring, tests passing unchanged is the point. When they must be edited, the seam was wrong or the behavior changed — say which.
