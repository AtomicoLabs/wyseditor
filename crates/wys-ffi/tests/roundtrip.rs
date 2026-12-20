use std::ffi::{CStr, CString};

use wys_ffi::{wys_roundtrip, wys_session_apply, wys_session_free, wys_session_new, wys_session_state, wys_string_free};

#[test]
fn roundtrip_empty_doc() {
    let input = CString::new(r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#).unwrap();
    let out = wys_roundtrip(input.as_ptr());
    let text = unsafe { CStr::from_ptr(out) }.to_str().unwrap().to_string();
    wys_string_free(out);
    assert!(text.contains("paragraph"));
}

#[test]
fn session_insert() {
    let session = wys_session_new(std::ptr::null());
    let cmd = CString::new(r#"{"op":"insertText","text":"Hi"}"#).unwrap();
    let out = wys_session_apply(session, cmd.as_ptr());
    let text = unsafe { CStr::from_ptr(out) }.to_str().unwrap().to_string();
    wys_string_free(out);
    assert!(text.contains("Hi"));
    let state = wys_session_state(session);
    wys_string_free(state);
    wys_session_free(session);
}
