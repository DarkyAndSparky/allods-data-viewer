//! Native Microsoft Office document reader. Parsing stays in Rust; the WebView receives
//! bounded display text and metadata and never parses Office ZIP/XML/binary structures.

use undoc::{
    FormatType,
    render::{self, RenderOptions},
};

/// Maximum source size accepted by the in-app Office reader.
pub const MAX_OFFICE_INPUT_BYTES: usize = 128 * 1024 * 1024;
/// Maximum rendered text returned over the Tauri IPC boundary.
pub const MAX_OFFICE_OUTPUT_BYTES: usize = 32 * 1024 * 1024;

/// Content and metadata returned to the desktop shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfficePreview {
    /// Canonical extension without a leading dot (for example, `doc` or `xlsx`).
    pub format: String,
    /// Human-readable format name supplied by the parser.
    pub format_name: String,
    /// Document title, when present in its metadata.
    pub title: Option<String>,
    /// Document author, when present in its metadata.
    pub author: Option<String>,
    /// Number of parsed pages, sheets, slides, or document sections.
    pub sections: usize,
    /// Number of embedded resources detected in the source.
    pub resources: usize,
    /// Bounded Markdown representation of the document content.
    pub markdown: String,
    /// Bounded plain-text representation of the document content.
    pub text: String,
}

/// Parse a DOC, XLS, PPT, DOCX, XLSX or PPTX from bytes without modifying the source.
pub fn parse(bytes: &[u8]) -> Result<OfficePreview, undoc::Error> {
    if bytes.len() > MAX_OFFICE_INPUT_BYTES {
        return Err(undoc::Error::InvalidData(format!(
            "Office file is {} bytes; the in-app reader limit is {} bytes",
            bytes.len(),
            MAX_OFFICE_INPUT_BYTES
        )));
    }
    let format: FormatType = undoc::detect_format_from_bytes(bytes)?;
    let document = undoc::parse_bytes(bytes)?;
    let options = RenderOptions::default();
    let markdown = render::to_markdown(&document, &options)?;
    let text = render::to_text(&document, &options)?;
    if markdown.len() > MAX_OFFICE_OUTPUT_BYTES || text.len() > MAX_OFFICE_OUTPUT_BYTES {
        return Err(undoc::Error::Render(format!(
            "Rendered Office content exceeds the {} byte display limit",
            MAX_OFFICE_OUTPUT_BYTES
        )));
    }
    Ok(OfficePreview {
        format: format.extension().to_owned(),
        format_name: format.name().to_owned(),
        title: document.metadata.title.clone(),
        author: document.metadata.author.clone(),
        sections: document.sections.len(),
        resources: document.resources.len(),
        markdown,
        text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_input_without_panicking() {
        let error = parse(b"not an Office document").unwrap_err();
        assert_eq!(error.kind(), undoc::ErrorKind::UnknownFormat);
    }

    #[test]
    fn rejects_oversized_input_before_parsing() {
        let bytes = vec![0; MAX_OFFICE_INPUT_BYTES + 1];
        let error = parse(&bytes).unwrap_err();
        assert_eq!(error.kind(), undoc::ErrorKind::InvalidData);
        assert!(error.to_string().contains("in-app reader limit"));
    }

    #[test]
    fn all_six_microsoft_formats_are_enabled() {
        for format in FormatType::ALL {
            assert!(
                format.is_enabled(),
                "{} must be enabled",
                format.extension()
            );
        }
    }
}
