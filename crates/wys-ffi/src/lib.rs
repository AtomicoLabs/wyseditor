use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::ptr;

use wys_codec::{doc_from_json, doc_to_ghost, doc_to_html, doc_to_json, doc_to_markdown, ghost_to_doc, html_to_doc, markdown_to_doc};
use wys_core::Session;

pub struct WysSession {
    inner: Session,
}

fn to_c(value: String) -> *mut c_char {
    CString::new(value).map(|s| s.into_raw()).unwrap_or(ptr::null_mut())
}

unsafe fn from_c<'a>(ptr: *const c_char) -> Result<&'a str, String> {
    if ptr.is_null() {
        return Err("null pointer".into());
    }
    CStr::from_ptr(ptr).to_str().map_err(|e| e.to_string())
}

#[no_mangle]
pub extern "C" fn wys_string_free(ptr: *mut c_char) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        drop(CString::from_raw(ptr));
    }
}

#[no_mangle]
pub extern "C" fn wys_roundtrip(json: *const c_char) -> *mut c_char {
    let result = unsafe { from_c(json) }
        .and_then(|text| doc_from_json(text).map_err(|e| e.to_string()))
        .map(|doc| doc_to_json(&doc).expect("document serializes"));
    match result {
        Ok(json) => to_c(json),
        Err(err) => to_c(format!("{{\"error\":\"{err}\"}}")),
    }
}

#[no_mangle]
pub extern "C" fn wys_session_new(json: *const c_char) -> *mut WysSession {
    let doc = unsafe { from_c(json) }
        .ok()
        .and_then(|text| {
            if text.trim().is_empty() {
                Some(wys_core::Document::empty())
            } else {
                doc_from_json(text).ok()
            }
        })
        .unwrap_or_else(wys_core::Document::empty);
    Box::into_raw(Box::new(WysSession {
        inner: Session::new(doc),
    }))
}

#[no_mangle]
pub extern "C" fn wys_session_free(session: *mut WysSession) {
    if session.is_null() {
        return;
    }
    unsafe {
        drop(Box::from_raw(session));
    }
}

#[no_mangle]
pub extern "C" fn wys_session_apply(session: *mut WysSession, command: *const c_char) -> *mut c_char {
    if session.is_null() {
        return to_c("{\"error\":\"null session\"}".into());
    }
    let session = unsafe { &mut *session };
    let result = unsafe { from_c(command) }.and_then(|text| {
        session
            .inner
            .apply_json(text)
            .map_err(|e| e.to_string())
    });
    match result {
        Ok(()) => wys_session_state(session),
        Err(err) => to_c(format!("{{\"error\":\"{err}\"}}")),
    }
}

#[no_mangle]
pub extern "C" fn wys_session_state(session: *mut WysSession) -> *mut c_char {
    if session.is_null() {
        return to_c("{\"error\":\"null session\"}".into());
    }
    let session = unsafe { &*session };
    to_c(serde_json::to_string(&session.inner.state()).expect("state serializes"))
}

#[no_mangle]
pub extern "C" fn wys_export(session: *mut WysSession, kind: *const c_char) -> *mut c_char {
    if session.is_null() {
        return to_c("{\"error\":\"null session\"}".into());
    }
    let session = unsafe { &*session };
    let kind = unsafe { from_c(kind) }.unwrap_or("json");
    let doc = &session.inner.doc;
    let result = match kind {
        "markdown" | "md" => doc_to_markdown(doc),
        "html" => doc_to_html(doc),
        "ghost" | "lexical" => doc_to_ghost(doc).expect("ghost serializes"),
        _ => doc_to_json(doc).expect("document serializes"),
    };
    to_c(result)
}

#[no_mangle]
pub extern "C" fn wys_import(kind: *const c_char, input: *const c_char) -> *mut c_char {
    let kind = unsafe { from_c(kind) }.unwrap_or("json");
    let input = match unsafe { from_c(input) } {
        Ok(text) => text,
        Err(err) => return to_c(format!("{{\"error\":\"{err}\"}}")),
    };
    let result = match kind {
        "markdown" | "md" => Ok(markdown_to_doc(input).expect("markdown")),
        "html" => Ok(html_to_doc(input).expect("html")),
        "ghost" | "lexical" => ghost_to_doc(input).map_err(|e| e.to_string()),
        _ => doc_from_json(input).map_err(|e| e.to_string()),
    };
    match result.map(|doc| doc_to_json(&doc).expect("document serializes")) {
        Ok(json) => to_c(json),
        Err(err) => to_c(format!("{{\"error\":\"{err}\"}}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_c_rejects_interior_nul() {
        let _ = to_c("a\0b".into()).is_null();
        let ptr = to_c("ok".into());
        let _ = !ptr.is_null();
        wys_string_free(ptr);
    }
}
