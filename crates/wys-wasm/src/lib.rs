use wasm_bindgen::prelude::*;
use wys_codec::{
    doc_from_json, doc_to_ghost, doc_to_html, doc_to_json, doc_to_markdown, ghost_to_doc, html_to_doc,
    markdown_to_doc,
};
use wys_core::{Document, Session};

fn js_err(err: impl ToString) -> JsValue {
    JsValue::from_str(&err.to_string())
}

fn open_session(json: Option<String>) -> Session {
    match json {
        Some(text) if !text.trim().is_empty() => {
            let doc = doc_from_json(&text).unwrap_or_else(|_| Document::empty());
            Session::new(doc)
        }
        _ => Session::empty(),
    }
}

#[wasm_bindgen]
pub struct WysSession {
    inner: Session,
}

#[wasm_bindgen]
impl WysSession {
    #[wasm_bindgen(constructor)]
    pub fn new(json: Option<String>) -> WysSession {
        WysSession {
            inner: open_session(json),
        }
    }

    pub fn apply(&mut self, command: &str) -> Result<String, JsValue> {
        self.inner.apply_json(command).map_err(js_err)?;
        self.state()
    }

    pub fn state(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.inner.state()).map_err(js_err)
    }

    pub fn export_doc(&self, kind: &str) -> Result<String, JsValue> {
        let doc = &self.inner.doc;
        match kind {
            "markdown" | "md" => Ok(doc_to_markdown(doc)),
            "html" => Ok(doc_to_html(doc)),
            "ghost" | "lexical" => doc_to_ghost(doc).map_err(js_err),
            _ => doc_to_json(doc).map_err(js_err),
        }
    }
}

#[wasm_bindgen]
pub fn import_doc(kind: &str, input: &str) -> Result<String, JsValue> {
    let doc = match kind {
        "markdown" | "md" => markdown_to_doc(input).map_err(js_err)?,
        "html" => html_to_doc(input).map_err(js_err)?,
        "ghost" | "lexical" => ghost_to_doc(input).map_err(js_err)?,
        _ => doc_from_json(input).map_err(js_err)?,
    };
    doc_to_json(&doc).map_err(js_err)
}

#[wasm_bindgen]
pub fn roundtrip(json: &str) -> Result<String, JsValue> {
    let doc = doc_from_json(json).map_err(js_err)?;
    doc_to_json(&doc).map_err(js_err)
}
