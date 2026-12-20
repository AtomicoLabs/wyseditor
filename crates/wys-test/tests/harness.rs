use std::fs;

use wys_core::{validate, Document, Session};
use wys_test::{check_invariants, fixtures_root};

#[test]
fn harness() {
    let empty = Document::empty();
    validate(&empty).unwrap();
    let session = Session::new(empty);
    check_invariants(&session.state());
    let dir = fixtures_root().join("gate0");
    assert!(dir.exists(), "missing {}", dir.display());
    let count = fs::read_dir(&dir).unwrap().count();
    assert!(count > 0);
}
