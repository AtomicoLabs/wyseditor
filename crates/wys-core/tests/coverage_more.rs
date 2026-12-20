use wys_core::{Command, Node, Point, Selection, Session};

fn load(json: &str) -> Session {
    Session::from_json(json).unwrap()
}

#[test]
fn session_covers_remaining_edit_paths() {
    let mut session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hello"}]}]}"#,
    );
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: Point { id: "t1".into(), offset: 1 },
                head: Point { id: "t1".into(), offset: 4 },
            },
        })
        .unwrap();
    session.apply(Command::InsertText { text: "i".into() }).unwrap();
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: Point { id: "p1".into(), offset: 0 },
                head: Point { id: "p1".into(), offset: 1 },
            },
        })
        .unwrap();
    session.apply(Command::DeleteForward).unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hi","marks":[{"type":"bold"}]}]}]}"#,
    );
    session
        .apply(Command::MoveCaret {
            point: Point { id: "t1".into(), offset: 1 },
        })
        .unwrap();
    session.apply(Command::InsertText { text: "x".into() }).unwrap();
    session
        .apply(Command::MoveCaret {
            point: Point { id: "p1".into(), offset: 0 },
        })
        .unwrap();
    session.apply(Command::InsertText { text: "Y".into() }).unwrap();
    session
        .apply(Command::MoveCaret {
            point: Point { id: "p1".into(), offset: 3 },
        })
        .unwrap();
    session.apply(Command::InsertText { text: "Z".into() }).unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"A"},{"type":"hardBreak","id":"br"},{"type":"text","id":"t2","text":"B"}]}]}"#,
    );
    session
        .apply(Command::MoveCaret {
            point: Point { id: "br".into(), offset: 0 },
        })
        .unwrap();
    session.apply(Command::DeleteForward).unwrap();
    session
        .apply(Command::MoveCaret {
            point: Point { id: "t2".into(), offset: 0 },
        })
        .unwrap();
    session.apply(Command::DeleteBackward).unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"image","id":"img","src":"a.png","alt":"A","caption":""}]}"#,
    );
    session
        .apply(Command::InsertImage {
            src: "b.png".into(),
            alt: "B".into(),
            caption: String::new(),
        })
        .unwrap();
    let img = session
        .doc
        .content
        .iter()
        .find(|n| matches!(n, Node::Image { .. }))
        .unwrap()
        .id()
        .to_string();
    session
        .apply(Command::MoveCaret {
            point: Point { id: img.clone(), offset: 1 },
        })
        .unwrap();
    session.apply(Command::DeleteForward).unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hello"}]},{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"World"}]}]}"#,
    );
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: Point { id: "t2".into(), offset: 5 },
                head: Point { id: "t1".into(), offset: 0 },
            },
        })
        .unwrap();
    session
        .apply(Command::ToggleMark {
            mark: "bold".into(),
            href: None,
        })
        .unwrap();
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: Point { id: "t1".into(), offset: 1 },
                head: Point { id: "t2".into(), offset: 2 },
            },
        })
        .unwrap();
    session.apply(Command::DeleteSelection).unwrap();

    session = Session::empty();
    session
        .apply(Command::InsertText { text: "One".into() })
        .unwrap();
    session.apply(Command::Split).unwrap();
    session
        .apply(Command::SetBlock {
            block: "quote".into(),
            level: None,
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    session.apply(Command::Join).unwrap();
    session
        .apply(Command::SetBlock {
            block: "bulletList".into(),
            level: None,
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    session.apply(Command::Indent).unwrap();
    session.apply(Command::Outdent).unwrap();
    session
        .apply(Command::SetBlock {
            block: "orderedList".into(),
            level: None,
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    session.apply(Command::Indent).unwrap();
    session
        .apply(Command::SetBlock {
            block: "taskList".into(),
            level: None,
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    session.apply(Command::Indent).unwrap();
    session.apply(Command::Outdent).unwrap();
    session
        .apply(Command::MoveCaret {
            point: Point {
                id: session.selection.head.id.clone(),
                offset: 0,
            },
        })
        .unwrap();
    session.apply(Command::Join).unwrap();

    session = Session::empty();
    session
        .apply(Command::SetProfile {
            profile: "manuscript".into(),
        })
        .unwrap();
    session.apply(Command::InsertText { text: "`code`".into() }).unwrap();
    session
        .apply(Command::ToggleMark {
            mark: "bold".into(),
            href: None,
        })
        .unwrap();
    session
        .apply(Command::ToggleMark {
            mark: "bold".into(),
            href: None,
        })
        .unwrap();
    session
        .apply(Command::SetFont {
            family: None,
            size: Some(14.0),
        })
        .unwrap();

    session = Session::empty();
    session
        .apply(Command::Paste {
            text: "\n".into(),
        })
        .unwrap();
    session
        .apply(Command::InsertText { text: "Hi".into() })
        .unwrap();
    session
        .apply(Command::Paste {
            text: "A\n".into(),
        })
        .unwrap();
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: Point {
                    id: session.selection.head.id.clone(),
                    offset: 0,
                },
                head: Point {
                    id: session.selection.head.id.clone(),
                    offset: 1,
                },
            },
        })
        .unwrap();
    session
        .apply(Command::PasteFragment {
            nodes: vec![Node::paragraph("frag")],
        })
        .unwrap();
    session
        .apply(Command::SetLink {
            href: Some(String::new()),
        })
        .unwrap();
    session.apply(Command::ToggleTask).unwrap();
    session.apply(Command::Indent).unwrap();
    session.apply(Command::Outdent).unwrap();
    session
        .apply(Command::ReplaceText {
            text: "Z".into(),
        })
        .unwrap();
}
