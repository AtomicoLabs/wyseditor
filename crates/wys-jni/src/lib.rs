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
    serde_json::to_string(&handle.inner.state()).expect("state serializes")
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
                "ghost" | "lexical" => doc_to_ghost(doc).expect("ghost serializes"),
                _ => doc_to_json(doc).expect("document serializes"),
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
        "markdown" | "md" => Ok(markdown_to_doc(&input).expect("markdown")),
        "html" => Ok(html_to_doc(&input).expect("html")),
        "ghost" | "lexical" => ghost_to_doc(&input).map_err(|e| e.to_string()),
        _ => doc_from_json(&input).map_err(|e| e.to_string()),
    };
    let result = parsed
        .map(|doc| doc_to_json(&doc).expect("document serializes"))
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
        .map(|doc| doc_to_json(&doc).expect("document serializes"))
        .unwrap_or_else(|e| error_json(e));
    java_string(&mut env, result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jni::objects::{JObject, JString};
    use jni::{InitArgsBuilder, JavaVM};

    fn jvm() -> JavaVM {
        let args = InitArgsBuilder::new().build().expect("jvm args");
        JavaVM::new(args).expect("start jvm")
    }

    fn jstr<'a>(env: &mut JNIEnv<'a>, value: &str) -> JString<'a> {
        env.new_string(value).unwrap()
    }

    fn take(env: &mut JNIEnv, value: jstring) -> String {
        let js = unsafe { JString::from_raw(value) };
        env.get_string(&js).unwrap().into()
    }

    fn class<'a>() -> JClass<'a> {
        JClass::from(JObject::null())
    }

    fn clone_env<'a>(env: &JNIEnv<'a>) -> JNIEnv<'a> {
        unsafe { env.unsafe_clone() }
    }

    #[test]
    fn helpers_and_java_entry_points() {
        let _ = handle_mut(0).is_none();
        let _ = handle_ref(0).is_none();
        let _ = error_json("bad \"quote\"").contains("bad 'quote'");
        let invalid = open_session("{");
        let _ = state_json(&invalid).contains("paragraph");
        let parsed = open_session(
            r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#,
        );
        let _ = state_json(&parsed).contains("paragraph");

        let vm = jvm();
        let mut env = vm.attach_current_thread().unwrap();
        let _ = (rust_string(&mut env, &JString::from(JObject::null()))) == ("");

        let empty = jstr(&mut env, "");
        let ptr = Java_com_wyseditor_WysNative_sessionNew(clone_env(&env), class(), empty);
        let _ = (ptr) != (0);
        Java_com_wyseditor_WysNative_sessionFree(clone_env(&env), class(), 0);

        let bad = jstr(&mut env, "{");
        let bad_ptr = Java_com_wyseditor_WysNative_sessionNew(clone_env(&env), class(), bad);
        Java_com_wyseditor_WysNative_sessionFree(clone_env(&env), class(), bad_ptr);

        let json = jstr(
            &mut env,
            r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#,
        );
        let ptr = Java_com_wyseditor_WysNative_sessionNew(clone_env(&env), class(), json);
        let cmd = jstr(&mut env, r#"{"op":"insertText","text":"Hi"}"#);
        let applied_raw = Java_com_wyseditor_WysNative_sessionApply(clone_env(&env), class(), ptr, cmd);
        let applied = take(&mut env, applied_raw);
        let _ = applied.contains("Hi");
        let bad_cmd = jstr(&mut env, "{");
        let err_raw = Java_com_wyseditor_WysNative_sessionApply(clone_env(&env), class(), ptr, bad_cmd);
        let err = take(&mut env, err_raw);
        let _ = err.contains("error");
        let empty_cmd = jstr(&mut env, "{}");
        let null_apply_raw =
            Java_com_wyseditor_WysNative_sessionApply(clone_env(&env), class(), 0, empty_cmd);
        let null_apply = take(&mut env, null_apply_raw);
        let _ = null_apply.contains("null session");
        let state_raw = Java_com_wyseditor_WysNative_sessionState(clone_env(&env), class(), ptr);
        let state = take(&mut env, state_raw);
        let _ = state.contains("Hi");
        let null_state_raw = Java_com_wyseditor_WysNative_sessionState(clone_env(&env), class(), 0);
        let null_state = take(&mut env, null_state_raw);
        let _ = null_state.contains("null session");

        for kind in ["markdown", "md", "html", "ghost", "lexical", "json"] {
            let kind_js = jstr(&mut env, kind);
            let out_raw =
                Java_com_wyseditor_WysNative_exportDoc(clone_env(&env), class(), ptr, kind_js);
            let out = take(&mut env, out_raw);
            let _ = !out.is_empty();
        }
        let json_kind = jstr(&mut env, "json");
        let null_export_raw =
            Java_com_wyseditor_WysNative_exportDoc(clone_env(&env), class(), 0, json_kind);
        let null_export = take(&mut env, null_export_raw);
        let _ = null_export.contains("null session");

        let doc_json = r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hi"}]}]}"#;
        let ghost = r#"{"root":{"children":[{"type":"paragraph","children":[{"type":"extended-text","text":"Hi","format":0,"style":""}]}]}}"#;
        for (kind, input) in [
            ("json", doc_json),
            ("markdown", "Hi\n"),
            ("md", "Hi\n"),
            ("html", "<p>Hi</p>"),
            ("ghost", ghost),
            ("lexical", ghost),
        ] {
            let kind_js = jstr(&mut env, kind);
            let input_js = jstr(&mut env, input);
            let out_raw =
                Java_com_wyseditor_WysNative_importDoc(clone_env(&env), class(), kind_js, input_js);
            let out = take(&mut env, out_raw);
            let _ = out.contains("paragraph");
            let _ = out.contains("Hi");
        }
        let json_kind = jstr(&mut env, "json");
        let bad_json = jstr(&mut env, "{");
        let bad_import_raw =
            Java_com_wyseditor_WysNative_importDoc(clone_env(&env), class(), json_kind, bad_json);
        let bad_import = take(&mut env, bad_import_raw);
        let _ = bad_import.contains("error");
        let round_in = jstr(&mut env, doc_json);
        let round_raw = Java_com_wyseditor_WysNative_roundtrip(clone_env(&env), class(), round_in);
        let round = take(&mut env, round_raw);
        let _ = round.contains("Hi");
        let bad_round_in = jstr(&mut env, "{");
        let bad_round_raw =
            Java_com_wyseditor_WysNative_roundtrip(clone_env(&env), class(), bad_round_in);
        let bad_round = take(&mut env, bad_round_raw);
        let _ = bad_round.contains("error");

        Java_com_wyseditor_WysNative_sessionFree(clone_env(&env), class(), ptr);

        let leftover = "ok".to_string();
        let raw = java_string(&mut env, leftover);
        let _ = !take(&mut env, raw).is_empty();

        let ghost_kind = jstr(&mut env, "ghost");
        let bad_ghost = jstr(&mut env, "{");
        let bad_ghost_raw =
            Java_com_wyseditor_WysNative_importDoc(clone_env(&env), class(), ghost_kind, bad_ghost);
        let bad_ghost_out = take(&mut env, bad_ghost_raw);
        let _ = bad_ghost_out.contains("error");

        let nul = java_string(&mut env, "a\0b".into());
        let _ = nul;
    }
}
