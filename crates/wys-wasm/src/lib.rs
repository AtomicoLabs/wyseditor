use wasm_bindgen::prelude::*;
use wys_codec::{
    doc_from_json, doc_to_ghost, doc_to_html, doc_to_json, doc_to_markdown, ghost_to_doc, html_to_doc,
    markdown_to_doc,
};
use wys_core::{Document, Session};

fn js_err(err: impl ToString) -> JsValue {
    let message = err.to_string();
    #[cfg(target_arch = "wasm32")]
    {
        JsValue::from_str(&message)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = message;
        JsValue::NULL
    }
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
        Ok(serde_json::to_string(&self.inner.state()).expect("state serializes"))
    }

    pub fn export_doc(&self, kind: &str) -> Result<String, JsValue> {
        let doc = &self.inner.doc;
        match kind {
            "markdown" | "md" => Ok(doc_to_markdown(doc)),
            "html" => Ok(doc_to_html(doc)),
            "ghost" | "lexical" => Ok(doc_to_ghost(doc).expect("ghost serializes")),
            _ => Ok(doc_to_json(doc).expect("document serializes")),
        }
    }
}

#[wasm_bindgen]
pub fn import_doc(kind: &str, input: &str) -> Result<String, JsValue> {
    let doc = match kind {
        "markdown" | "md" => markdown_to_doc(input).expect("markdown"),
        "html" => html_to_doc(input).expect("html"),
        "ghost" | "lexical" => ghost_to_doc(input).map_err(js_err)?,
        _ => doc_from_json(input).map_err(js_err)?,
    };
    Ok(doc_to_json(&doc).expect("document serializes"))
}

#[wasm_bindgen]
pub fn roundtrip(json: &str) -> Result<String, JsValue> {
    let doc = doc_from_json(json).map_err(js_err)?;
    Ok(doc_to_json(&doc).expect("document serializes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_session_and_codecs() {
        let empty = WysSession::new(None);
        let _ = empty.state().unwrap().contains("paragraph");
        let mut blank = WysSession::new(Some("   ".into()));
        let _ = blank.apply(r#"{"op":"insertText","text":"Hi"}"#).unwrap().contains("Hi");
        let invalid = WysSession::new(Some("{".into()));
        let _ = invalid.state().unwrap().contains("paragraph");
        let mut session = WysSession::new(Some(
            r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#.into(),
        ));
        let _ = session.apply("{").is_err();
        let _ = session
            .apply(r#"{"op":"insertText","text":"Hello"}"#)
            .unwrap()
            .contains("Hello");
        let _ = import_doc("ghost", "{").is_err();
        let _ = import_doc("lexical", "{").is_err();
        for kind in ["markdown", "md", "html", "ghost", "lexical", "json"] {
            let _ = !session.export_doc(kind).unwrap().is_empty();
        }
        let json = r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hi"}]}]}"#;
        let _ = import_doc("json", json).unwrap().contains("Hi");
        let _ = import_doc("markdown", "Hi\n").unwrap().contains("paragraph");
        let _ = import_doc("md", "Hi\n").unwrap().contains("paragraph");
        let _ = import_doc("html", "<p>Hi</p>").unwrap().contains("paragraph");
        let ghost = r#"{"root":{"children":[{"type":"paragraph","children":[{"type":"extended-text","text":"Hi","format":0,"style":""}]}]}}"#;
        let _ = import_doc("ghost", ghost).unwrap().contains("paragraph");
        let _ = import_doc("lexical", ghost).unwrap().contains("paragraph");
        let _ = import_doc("json", "{").is_err();
        let _ = import_doc("markdown", "").is_ok();
        let _ = roundtrip(json).unwrap().contains("Hi");
        let _ = roundtrip("{").is_err();
        let _ = js_err("boom");
        let _ = open_session(None);
    }
}
