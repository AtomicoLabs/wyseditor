use wys_codec::doc_to_ghost;
use wys_core::{Command, Session};
use wys_test::{run_fixture, Fixture};

#[test]
fn fixture_checks_lexical_export() {
    let mut session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "Hello".into(),
        })
        .unwrap();
    let encoded: serde_json::Value =
        serde_json::from_str(&doc_to_ghost(&session.doc).unwrap()).unwrap();
    let fixture = Fixture {
        doc: Session::empty().doc,
        script: vec![Command::InsertText {
            text: "Hello".into(),
        }],
        expect: session.state(),
        expect_md: Some(wys_codec::doc_to_markdown(&session.doc)),
        expect_html: Some(wys_codec::doc_to_html(&session.doc)),
        expect_lexical: Some(encoded),
    };
    run_fixture(&fixture);
    let caret_only = Fixture {
        doc: Session::empty().doc,
        script: vec![Command::BreakUndoGroup],
        expect: Session::empty().state(),
        expect_md: None,
        expect_html: None,
        expect_lexical: None,
    };
    run_fixture(&caret_only);
}

#[test]
#[should_panic]
fn load_fixture_missing_file_panics() {
    wys_test::load_fixture(std::path::Path::new("/tmp/wyseditor-missing-fixture.json"));
}

#[test]
#[should_panic]
fn load_fixture_invalid_json_panics() {
    let path = std::env::temp_dir().join("wyseditor-bad-fixture.json");
    std::fs::write(&path, "{").unwrap();
    wys_test::load_fixture(&path);
}

#[test]
fn run_dir_loads_session_fixtures() {
    wys_test::run_dir(&wys_test::fixtures_root().join("gate0"));
}

#[test]
#[should_panic]
fn run_dir_empty_panics() {
    let dir = std::env::temp_dir().join("wyseditor-empty-fixtures");
    let _ = std::fs::create_dir_all(&dir);
    wys_test::run_dir(&dir);
}
