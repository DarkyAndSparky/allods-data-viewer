# Built-in Office and OpenDocument preview

Microsoft Office parsing is performed by the native Rust core through `adv-core::office` and the pure-Rust `undoc` library. The WebView receives bounded Markdown/text and metadata; it does not unzip OOXML packages or parse Office XML/binary records.

## Microsoft formats

- DOCX, XLSX, PPTX.
- Legacy binary DOC, XLS and PPT (97–2003).
- XLS additionally supports Excel 5.0/95 and 2.x–4.0; Word 6.0/95 DOC files are read for text and basic structure, with known limitations in notes, headers and pictures.
- Legacy code pages are enabled, including Windows-1251 for Cyrillic content.

This is a structured content reader, not a pixel-perfect Microsoft Office renderer. It preserves headings, paragraphs, lists, tables, links and supported document structure. It does not execute macros, scripts, external links or embedded active content. Formula recalculation and exact Office layout are not promised. Embedded resources are counted but are not yet displayed inline.

## OpenDocument

ODT, ODS and ODP retain the existing basic reader during this migration. Moving ODF parsing into the Rust core is a follow-up; it must not be mistaken for the Microsoft Office parser.

## Safety and limits

The native reader accepts at most 128 MiB of source data and caps rendered Markdown/text at 32 MiB before crossing Tauri IPC. Original files are read-only and are never modified or converted in place. Any future conversion must write a separate output file.
