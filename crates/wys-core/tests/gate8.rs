use wys_core::{Command, Node, Point, Selection, Session};

fn type_text(session: &mut Session, text: &str) {
    session
        .apply(Command::InsertText { text: text.into() })
        .unwrap();
}

#[test]
fn insert_image_keeps_src_and_adds_following_paragraph() {
    let mut session = Session::empty();
    type_text(&mut session, "Hello");
    session
        .apply(Command::InsertImage {
            src: "assets/pier.jpg".into(),
            alt: "Pier".into(),
            caption: "At dusk".into(),
        })
        .unwrap();
    assert_eq!(session.doc.content.len(), 3);
    match &session.doc.content[1] {
        Node::Image { src, alt, caption, .. } => {
            assert_eq!(src, "assets/pier.jpg");
            assert_eq!(alt, "Pier");
            assert_eq!(caption, "At dusk");
        }
        other => panic!("{other:?}"),
    }
    assert!(matches!(session.doc.content[2], Node::Paragraph { .. }));
}

#[test]
fn backspace_deletes_a_selected_image() {
    let mut session = Session::empty();
    type_text(&mut session, "Hello");
    session
        .apply(Command::InsertImage {
            src: "assets/pier.jpg".into(),
            alt: "Pier".into(),
            caption: "At dusk".into(),
        })
        .unwrap();
    let image_id = session.doc.content[1].id().to_string();
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: Point {
                    id: image_id.clone(),
                    offset: 0,
                },
                head: Point {
                    id: image_id,
                    offset: 1,
                },
            },
        })
        .unwrap();
    session.apply(Command::DeleteBackward).unwrap();
    assert!(!session.doc.content.iter().any(|n| matches!(n, Node::Image { .. })));
    assert_eq!(session.doc.content[0].plain_text(), "Hello");
}

#[test]
fn insert_image_from_aside_lands_at_root() {
    let mut session = Session::empty();
    type_text(&mut session, "Note");
    session
        .apply(Command::SetBlock {
            block: "aside".into(),
            level: None,
        })
        .unwrap();
    session
        .apply(Command::InsertImage {
            src: "assets/pier.jpg".into(),
            alt: "Pier".into(),
            caption: "At dusk".into(),
        })
        .unwrap();
    assert!(matches!(session.doc.content[0], Node::Aside { .. }));
    match &session.doc.content[1] {
        Node::Image { src, .. } => assert_eq!(src, "assets/pier.jpg"),
        other => panic!("{other:?}"),
    }
    assert!(matches!(session.doc.content[2], Node::Paragraph { .. }));
}
