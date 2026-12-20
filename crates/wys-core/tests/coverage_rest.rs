use wys_core::{Command, Document, Mark, Node, Point, Selection, Session};

fn load(json: &str) -> Session {
    Session::from_json(json).unwrap()
}

fn caret(session: &mut Session, id: &str, offset: usize) {
    session
        .apply(Command::MoveCaret {
            point: Point {
                id: id.into(),
                offset,
            },
        })
        .unwrap();
}

fn select(session: &mut Session, a: (&str, usize), b: (&str, usize)) {
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: Point {
                    id: a.0.into(),
                    offset: a.1,
                },
                head: Point {
                    id: b.0.into(),
                    offset: b.1,
                },
            },
        })
        .unwrap();
}

#[test]
fn covers_atom_join_split_and_history_edges() {
    let mut session = Session::empty();
    caret(&mut session, "p1", 0);
    session.apply(Command::DeleteBackward).unwrap();
    session.apply(Command::Join).unwrap();
    session.apply(Command::DeleteForward).unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"image","id":"img","src":"a.png","alt":"A","caption":""}]}"#,
    );
    caret(&mut session, "img", 0);
    session
        .apply(Command::InsertText {
            text: String::new(),
        })
        .unwrap();
    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"image","id":"img","src":"a.png","alt":"A","caption":""}]}"#,
    );
    caret(&mut session, "img", 1);
    session.apply(Command::DeleteBackward).unwrap();
    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"image","id":"img","src":"a.png","alt":"A","caption":""}]}"#,
    );
    caret(&mut session, "img", 0);
    session.apply(Command::DeleteForward).unwrap();
    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"horizontalRule","id":"hr"}]}"#,
    );
    caret(&mut session, "hr", 1);
    session.apply(Command::Split).unwrap();
    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hi"}]},{"type":"image","id":"img","src":"a.png","alt":"A","caption":""}]}"#,
    );
    caret(&mut session, "p1", 2);
    session.apply(Command::DeleteForward).unwrap();
    caret(&mut session, "img", 0);
    session
        .apply(Command::SetBlock {
            block: "heading".into(),
            level: Some(1),
        })
        .unwrap();
    session.apply(Command::Indent).unwrap();
    session.apply(Command::Outdent).unwrap();
    session.apply(Command::ToggleTask).unwrap();
    session
        .apply(Command::PasteFragment {
            nodes: vec![Node::paragraph("frag")],
        })
        .unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hi"}]},{"type":"horizontalRule","id":"hr"},{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"Lo"}]}]}"#,
    );
    caret(&mut session, "p2", 0);
    session.apply(Command::DeleteBackward).unwrap();
    session.apply(Command::Join).unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"heading","id":"h1","level":2,"content":[{"type":"text","id":"t1","text":"Title"}]}]}"#,
    );
    caret(&mut session, "h1", 0);
    session.apply(Command::Join).unwrap();
    caret(&mut session, "h1", 0);
    session.apply(Command::Split).unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"quote","id":"q1","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"A"}]},{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"B"}]}]}]}"#,
    );
    caret(&mut session, "p2", 0);
    session.apply(Command::Join).unwrap();
    caret(&mut session, "p1", 0);
    session.apply(Command::Join).unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"aside","id":"a1","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Side"}]}]}]}"#,
    );
    caret(&mut session, "p1", 0);
    session.apply(Command::Outdent).unwrap();

    session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "Hello".into(),
        })
        .unwrap();
    select(&mut session, ("p1", 1), ("p1", 4));
    session.apply(Command::DeleteForward).unwrap();
    session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "Hello".into(),
        })
        .unwrap();
    select(&mut session, ("p1", 1), ("p1", 4));
    session.apply(Command::Split).unwrap();
}

