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
fn session_public_paths_cover_instantiation() {
    let mut session = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p","content":[{"type":"text","id":"t","text":"Hi"}]}]}"#,
    );
    let _ = session.apply_json("{");
    let _ = Session::from_json("{");
    select(&mut session, ("t", 0), ("t", 2));
    session.apply(Command::InsertText { text: "Z".into() }).unwrap();
    session.apply(Command::DeleteBackward).unwrap();

    let mut atom = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"image","id":"img","src":"a.png","alt":"A","caption":""},{"type":"paragraph","id":"p","content":[{"type":"text","id":"t","text":"Hi"}]}]}"#,
    );
    caret(&mut atom, "img", 0);
    atom.apply(Command::InsertText { text: "A".into() }).unwrap();
    caret(&mut atom, "img", 1);
    atom.apply(Command::InsertText { text: "B".into() }).unwrap();
    caret(&mut atom, "img", 1);
    atom.apply(Command::Split).unwrap();
    caret(&mut atom, "img", 0);
    atom.apply(Command::DeleteBackward).unwrap();
    caret(&mut atom, "img", 1);
    atom.apply(Command::DeleteForward).unwrap();
    select(&mut atom, ("img", 0), ("img", 1));
    atom.apply(Command::DeleteForward).unwrap();
    select(&mut atom, ("img", 0), ("t", 1));
    atom.apply(Command::DeleteSelection).unwrap();

    let mut link = Session::empty();
    link.apply(Command::InsertText {
        text: "[lab](https://e.com)".into(),
    })
    .unwrap();

    let mut quote = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"quote","id":"q","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"A"}]},{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"B"}]}]}]}"#,
    );
    caret(&mut quote, "t2", 0);
    quote.apply(Command::DeleteBackward).unwrap();
    caret(&mut quote, "t1", 0);
    quote.apply(Command::DeleteBackward).unwrap();

    let mut heading = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"heading","id":"h","level":1,"content":[{"type":"text","id":"t","text":"Hi"}]}]}"#,
    );
    caret(&mut heading, "t", 0);
    heading.apply(Command::Join).unwrap();
    caret(&mut heading, "t", 1);
    heading.apply(Command::Split).unwrap();

    let mut empty_h = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"heading","id":"h","level":2,"content":[]},{"type":"horizontalRule","id":"hr"},{"type":"image","id":"img","src":"a.png","alt":"","caption":""},{"type":"opaque","id":"op","kind":"card","data":{}},{"type":"paragraph","id":"p","content":[{"type":"hardBreak","id":"br"},{"type":"text","id":"t","text":"Hi"}]}]}"#,
    );
    caret(&mut empty_h, "h", 0);
    empty_h.apply(Command::DeleteForward).unwrap();
    caret(&mut empty_h, "p", 0);
    empty_h.apply(Command::DeleteBackward).unwrap();

    let mut list = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"bulletList","id":"bl","content":[{"type":"listItem","id":"li1","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"A"}]}]},{"type":"listItem","id":"li2","content":[{"type":"paragraph","id":"p2","content":[]}]}]}]}"#,
    );
    caret(&mut list, "p2", 0);
    list.apply(Command::Split).unwrap();
    caret(&mut list, "t1", 0);
    list.apply(Command::Join).unwrap();
    list.apply(Command::Paste { text: "\n".into() }).unwrap();

    let mut tasks = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"taskList","id":"tl","content":[{"type":"taskItem","id":"ti1","checked":false,"content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"A"}]}]},{"type":"taskItem","id":"ti2","checked":false,"content":[{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"B"}]}]}]}]}"#,
    );
    caret(&mut tasks, "t2", 0);
    tasks.apply(Command::Indent).unwrap();
    tasks.apply(Command::Split).unwrap();

    let mut nested = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"bulletList","id":"bl","content":[{"type":"listItem","id":"li1","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"A"}]},{"type":"bulletList","id":"n1","content":[{"type":"listItem","id":"li2","content":[{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"B"}]}]}]}]},{"type":"listItem","id":"li3","content":[{"type":"paragraph","id":"p3","content":[{"type":"text","id":"t3","text":"C"}]}]}]}]}"#,
    );
    caret(&mut nested, "t3", 0);
    nested.apply(Command::Indent).unwrap();

    let mut font = Session::empty();
    font.apply(Command::SetFont {
        family: Some("Georgia".into()),
        size: None,
    })
    .unwrap();
    font.apply(Command::ToggleMark {
        mark: "bold".into(),
        href: None,
    })
    .unwrap();
    font.apply(Command::ToggleMark {
        mark: "bold".into(),
        href: None,
    })
    .unwrap();
    font.apply(Command::SetLink {
        href: Some("https://x".into()),
    })
    .unwrap();
    font.apply(Command::SetLink { href: None }).unwrap();

    let mut paste = Session::empty();
    paste.apply(Command::Paste { text: "Hi\n".into() }).unwrap();
    paste.apply(Command::PasteFragment { nodes: vec![] }).unwrap();
    let id = paste.doc.content[0].content()[0].id().to_string();
    select(&mut paste, (&id, 0), (&id, 1));
    paste
        .apply(Command::PasteFragment {
            nodes: vec![Node::paragraph("frag")],
        })
        .unwrap();

    let mut image_only = Session::new(Document {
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
    image_only
        .apply(Command::InsertImage {
            src: "b.png".into(),
            alt: String::new(),
            caption: String::new(),
        })
        .unwrap();
    caret(&mut image_only, "img", 0);
    image_only.apply(Command::Paste { text: "\n".into() }).unwrap();
    let mut first = Session::empty();
    first.apply(Command::Paste { text: "\n".into() }).unwrap();
    caret(&mut image_only, "img", 0);
    image_only.apply(Command::Indent).unwrap();
    image_only.apply(Command::Outdent).unwrap();
    image_only.apply(Command::SetBlock {
        block: "paragraph".into(),
        level: None,
    }).unwrap();
    image_only
        .apply(Command::PasteFragment {
            nodes: vec![Node::paragraph("x")],
        })
        .unwrap();

    let mut manuscript = Session::empty();
    manuscript
        .apply(Command::SetProfile {
            profile: "manuscript".into(),
        })
        .unwrap();
    manuscript
        .apply(Command::SetBlock {
            block: "taskList".into(),
            level: None,
        })
        .unwrap();
    manuscript
        .apply(Command::InsertText { text: "> ".into() })
        .unwrap();
    manuscript
        .apply(Command::InsertText { text: "*x*".into() })
        .unwrap();
    manuscript
        .apply(Command::InsertText { text: "`x`".into() })
        .unwrap();

    let mut marks = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p","content":[{"type":"text","id":"t1","text":"Hi","marks":[{"type":"bold"}]},{"type":"hardBreak","id":"br"},{"type":"text","id":"t2","text":"Yo"}]}]}"#,
    );
    caret(&mut marks, "br", 1);
    marks.apply(Command::InsertText { text: "!".into() }).unwrap();
    caret(&mut marks, "t2", 1);
    marks.apply(Command::InsertText { text: "?".into() }).unwrap();
    caret(&mut marks, "t1", 1);
    marks.apply(Command::InsertText { text: "X".into() }).unwrap();

    let mut hr = Session::empty();
    hr.apply(Command::InsertText { text: "---".into() }).unwrap();
    hr.apply(Command::InsertText { text: "# ".into() }).unwrap();

    let mut aside = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"aside","id":"a","content":[{"type":"paragraph","id":"p","content":[{"type":"text","id":"t","text":"Hi"}]}]}]}"#,
    );
    caret(&mut aside, "t", 0);
    aside.apply(Command::Outdent).unwrap();

    let mut two = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hi"}]},{"type":"horizontalRule","id":"hr"},{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"Yo"}]}]}"#,
    );
    select(&mut two, ("t1", 1), ("t2", 1));
    two.apply(Command::DeleteSelection).unwrap();
    select(&mut two, ("t2", 1), ("t1", 0));
    two.apply(Command::ToggleMark {
        mark: "italic".into(),
        href: None,
    })
    .unwrap();
    two.apply(Command::SetFont {
        family: Some("Georgia".into()),
        size: Some(14.0),
    })
    .unwrap();
    two.apply(Command::SetLink {
        href: Some("https://x".into()),
    })
    .unwrap();

    let mut mid = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p","content":[{"type":"text","id":"t","text":"Hi"}]}]}"#,
    );
    mid.apply(Command::ToggleMark {
        mark: "bold".into(),
        href: None,
    })
    .unwrap();
    caret(&mut mid, "t", 1);
    mid.apply(Command::InsertText { text: "X".into() }).unwrap();

    let mut empty_item = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"orderedList","id":"ol","start":1,"content":[{"type":"listItem","id":"li","content":[{"type":"paragraph","id":"p","content":[]}]}]}]}"#,
    );
    caret(&mut empty_item, "p", 0);
    empty_item.apply(Command::Paste { text: "\n".into() }).unwrap();

    let mut after_image = load(
        r#"{"type":"doc","id":"doc","content":[{"type":"image","id":"img","src":"a.png","alt":"","caption":""},{"type":"paragraph","id":"p","content":[{"type":"text","id":"t","text":"Hi"}]}]}"#,
    );
    caret(&mut after_image, "t", 0);
    after_image.apply(Command::Join).unwrap();

    let mut first = Session::empty();
    first.apply(Command::Join).unwrap();

    let mut italic = Session::empty();
    italic
        .apply(Command::InsertText { text: "*x*".into() })
        .unwrap();

    let _ = Mark::Bold;
}
