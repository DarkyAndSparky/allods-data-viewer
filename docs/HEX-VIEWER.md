# Hex Viewer / Binary Workbench

The Hex Viewer is a **read-only** inspector for decoded resource bytes. A compact `HEX` mode
button is available in the main preview workspace for every selected resource. Activating it
replaces the current image/model/text/media preview with a full-size Binary Workbench in the
central viewer area; it is not a compressed disclosure panel below the preview. Activating the
button again returns to the normal preview. Generic resources classified as binary open directly
in HEX mode by default. The file information and export panel remain available beside the main
workspace, and the mode button stays visible even when the information panel is hidden.

Switching away from a model or video preview disposes its WebGL renderer or media player. Returning
to the normal preview recreates that viewer so hidden GPU/decode loops do not continue running.
The Binary Workbench is intended for manual format research; it is not a replacement for the
format-specific parsers in `adv-core`.

## Large-file behavior

A generic, unrecognised resource larger than 8 MiB is routed to the Binary Workbench rather than
being passed to the normal full-resource preview pipeline. For a loose filesystem file, the
preview reads at most a 64 KiB header sample. The Hex Viewer then requests only the page currently
visible in the UI. A 20 MiB loose binary therefore does not need to be copied into a single
Rust `Vec` or transferred to the WebView just to open it.

This threshold applies only to resources whose type remains unknown after checking the name and
bounded header. Recognised game formats (for example `.(Geometry).bin`, `.(Texture).bin`, audio,
video, and known database formats) continue through their existing format-specific preview paths.
Those existing parsers are not made streaming by the Hex Workbench change: a tagged model preview
may still decode the model resource as a whole because the 3D parser needs its geometry. An untagged
large `.bin` that might be geometry but cannot be identified from its header is intentionally shown
as binary; a future explicit “deep parse” command can offer a memory-bounded, user-confirmed attempt
to parse such resources.

### Loose files versus archive entries

For loose filesystem files, `read_binary_window` seeks to the requested offset and reads only the
requested range. The UI never requests more than 64 KiB per call and defaults to 4 KiB pages.

The current archive abstraction exposes decoded entries as `Vec<u8>`, not as random-access
streams. Consequently, opening a page from a compressed archive entry decodes the whole entry
once, within the 64 MiB limit. The session keeps one decoded-entry cache for one archive resource
up to 64 MiB. Navigation and search reuse that decoded buffer instead of decompressing it for every
page. Unknown PAK entries are routed through this bounded path even when their directory metadata
looks small: some legacy PAKs store an inner zlib stream but report the packed size in the entry
directory, so the declared size can understate the final decoded payload. Entries larger than
64 MiB are rejected by the current Hex Workbench archive path; extract the resource to a regular
file to inspect larger resources. This is a deliberate memory-safety boundary, not a streaming
implementation. True streaming/random-access decompression for ZIP/7z/TAR variants is separate
work. Archive binary search uses the same 64 MiB decoded-entry cap.

## Hex paging and navigation

- Default page size: 4 KiB.
- Available page sizes: 4 KiB, 16 KiB, and 64 KiB.
- The toolbar shows the current page and total page count.
- Users can go to the first, previous, next, or last page, enter a page number, or jump to a
decimal/hexadecimal byte offset (`0x...`). An arbitrary offset is aligned to its containing page
and the target byte is selected, so numbered pages never overlap.
- Each row displays 16 bytes, an absolute offset, and an ASCII column.
- Selecting a byte updates the Data Inspector.
- The Data Inspector shows unsigned/signed 8/16/32/64-bit integers and 32/64-bit floating-point
  interpretations in little-endian or big-endian order.

The UI only keeps the current page's bytes in memory and virtualizes its visible rows. Even a
64 KiB page does not create 65,536 byte buttons at once. The DOM contains only visible rows plus a
small overscan window; the scroll spacer represents the rest of the page.

## Binary search

Search is performed in the Rust session layer, not by downloading the whole resource into the
WebView.

- **HEX mode** accepts exact byte sequences such as `DE AD BE EF` or compact `DEADBEEF`.
- `??` matches any one byte, e.g. `DE AD ?? EF`.
- Text modes search literal encoded bytes using **ASCII**, **UTF-8**, **UTF-16LE**, or
  **UTF-16BE**. ASCII mode rejects characters outside the 7-bit ASCII range.
- Patterns are limited to 256 bytes.
- The UI displays up to 100 matches per result batch and lets the user continue searching. It
  retains at most 2,000 result buttons per query to keep the result panel bounded; refine the
  pattern to search for a narrower signature after reaching that limit. A continuation request
  starts at the first unexamined candidate offset; it can return zero hits while still making
  progress toward end-of-file.
- A backend call scans at most 8 MiB of candidate offsets, even when it finds no match, with a
  separate 32 MiB byte-comparison budget. Long patterns proportionally reduce the candidate-offset
  budget so a 256-byte signature cannot trigger billions of byte comparisons in one IPC call.
  “More results” remains enabled when a scan page has no hits but has not reached end-of-file; this
  prevents a rare signature near the end of a large file from forcing one long, uninterruptible
  request.
- Loose files are read in 64 KiB chunks with overlap so matches crossing chunk boundaries are not
  missed. Overlapping matches are preserved.
- Search result offsets are absolute; selecting a result navigates to the page containing it.
- Archive entries are searched after decoding into the session cache, subject to the 64 MiB cap.

