use wys_core::{validate, Command, Document, Node, Point, Selection, Session};

fn type_text(session: &mut Session, text: &str) {
    session
        .apply(Command::InsertText { text: text.into() })
        .unwrap();
}

fn caret_at_start(session: &mut Session, block_index: usize) {
    let mut blocks = Vec::new();
    fn walk(nodes: &[Node], out: &mut Vec<String>) {
        for node in nodes {
            if node.is_textblock() {
                out.push(node.id().to_string());
            } else {
                walk(node.content(), out);
            }
        }
    }
    walk(&session.doc.content, &mut blocks);
    session
        .apply(Command::SetSelection {
            selection: Selection::caret(blocks[block_index].clone(), 0),
        })
        .unwrap();
}

fn collect_ids(nodes: &[Node], out: &mut Vec<String>) {
    for node in nodes {
        out.push(node.id().to_string());
        collect_ids(node.content(), out);
    }
}

#[test]
fn json_round_trip_keeps_ids() {
    let mut session = Session::empty();
    type_text(&mut session, "Hello");
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "World");
    let json = session.doc.to_json();
    let again = Document::from_json(&json).unwrap();
    let mut before = Vec::new();
    let mut after = Vec::new();
    collect_ids(&session.doc.content, &mut before);
    collect_ids(&again.content, &mut after);
    assert_eq!(before, after);
    assert_eq!(session.doc.id, again.id);
}

#[test]
fn split_keeps_left_id_and_mints_right_id() {
    let mut session = Session::empty();
    type_text(&mut session, "Hello");
    let left = session.doc.content[0].id().to_string();
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: Point {
                    id: session.doc.content[0].content()[0].id().to_string(),
                    offset: 2,
                },
                head: Point {
                    id: session.doc.content[0].content()[0].id().to_string(),
                    offset: 2,
                },
            },
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    assert_eq!(session.doc.content[0].id(), left);
    assert_ne!(session.doc.content[1].id(), left);
    assert!(!session.doc.content[1].id().is_empty());
}

#[test]
fn join_keeps_left_id() {
    let mut session = Session::empty();
    type_text(&mut session, "Hello");
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "World");
    let left = session.doc.content[0].id().to_string();
    let right = session.doc.content[1].id().to_string();
    caret_at_start(&mut session, 1);
    session.apply(Command::DeleteBackward).unwrap();
    assert_eq!(session.doc.content.len(), 1);
    assert_eq!(session.doc.content[0].id(), left);
    assert_ne!(session.doc.content[0].id(), right);
}

#[test]
fn heading_toggle_keeps_id() {
    let mut session = Session::empty();
    type_text(&mut session, "Title");
    let id = session.doc.content[0].id().to_string();
    session
        .apply(Command::SetBlock {
            block: "heading".into(),
            level: Some(2),
        })
        .unwrap();
    assert_eq!(session.doc.content[0].id(), id);
    session
        .apply(Command::SetBlock {
            block: "paragraph".into(),
            level: None,
        })
        .unwrap();
    assert_eq!(session.doc.content[0].id(), id);
}

#[test]
fn paragraph_to_quote_moves_id_to_wrapper() {
    let mut session = Session::empty();
    type_text(&mut session, "Said");
    let id = session.doc.content[0].id().to_string();
    session
        .apply(Command::SetBlock {
            block: "quote".into(),
            level: None,
        })
        .unwrap();
    match &session.doc.content[0] {
        Node::Quote { id: quote_id, content, .. } => {
            assert_eq!(quote_id, &id);
            assert_ne!(content[0].id(), id);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn quote_to_paragraph_restores_wrapper_id() {
    let mut session = Session::empty();
    type_text(&mut session, "Said");
    let id = session.doc.content[0].id().to_string();
    session
        .apply(Command::SetBlock {
            block: "quote".into(),
            level: None,
        })
        .unwrap();
    caret_at_start(&mut session, 0);
    session.apply(Command::DeleteBackward).unwrap();
    assert!(matches!(session.doc.content[0], Node::Paragraph { .. }));
    assert_eq!(session.doc.content[0].id(), id);
    assert_eq!(session.doc.content[0].plain_text(), "Said");
}

#[test]
fn paragraph_to_list_moves_id_to_item() {
    let mut session = Session::empty();
    type_text(&mut session, "One");
    let id = session.doc.content[0].id().to_string();
    session
        .apply(Command::SetBlock {
            block: "bulletList".into(),
            level: None,
        })
        .unwrap();
    match &session.doc.content[0] {
        Node::BulletList { content, .. } => {
            assert_eq!(content[0].id(), id);
            assert_ne!(content[0].content()[0].id(), id);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn list_item_to_paragraph_restores_item_id() {
    let mut session = Session::empty();
    type_text(&mut session, "One");
    let id = session.doc.content[0].id().to_string();
    session
        .apply(Command::SetBlock {
            block: "bulletList".into(),
            level: None,
        })
        .unwrap();
    caret_at_start(&mut session, 0);
    session.apply(Command::DeleteBackward).unwrap();
    assert!(matches!(session.doc.content[0], Node::Paragraph { .. }));
    assert_eq!(session.doc.content[0].id(), id);
}

#[test]
fn aside_is_a_distinct_block() {
    let mut session = Session::empty();
    type_text(&mut session, "Note");
    let id = session.doc.content[0].id().to_string();
    session
        .apply(Command::SetBlock {
            block: "aside".into(),
            level: None,
        })
        .unwrap();
    validate(&session.doc).unwrap();
    match &session.doc.content[0] {
        Node::Aside { id: aside_id, content, .. } => {
            assert_eq!(aside_id, &id);
            assert_eq!(content[0].plain_text(), "Note");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn greater_than_shortcut_stays_quote() {
    let mut session = Session::empty();
    type_text(&mut session, "> ");
    assert!(matches!(session.doc.content[0], Node::Quote { .. }));
}

#[test]
fn aside_shortcut_creates_aside() {
    let mut session = Session::empty();
    type_text(&mut session, ">> ");
    assert!(matches!(session.doc.content[0], Node::Aside { .. }));
}

#[test]
fn backspace_at_aside_start_unwraps() {
    let mut session = Session::empty();
    type_text(&mut session, "Hello");
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "Note");
    session
        .apply(Command::SetBlock {
            block: "aside".into(),
            level: None,
        })
        .unwrap();
    caret_at_start(&mut session, 1);
    session.apply(Command::DeleteBackward).unwrap();
    assert_eq!(session.doc.content.len(), 2);
    assert!(matches!(session.doc.content[1], Node::Paragraph { .. }));
    assert_eq!(session.doc.content[1].plain_text(), "Note");
}

#[test]
fn aside_to_paragraph_restores_wrapper_id() {
    let mut session = Session::empty();
    type_text(&mut session, "Note");
    let id = session.doc.content[0].id().to_string();
    session
        .apply(Command::SetBlock {
            block: "aside".into(),
            level: None,
        })
        .unwrap();
    caret_at_start(&mut session, 0);
    session.apply(Command::DeleteBackward).unwrap();
    assert!(matches!(session.doc.content[0], Node::Paragraph { .. }));
    assert_eq!(session.doc.content[0].id(), id);
}
