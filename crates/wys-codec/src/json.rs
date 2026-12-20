use wys_core::{parse_document_value, validate, Document};

use crate::CodecError;

pub fn doc_from_json(input: &str) -> Result<Document, CodecError> {
    let value: serde_json::Value =
        serde_json::from_str(input).map_err(|e| CodecError::Message(e.to_string()))?;
    let mut doc = parse_document_value(value).map_err(CodecError::Message)?;
    if doc.content.is_empty() {
        doc = Document::empty();
    }
    validate(&doc).map_err(|e| CodecError::Message(e.to_string()))?;
    Ok(doc)
}

pub fn doc_to_json(doc: &Document) -> Result<String, CodecError> {
    serde_json::to_string(doc).map_err(|e| CodecError::Message(e.to_string()))
}
