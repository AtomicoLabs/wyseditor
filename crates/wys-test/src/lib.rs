use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use wys_codec::{doc_from_json, doc_to_ghost, doc_to_html, doc_to_json, doc_to_markdown};
use wys_core::{selection_inside, validate, Command, Document, Session, SessionState};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fixture {
    pub doc: Document,
    pub script: Vec<Command>,
    pub expect: SessionState,
    #[serde(default)]
    pub expect_md: Option<String>,
    #[serde(default)]
    pub expect_html: Option<String>,
    #[serde(default)]
    pub expect_lexical: Option<serde_json::Value>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct HarnessDoc {
    pub kind: String,
}

pub fn fixtures_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

pub fn load_fixture(path: &Path) -> Fixture {
    let raw = fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&raw).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub fn check_invariants(state: &SessionState) {
    validate(&state.doc).expect("schema");
    assert!(selection_inside(
        &state.doc,
        &state.selection.anchor.id,
        state.selection.anchor.offset
    ));
    assert!(selection_inside(
        &state.doc,
        &state.selection.head.id,
        state.selection.head.offset
    ));
    let json = doc_to_json(&state.doc).expect("json");
    let again = doc_from_json(&json).expect("parse json");
    assert_eq!(state.doc, again);
}

pub fn run_fixture(fixture: &Fixture) -> SessionState {
    let mut session = Session::new(fixture.doc.clone());
    check_invariants(&session.state());
    for command in &fixture.script {
        session.apply(command.clone()).expect("command");
        check_invariants(&session.state());
    }
    let state = session.state();
    assert_eq!(state.doc, fixture.expect.doc);
    assert_eq!(state.selection, fixture.expect.selection);
    if let Some(md) = &fixture.expect_md {
        assert_eq!(&doc_to_markdown(&state.doc), md);
    }
    if let Some(html) = &fixture.expect_html {
        assert_eq!(&doc_to_html(&state.doc), html);
    }
    if let Some(lexical) = &fixture.expect_lexical {
        let encoded: serde_json::Value =
            serde_json::from_str(&doc_to_ghost(&state.doc).unwrap()).unwrap();
        assert_eq!(&encoded, lexical);
    }
    let mut undo = Session::new(fixture.doc.clone());
    for command in &fixture.script {
        undo.apply(command.clone()).unwrap();
    }
    let after = undo.state();
    undo.apply(Command::Undo).ok();
    undo.apply(Command::Redo).ok();
    if fixture.script.iter().any(|c| !matches!(c, Command::Undo | Command::Redo | Command::SetSelection { .. } | Command::MoveCaret { .. } | Command::BreakUndoGroup)) {
        assert_eq!(undo.state().doc, after.doc);
    }
    state
}

pub fn run_dir(dir: &Path) {
    let mut paths: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("json"))
        .collect();
    paths.sort();
    assert!(!paths.is_empty(), "no fixtures in {}", dir.display());
    for path in paths {
        let fixture = load_fixture(&path);
        run_fixture(&fixture);
    }
}