#[test]
fn covers_marks_fonts_links_paste_and_lists() {
    let mut session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "Hello".into(),
        })
        .unwrap();
    session
        .apply(Command::SetFont {
            family: Some("Georgia".into()),
            size: None,
        })
        .unwrap();
    session
        .apply(Command::InsertText { text: "A".into() })
        .unwrap();
    session
        .apply(Command::SetFont {
            family: None,
            size: Some(18.0),
        })
        .unwrap();
    session
        .apply(Command::InsertText { text: "B".into() })
        .unwrap();
    select(&mut session, ("p1", 0), ("p1", 2));
    session
        .apply(Command::SetFont {
            family: Some("Menlo".into()),
            size: Some(14.0),
        })
        .unwrap();
    session
        .apply(Command::SetLink {
            href: Some("https://e.com".into()),
        })
        .unwrap();
    session.apply(Command::SetLink { href: None }).unwrap();
    session
        .apply(Command::SetLink {
            href: Some(String::new()),
        })
        .unwrap();
    session
        .apply(Command::ToggleMark {
            mark: "link".into(),
            href: Some("https://e.com".into()),
        })
        .unwrap();
    caret(&mut session, "p1", 0);
    session
        .apply(Command::SetLink {
            href: Some("https://e.com".into()),
        })
        .unwrap();
    session.apply(Command::SetLink { href: None }).unwrap();

    session = Session::empty();
    session
        .apply(Command::Paste {
            text: "One\nTwo\n".into(),
        })
        .unwrap();
    session = Session::empty();
    session
        .apply(Command::InsertText { text: "Hi".into() })
        .unwrap();
    select(&mut session, ("p1", 0), ("p1", 2));
    session
        .apply(Command::Paste {
            text: "Yo".into(),
        })
        .unwrap();
    session
        .apply(Command::PasteFragment { nodes: vec![] })
        .unwrap();
    select(&mut session, ("p1", 0), ("p1", 1));
    session
        .apply(Command::PasteFragment {
            nodes: vec![Node::paragraph("frag")],
        })
        .unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"A"}]},{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"B"}]},{"type":"paragraph","id":"p3","content":[{"type":"text","id":"t3","text":"C"}]}]}"#,
    );
    select(&mut session, ("t1", 0), ("t3", 1));
    session
        .apply(Command::ToggleMark {
            mark: "bold".into(),
            href: None,
        })
        .unwrap();
    select(&mut session, ("t3", 1), ("t1", 0));
    session.apply(Command::DeleteSelection).unwrap();

    session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "One".into(),
        })
        .unwrap();
    session
        .apply(Command::SetBlock {
            block: "orderedList".into(),
            level: None,
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    session
        .apply(Command::InsertText {
            text: "Two".into(),
        })
        .unwrap();
    session.apply(Command::Indent).unwrap();
    session.apply(Command::Split).unwrap();
    session
        .apply(Command::InsertText {
            text: "Three".into(),
        })
        .unwrap();
    session.apply(Command::Indent).unwrap();
    session.apply(Command::Outdent).unwrap();
    session.apply(Command::Indent).unwrap();

    session = Session::empty();
    session
        .apply(Command::SetBlock {
            block: "taskList".into(),
            level: None,
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    session.apply(Command::Indent).unwrap();
    session
        .apply(Command::InsertText {
            text: "Task".into(),
        })
        .unwrap();
    session.apply(Command::ToggleTask).unwrap();
    session.apply(Command::Outdent).unwrap();

    session = Session::empty();
    session
        .apply(Command::SetBlock {
            block: "bulletList".into(),
            level: None,
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    session
        .apply(Command::InsertText {
            text: "Item".into(),
        })
        .unwrap();
    session.apply(Command::Indent).unwrap();
    session.apply(Command::Outdent).unwrap();
    session.apply(Command::Indent).unwrap();

    session = Session::empty();
    session.apply(Command::Indent).unwrap();
    session.apply(Command::Outdent).unwrap();
    session
        .apply(Command::SetBlock {
            block: "paragraph".into(),
            level: None,
        })
        .unwrap();
}

#[test]
fn covers_insert_paths_and_mutated_selection() {
    let mut session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hello","marks":[{"type":"bold"}]}]}]}"#,
    );
    caret(&mut session, "p1", 0);
    session
        .apply(Command::InsertText { text: "X".into() })
        .unwrap();
    caret(&mut session, "p1", 3);
    session
        .apply(Command::InsertText { text: "Y".into() })
        .unwrap();
    session
        .apply(Command::ToggleMark {
            mark: "italic".into(),
            href: None,
        })
        .unwrap();
    let end = session.doc.content[0].caret_len();
    caret(&mut session, "p1", end);
    session
        .apply(Command::InsertText { text: "Z".into() })
        .unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"hardBreak","id":"br"},{"type":"text","id":"t1","text":"Hi"}]}]}"#,
    );
    caret(&mut session, "br", 0);
    session
        .apply(Command::InsertText { text: "A".into() })
        .unwrap();
    caret(&mut session, "br", 1);
    session
        .apply(Command::InsertText { text: "B".into() })
        .unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[]}]}"#,
    );
    caret(&mut session, "p1", 0);
    session
        .apply(Command::InsertText { text: "Q".into() })
        .unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"quote","id":"q1","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hi"}]}]}]}"#,
    );
    session.selection = Selection::caret("q1", 0);
    assert!(session
        .apply(Command::InsertText { text: "!".into() })
        .is_err());

    session = Session::empty();
    session.selection = Selection::caret("missing", 0);
    session
        .apply(Command::InsertImage {
            src: "a.png".into(),
            alt: "A".into(),
            caption: String::new(),
        })
        .unwrap();

    session = Session::empty();
    session.selection = Selection::caret("missing", 0);
    assert!(session
        .apply(Command::InsertText { text: "Z".into() })
        .is_err());

    session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "---".into(),
        })
        .unwrap();
    session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "> ".into(),
        })
        .unwrap();
    session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "# ".into(),
        })
        .unwrap();
    session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "- ".into(),
        })
        .unwrap();
    session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "1. ".into(),
        })
        .unwrap();
    session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "[ ] ".into(),
        })
        .unwrap();
    session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "**bold**".into(),
        })
        .unwrap();
    session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "[lab](https://e.com)".into(),
        })
        .unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hi"},{"type":"image","id":"img","src":"a.png","alt":"A","caption":""}]}]}"#,
    );
    select(&mut session, ("img", 0), ("img", 1));
    session.apply(Command::DeleteSelection).unwrap();

    session = Session::empty();
    session
        .apply(Command::ReplaceText {
            text: "Z".into(),
        })
        .unwrap();
    session.apply(Command::Undo).unwrap();
    session.apply(Command::Redo).unwrap();
    session.apply(Command::BreakUndoGroup).unwrap();

    let mut doc = Document::empty();
    doc.content = vec![Node::Opaque {
        id: "op".into(),
        kind: "card".into(),
        data: serde_json::json!({"type":"card"}),
    }];
    session = Session::new(doc);
    caret(&mut session, "op", 1);
    session
        .apply(Command::InsertText {
            text: "After".into(),
        })
        .unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hello"}]}]}"#,
    );
    select(&mut session, ("t1", 1), ("t1", 4));
    session
        .apply(Command::ToggleMark {
            mark: "bold".into(),
            href: None,
        })
        .unwrap();
    select(&mut session, ("t1", 0), ("t1", 1));
    session
        .apply(Command::ToggleMark {
            mark: "italic".into(),
            href: None,
        })
        .unwrap();

    session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"bulletList","id":"bl","content":[{"type":"listItem","id":"li1","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"A"}]},{"type":"bulletList","id":"n1","content":[{"type":"listItem","id":"li2","content":[{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"B"}]}]}]}]},{"type":"listItem","id":"li3","content":[{"type":"paragraph","id":"p3","content":[{"type":"text","id":"t3","text":"C"}]}]}]}]}"#,
    );
    caret(&mut session, "p3", 0);
    session.apply(Command::Indent).unwrap();
    caret(&mut session, "p2", 0);
    session.apply(Command::Outdent).unwrap();

    session = load(
        r##"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"# Hello"}]}]}"##,
    );
    caret(&mut session, "p1", 0);
    session
        .apply(Command::InsertText { text: "".into() })
        .unwrap();

    let _ = Mark::Bold;
}
