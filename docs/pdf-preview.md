# PDF preview

PDF files open in the main Viewer using the locally bundled PDF.js library. The source file is read through the desktop media command; no external PDF application or server is required.

## Controls

- **Previous / Next** moves one page.
- **Page number** jumps directly to a page; values are clamped to the document range.
- **Zoom − / +** changes scale in 0.1 steps, from 0.5× to 3×.
- **Find** searches extracted text across pages, starting at the current page and wrapping around; it jumps to the next page containing the search phrase.

The preview renders one page at a time to a canvas. It is a reader, not an editor: it does not save changes, annotate, fill forms, perform OCR or export pages.

## Limits

The PDF is loaded through the same bounded desktop media IPC used by standalone media. The current limit is 256 MiB per file. Search extracts page text when first used and keeps it in memory for the lifetime of the preview; very large documents can therefore use substantial memory. Scanned pages without a text layer are not searchable.

The original PDF is read-only and is never modified. The PDF.js worker is bundled with the application and runs locally.


The viewer caps the in-memory text-search index at 16 MiB and refuses a page whose requested zoom would allocate more than 32 million canvas pixels. Page numbers are normalized to whole integers.
