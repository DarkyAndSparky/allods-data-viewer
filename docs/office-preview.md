# Built-in office preview

Offline reader for ZIP-based Office and OpenDocument files. It uses the existing session file API, so files in opened folders and supported archive entries share the same access path. No Office installation, server, or network access is required.

## Supported
- DOCX: paragraphs and basic tables.
- XLSX: sheet switching, cached cell values, shared strings, bounded grid (1,000 rows × 80 cells).
- PPTX: slide text, previous/next navigation, fullscreen.
- ODT: text paragraphs.
- ODS: basic tables.
- ODP: presentation page text.
- DOC/XLS/PPT: detected, but not parsed; convert to a modern format.

This is a safe content reader, not a pixel-perfect Office renderer. Charts, formulas recalculation, complex layout, images, embedded objects, and some ODF features are not rendered. Formula cells show cached values only.

## Limits and safety
Source archive max 256 MiB; expanded entry max 128 MiB; total expanded size max 256 MiB; max 4,096 entries. Encrypted archives and compression methods other than ZIP Store/Deflate are rejected. XML values are displayed as text; macros, external links, scripts, and active content are not executed. Deflate requires WebView DecompressionStream support.
