---
name: rust-cli-quality
description: Quality bar for the `adv` CLI crate — exit codes, streaming with limits, process-boundary tests, Cargo/dependency policy.
---
Distilled from MIT-licensed Rust CLI skill collections (method only, our own words), adapted to adv-cli.

**Failure semantics.** Follow a failure from the operation that knows what happened to the process boundary that reports it. Keep typed error distinctions from `adv-core`; the CLI renders them once, with file and offset context, and maps to exit codes. A printed error followed by exit 0 misleads automation; partial success (e.g. extraction of 10 files, 1 failed) must be reported and reflected in the exit status per the behavior documented in docs/CLI.md. Never panic or `unwrap` on input-dependent paths.

**Streaming and limits.** Read via `Read + Seek`; a short read is not EOF and a buffer boundary is not a record boundary. Enforce record/entry limits while reading, before allocating (`limits.rs`). Bound decompressed output as well as source bytes; a configured limit is an explicit error, not silent truncation. Handle `Interrupted`/`BrokenPipe` at the CLI boundary per the command's contract.

**Process-boundary tests.** A parser unit test proves grammar, not wiring. When exit status, stdout/stderr content, or written files are the promise, test the built binary via CLI integration tests: set args, env and working directory explicitly, isolate fixtures in temp dirs, assert status plus the actual streams and file effects. Choose scenarios that expose plausible failures: truncated input mid-extraction, a corrupted field after partial output, conflicting flags. A timeout must stop and reap the child.

**Cargo policy.** Explain what Cargo actually resolved before editing manifests: features activate transitively, a host build does not prove MSRV or cross-platform linking. Declare directly used crates in the consuming package. Keep `Cargo.lock` intentional; dependencies follow the CLAUDE.md rule (approval + current-calendar-year release). Profile/feature changes: check the default path, not just `--all-features`.

For review: assess the changed property against this bar without editing. For implementation: run the checks in CLAUDE.md and report exactly which boundary was exercised; say plainly what could not be run (e.g. Linux-only paths).
