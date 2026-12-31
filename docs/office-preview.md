# Microsoft Office and OpenDocument preview

## Microsoft Office

The main Viewer sends Microsoft Office files to the native Rust core. The WebView does not unzip packages or parse Office XML/binary records.

Enabled formats:

- Word: legacy binary `.doc` and OOXML `.docx`.
- Excel: legacy binary `.xls` and OOXML `.xlsx`.
- PowerPoint: legacy binary `.ppt` and OOXML `.pptx`.

The parser uses the pure-Rust `undoc` crate. The preview shows the parser's Markdown/text representation, title and author when present, section count, and the number of embedded resources detected. It is a structured text preview, not a pixel-perfect Office renderer. Formula recalculation, exact pagination/layout, macro execution, external-link execution and inline rendering of embedded resources are not provided.

**Compatibility status:** all six formats are enabled in the build, but the current in-repository tests verify format registration, unknown-input handling and size limits. They do not yet establish compatibility with a representative corpus of real 2010-era client documents. In particular, legacy DOC/XLS/PPT files must be validated against real samples before claiming broad compatibility. Unsupported or malformed input should return a preview error; it must not modify the source file.

## OpenDocument

ODT, ODS and ODP retain the previous basic WebView reader. It extracts simple text and tables from the document package. This path has not yet been migrated to Rust and does not provide complete layout or embedded-object rendering.

## Safety limits and source preservation

- Maximum source size: 128 MiB for Microsoft Office parsing.
- Maximum rendered Markdown/text: 32 MiB per representation before returning through Tauri IPC.
- Original documents are read-only and are never overwritten.
- Any future conversion/export must create a separate output file chosen by the user; it must not replace or rewrite the original.
- Macros, scripts and external content are not executed.


The structured Markdown returned by the Rust parser is rendered into safe DOM elements (headings, paragraphs, lists, tables and code blocks; source text is never inserted as HTML). To avoid creating an unbounded DOM tree, the web preview renders at most the first 8 MiB of Markdown text and shows a truncation notice when the parser output is larger.
