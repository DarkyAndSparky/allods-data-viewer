# Rust-first processing boundary

## Decision

The WebView is the presentation and interaction layer. Rust owns file access, format detection,
parsing, decoding, indexing, conversion, validation and other data-heavy work.

Tauri IPC is a typed command/event boundary, not a place to move large unbounded buffers or
duplicate parsing logic.

## Rules

- New format parsers and binary/data transformations belong in `adv-core` or `adv-session`.
- `adv-session` enforces virtual-path access and read limits; commands must not bypass it with
  arbitrary filesystem paths.
- Long-running work uses Tauri's blocking worker pool and reports progress/cancellation where
  appropriate.
- IPC responses are bounded. Large binary resources use separate binary commands or bounded
  windows rather than JSON byte arrays.
- Web code owns layout, controls, navigation, accessibility and visualization of Rust-produced
  models. It must not re-implement format parsing.
- Original input files are read-only. Conversion/export always creates a separate destination.

## Migration status

The native Rust Office path uses `undoc` for DOC/DOCX, XLS/XLSX and PPT/PPTX. The existing ODF
reader remains a temporary WebView-side exception and must be migrated separately. PDF.js remains
a specialized PDF rendering engine; media playback uses native WebView codecs while Rust owns
session access and file-size policy.

This is an incremental migration, not a wholesale rewrite: existing command contracts and
viewers remain in place while each processing path moves behind the Rust boundary and gains tests.
