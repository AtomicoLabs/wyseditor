use jni::objects::{JClass, JString};
use jni::sys::{jlong, jstring};
use jni::JNIEnv;
use wys_codec::{
    doc_from_json, doc_to_ghost, doc_to_html, doc_to_json, doc_to_markdown, ghost_to_doc, html_to_doc,
    markdown_to_doc,
};
use wys_core::{Document, Session};

struct Handle {
    inner: Session,
}

fn rust_string(env: &mut JNIEnv, value: &JString) -> String {
    if value.is_null() {
        return String::new();
    }
    env.get_string(value).map(|s| s.into()).unwrap_or_default()
}

fn java_string(env: &mut JNIEnv, value: String) -> jstring {
    env.new_string(value)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

fn error_json(err: impl ToString) -> String {
    format!("{{\"error\":\"{}\"}}", err.to_string().replace('"', "'"))
}

fn handle_mut<'a>(ptr: jlong) -> Option<&'a mut Handle> {
    if ptr == 0 {
        None
    } else {
        Some(unsafe { &mut *(ptr as *mut Handle) })
    }
}

fn handle_ref<'a>(ptr: jlong) -> Option<&'a Handle> {
    if ptr == 0 {
        None
    } else {
        Some(unsafe { &*(ptr as *const Handle) })
    }
}

fn open_session(json: &str) -> Handle {
    let doc = if json.trim().is_empty() {
        Document::empty()
    } else {
        doc_from_json(json).unwrap_or_else(|_| Document::empty())
    };
    Handle {
        inner: Session::new(doc),
    }
}

fn state_json(handle: &Handle) -> String {
    serde_json::to_string(&handle.inner.state()).unwrap_or_else(|e| error_json(e))
}

#[no_mangle]
pub extern "system" fn Java_com_wyseditor_WysNative_sessionNew(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
) -> jlong {
    let text = rust_string(&mut env, &json);
    Box::into_raw(Box::new(open_session(&text))) as jlong
}

#[no_mangle]
pub extern "system" fn Java_com_wyseditor_WysNative_sessionFree(
    _env: JNIEnv,
    _class: JClass,
    ptr: jlong,
) {
    if ptr != 0 {
        unsafe {
            drop(Box::from_raw(ptr as *mut Handle));
        }
    }
}

#[no_mangle]
pub extern "system" fn Java_com_wyseditor_WysNative_sessionApply(
    mut env: JNIEnv,
    _class: JClass,
    ptr: jlong,
    command: JString,
) -> jstring {
    let command = rust_string(&mut env, &command);
    let result = match handle_mut(ptr) {
        Some(handle) => match handle.inner.apply_json(&command) {
            Ok(()) => state_json(handle),
            Err(err) => error_json(err),
        },
        None => error_json("null session"),
    };
    java_string(&mut env, result)
}

#[no_mangle]
pub extern "system" fn Java_com_wyseditor_WysNative_sessionState(
    mut env: JNIEnv,
    _class: JClass,
    ptr: jlong,
) -> jstring {
    let result = match handle_ref(ptr) {
        Some(handle) => state_json(handle),
        None => error_json("null session"),
    };
    java_string(&mut env, result)
}

#[no_mangle]
pub extern "system" fn Java_com_wyseditor_WysNative_exportDoc(
    mut env: JNIEnv,
    _class: JClass,
    ptr: jlong,
    kind: JString,
) -> jstring {
    let kind = rust_string(&mut env, &kind);
    let result = match handle_ref(ptr) {
        Some(handle) => {
            let doc = &handle.inner.doc;
            match kind.as_str() {
                "markdown" | "md" => doc_to_markdown(doc),
                "html" => doc_to_html(doc),
                "ghost" | "lexical" => doc_to_ghost(doc).unwrap_or_else(|e| error_json(e)),
                _ => doc_to_json(doc).unwrap_or_else(|e| error_json(e)),
            }
        }
        None => error_json("null session"),
    };
    java_string(&mut env, result)
}

#[no_mangle]
pub extern "system" fn Java_com_wyseditor_WysNative_importDoc(
    mut env: JNIEnv,
    _class: JClass,
    kind: JString,
    input: JString,
) -> jstring {
    let kind = rust_string(&mut env, &kind);
    let input = rust_string(&mut env, &input);
    let parsed = match kind.as_str() {
        "markdown" | "md" => markdown_to_doc(&input).map_err(|e| e.to_string()),
        "html" => html_to_doc(&input).map_err(|e| e.to_string()),
        "ghost" | "lexical" => ghost_to_doc(&input).map_err(|e| e.to_string()),
        _ => doc_from_json(&input).map_err(|e| e.to_string()),
    };
    let result = parsed
        .and_then(|doc| doc_to_json(&doc).map_err(|e| e.to_string()))
        .unwrap_or_else(error_json);
    java_string(&mut env, result)
}

#[no_mangle]
pub extern "system" fn Java_com_wyseditor_WysNative_roundtrip(
    mut env: JNIEnv,
    _class: JClass,
    json: JString,
) -> jstring {
    let json = rust_string(&mut env, &json);
    let result = doc_from_json(&json)
        .and_then(|doc| doc_to_json(&doc))
        .unwrap_or_else(|e| error_json(e));
    java_string(&mut env, result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_and_insert() {
        let mut handle = open_session("");
        handle
            .inner
            .apply_json(r#"{"op":"insertText","text":"Hi"}"#)
            .unwrap();
        assert!(state_json(&handle).contains("Hi"));
    }
}
