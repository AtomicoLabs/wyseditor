mod ghost;
mod html;
mod json;
mod markdown;

pub use ghost::{ghost_to_doc, doc_to_ghost};
pub use html::{doc_to_html, html_to_doc};
pub use json::{doc_from_json, doc_to_json};
pub use markdown::{doc_to_markdown, markdown_to_doc};

use thiserror::Error;
use wys_core::Document;

#[derive(Debug, Error)]
pub enum CodecError {
    #[error("{0}")]
    Message(String),
}

pub fn load_json(input: &str) -> Result<Document, CodecError> {
    doc_from_json(input)
}
