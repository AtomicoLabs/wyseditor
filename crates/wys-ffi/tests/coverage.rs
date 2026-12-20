use std::ffi::{CStr, CString};
use std::ptr;

use wys_ffi::{
    wys_export, wys_import, wys_roundtrip, wys_session_apply, wys_session_free, wys_session_new,
    wys_session_state, wys_string_free,
};

fn take(ptr: *mut std::os::raw::c_char) -> String {
    let text = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap().to_string();
    wys_string_free(ptr);
    text
}

#[test]
fn ffi_null_and_error_paths() {
    wys_string_free(ptr::null_mut());
    wys_session_free(ptr::null_mut());
    assert!(take(wys_roundtrip(ptr::null())).contains("error"));
    assert!(take(wys_roundtrip(CString::new("{").unwrap().as_ptr())).contains("error"));
    assert!(take(wys_session_apply(ptr::null_mut(), ptr::null())).contains("error"));
    assert!(take(wys_session_state(ptr::null_mut())).contains("error"));
    assert!(take(wys_export(ptr::null_mut(), ptr::null())).contains("error"));
    assert!(take(wys_import(ptr::null(), ptr::null())).contains("error"));
    assert!(take(wys_import(
        CString::new("json").unwrap().as_ptr(),
        CString::new("{").unwrap().as_ptr()
    ))
    .contains("error"));
}

#[test]
fn ffi_session_and_codecs() {
    let empty = wys_session_new(ptr::null());
    wys_session_free(empty);
    let empty_json = wys_session_new(CString::new("").unwrap().as_ptr());
    wys_session_free(empty_json);
    let invalid = wys_session_new(CString::new("{").unwrap().as_ptr());
    wys_session_free(invalid);

    let session = wys_session_new(
        CString::new(r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#)
            .unwrap()
            .as_ptr(),
    );
    assert!(take(wys_session_apply(
        session,
        CString::new("{").unwrap().as_ptr()
    ))
    .contains("error"));
    let applied = take(wys_session_apply(
        session,
        CString::new(r#"{"op":"insertText","text":"Hi"}"#).unwrap().as_ptr(),
    ));
    assert!(applied.contains("Hi"));
    assert!(take(wys_session_state(session)).contains("Hi"));
    for kind in ["markdown", "md", "html", "ghost", "lexical", "json"] {
        let out = take(wys_export(session, CString::new(kind).unwrap().as_ptr()));
        assert!(!out.is_empty());
    }
    assert!(!take(wys_export(session, ptr::null())).is_empty());
    wys_session_free(session);

    let json = r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hi"}]}]}"#;
    for (kind, input) in [
        ("json", json),
        ("markdown", "Hi\n"),
        ("md", "Hi\n"),
        ("html", "<p>Hi</p>"),
        (
            "ghost",
            r#"{"root":{"children":[{"type":"paragraph","children":[{"type":"extended-text","text":"Hi","format":0,"style":""}]}]}}"#,
        ),
        (
            "lexical",
            r#"{"root":{"children":[{"type":"paragraph","children":[{"type":"extended-text","text":"Hi","format":0,"style":""}]}]}}"#,
        ),
    ] {
        let out = take(wys_import(
            CString::new(kind).unwrap().as_ptr(),
            CString::new(input).unwrap().as_ptr(),
        ));
        assert!(out.contains("paragraph") || out.contains("Hi"), "{kind}: {out}");
    }
    assert!(take(wys_import(ptr::null(), CString::new(json).unwrap().as_ptr())).contains("paragraph"));
    let bad_utf8 = [0xffu8, 0];
    assert!(take(wys_roundtrip(bad_utf8.as_ptr() as *const _)).contains("error"));
    assert!(take(wys_import(
        CString::new("ghost").unwrap().as_ptr(),
        CString::new("{").unwrap().as_ptr()
    ))
    .contains("error"));
    assert!(take(wys_import(
        CString::new("lexical").unwrap().as_ptr(),
        CString::new("{\"root\":{}}").unwrap().as_ptr()
    ))
    .contains("paragraph"));
}