Search is currently forward-only. Changing the pattern starts from offset zero; “More results”
continues from the next candidate offset returned by the backend. The user can change the encoding
or pattern and press Search to start a new search. Pattern length is measured after encoding, so a
UTF-16 pattern consumes twice as many bytes as its UTF-16 code units.

## Basic structure analysis

The Structure panel is lazy: it reads only the first 64 KiB when expanded. It currently provides
heuristics, not a full parser:

- Recognition of a small set of common signatures (PNG, JPEG, GIF, DDS, ZIP, 7z, GZIP, XZ, Ogg,
  RIFF, FSB5, executable headers, SQLite, FEV1, UTF BOMs, and zlib header patterns).
- Shannon entropy of the sample, printable-byte percentage, and zero-byte percentage.
- Common byte values (a small frequency summary).
- Printable ASCII and basic UTF-16LE/UTF-16BE strings of at least four characters, with offsets.
- Known embedded signatures found inside the sample.
- The first sixteen 32-bit words shown as hexadecimal, LE, BE, and ASCII interpretations.

These hints can help distinguish likely text, compressed/encrypted-looking data, media files, and
some known containers. They do **not** prove that a resource uses a given format, detect all
sections, reconstruct an Allods-specific object layout, or validate file integrity. Entropy is
calculated only over the first 64 KiB sample and may not represent the whole file.

## Limits and safety

- A single window response is capped at 64 KiB in the Rust session layer.
- A search pattern is capped at 256 bytes after text encoding.
- The UI retains at most 2,000 match entries for one query.
- One search call examines at most 8 MiB of candidate start positions, additionally limited to a
  32 MiB byte-comparison budget for long patterns, and returns at most 500 matches; the UI requests
  100 at a time. The displayed progress is candidate positions examined, not a count of physical
  disk bytes read.
- Structure analysis reads at most 64 KiB.
- Generic unrecognised resources over 8 MiB bypass the full preview read path.
- Archive binary search and paging refuse decoded entries above 64 MiB.
- Archive paging may decode a whole entry because the current archive abstraction is
  vector-based; the one-entry cache is capped at 64 MiB.
- No source file or archive is modified.

## Automated test coverage

The change adds frontend tests for offset and pattern parsing, all supported text encodings,
LE/BE value interpretation, bounded page requests for a 20 MiB file, page-number navigation,
page-size changes, virtualized rows, search continuation across backend result pages (including a
page with no hits), and lazy structure sampling. Rust session tests cover bounded windows, 20 MiB
archive-entry paging through one cached decode, long-pattern search budgeting, end-of-file behavior,
decoded archive windows, memory limits, matches across 64 KiB chunk
boundaries, wildcard matching, overlapping hits, bounded scan continuation, and routing a 20 MiB
unknown loose file to the Binary Workbench. ZIP core tests cover caller output limits and the cap on
inner-zlib inflation.

The HEX preview-mode integration tests also verify that generic binary resources enter the
full-size work area by default and that text previews can switch into HEX and back. The presence of
these tests does not mean they have been executed in every build environment. The full Vitest/Vite
and Cargo test suites must run in CI with the repository's supported Node and Rust toolchains before
the feature is considered release-verified.

## Compare integration

The existing Binary Diff integration compares only the first 4 KiB of the two selected resources.
It is not a complete-file diff and must not be presented as one.

## Explicitly out of scope

This feature does not edit bytes, import modified data, patch archives, rebuild PAK files, or write
hex overlays based on parser metadata. These require a separate design for write-safety, format
preservation, validation, and atomic replacement.

## Preview-mode layout

- The `HEX` control is a small mode switch above the central preview, not a disclosure panel.
- HEX mode occupies the same central content area as image, model, and video previews. The Hex
  toolbar, paged dump, and inspector are arranged vertically; the dump receives the remaining
  available height rather than being capped to a fraction of the window.
- Search and Structure are collapsible secondary sections. When expanded, each is internally
  scrollable and height-limited so the byte dump remains usable.
- Generic binary resources open in HEX mode immediately. Other resource types retain their normal
  preview until the user activates `HEX`; the same button returns to the native preview.
- The mode switch is in the central workspace rather than the information sidebar, so it remains
  available when the sidebar is collapsed or the application enters Focus/Zen mode.

## Where the analysis runs

Since 0.1.134 the Analysis tab shows the result of `adv_core::hexlab::analyze` (the same code as `adv hex` in the CLI), requested through the Tauri command `hex_analysis`. The interface does not analyse bytes itself.

## Rules for HEX work

- The interface never computes what `adv-core::hexlab` computes: a new analysis is written in Rust first, with a CLI command, then shown in the interface through a Tauri command.
- Every new command is documented in [CLI.md](CLI.md) and listed in the console help.
- Tauri commands stay thin (arguments in, DTO out); the logic lives in `adv-core`/`adv-session`, where it has tests. `adv-desktop` cannot be built in the development sandbox, so each build says what was not compiled.
- Reads stay bounded: at most 64 KiB per request to the interface; whole-file work (sums, carve, compare, template over a large file) streams or works in bounded portions.
- The Binary Workbench is read-only in this release. It does not edit bytes, create overlays, import patches or rebuild archives. The original file and its containing archive are never modified. If editing is added later, it must use a separate output copy with explicit validation and atomic save; that is a separate feature and is not part of this viewer.

