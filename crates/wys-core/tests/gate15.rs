use wys_core::{Command, Document, Node, Session};

#[test]
fn insert_divider_adds_horizontal_rule() {
    let mut session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "Hello".into(),
        })
        .unwrap();
    session.apply(Command::InsertDivider).unwrap();
    assert!(session
        .doc
        .content
        .iter()
        .any(|node| matches!(node, Node::HorizontalRule { .. })));
    assert!(!session.doc.content.iter().any(|node| node.plain_text().contains("---")));
    assert_eq!(session.doc.content[0].plain_text(), "Hello");
}

#[test]
fn insert_divider_appends_when_caret_is_on_the_document() {
    let mut session = Session::new(Document {
        kind: "doc".into(),
        id: "doc".into(),
        content: vec![Node::Image {
            id: "img".into(),
            src: "a.png".into(),
            alt: String::new(),
            caption: String::new(),
            attrs: Default::default(),
        }],
    });
    session.apply(Command::InsertDivider).unwrap();
    assert!(session
        .doc
        .content
        .iter()
        .any(|node| matches!(node, Node::HorizontalRule { .. })));
    assert!(session
        .doc
        .content
        .iter()
        .any(|node| matches!(node, Node::Image { id, .. } if id == "img")));
}
