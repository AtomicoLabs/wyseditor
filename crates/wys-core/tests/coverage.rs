use wys_core::{
    builtin_plugins, empty_document, grapheme_count, parse_document_value, parse_node_value,
    selection_inside,
    split_graphemes, validate, BlockKind, Command, Document, ImagePlugin, Mark, Node, Plugin, Point,
    Selection, Session, TaskListPlugin,
};

fn type_text(session: &mut Session, text: &str) {
    session
        .apply(Command::InsertText { text: text.into() })
        .unwrap();
}

fn first_text_id(session: &Session) -> String {
    fn walk(nodes: &[Node]) -> Option<String> {
        for node in nodes {
            if matches!(node, Node::Text { .. }) {
                return Some(node.id().to_string());
            }
            if let Some(id) = walk(node.content()) {
                return Some(id);
            }
        }
        None
    }
    walk(&session.doc.content).unwrap_or_else(|| session.doc.content[0].id().to_string())
}

fn caret_end(session: &mut Session) {
    let id = first_text_id(session);
    let offset = session
        .doc
        .content
        .iter()
        .map(Node::plain_text)
        .collect::<String>()
        .chars()
        .count();
    let _ = offset;
    if let Some(Node::Text { text, .. }) = find_text(&session.doc.content) {
        session
            .apply(Command::MoveCaret {
                point: Point {
                    id,
                    offset: grapheme_count(text),
                },
            })
            .unwrap();
    }
}

fn find_text(nodes: &[Node]) -> Option<&Node> {
    for node in nodes {
        if matches!(node, Node::Text { .. }) {
            return Some(node);
        }
        if let Some(found) = find_text(node.content()) {
            return Some(found);
        }
    }
    None
}

#[test]
fn public_helpers_and_parsers() {
    let doc = empty_document();
    assert_eq!(doc.content.len(), 1);
    assert!(!doc.to_json_pretty().is_empty());
    assert_eq!(split_graphemes("a👍").len(), 2);
    assert_eq!(Command::parse_mark("bold", None), Some(Mark::Bold));
    assert_eq!(Command::parse_mark("italic", None), Some(Mark::Italic));
    assert_eq!(Command::parse_mark("underline", None), Some(Mark::Underline));
    assert_eq!(Command::parse_mark("strike", None), Some(Mark::Strike));
    assert_eq!(Command::parse_mark("code", None), Some(Mark::Code));
    assert_eq!(
        Command::parse_mark("link", Some("https://e.com".into())),
        Some(Mark::Link {
            href: "https://e.com".into()
        })
    );
    assert_eq!(Command::parse_mark("nope", None), None);
    assert_eq!(Command::parse_block("paragraph", None), Some(BlockKind::Paragraph));
    assert_eq!(Command::parse_block("heading", Some(2)), Some(BlockKind::Heading(2)));
    assert_eq!(Command::parse_block("quote", None), Some(BlockKind::Quote));
    assert_eq!(Command::parse_block("aside", None), Some(BlockKind::Aside));
    assert_eq!(Command::parse_block("bulletList", None), Some(BlockKind::BulletList));
    assert_eq!(Command::parse_block("orderedList", None), Some(BlockKind::OrderedList));
    assert_eq!(Command::parse_block("taskList", None), Some(BlockKind::TaskList));
    assert_eq!(Command::parse_block("h4", None), Some(BlockKind::Heading(4)));
    assert_eq!(Command::parse_block("h9", None), None);
    assert_eq!(Command::parse_block("hx", None), None);
    assert_eq!(Command::parse_block("nope", None), None);
}

#[test]
fn model_ids_marks_and_parse_errors() {
    let nodes = vec![
        Node::paragraph("p"),
        Node::Heading {
            id: "h".into(),
            level: 1,
            content: vec![],
            attrs: Default::default(),
        },
        Node::Quote {
            id: "q".into(),
            content: vec![],
            attrs: Default::default(),
        },
        Node::Aside {
            id: "a".into(),
            content: vec![],
            attrs: Default::default(),
        },
        Node::BulletList {
            id: "b".into(),
            content: vec![],
            attrs: Default::default(),
        },
        Node::OrderedList {
            id: "o".into(),
            start: 1,
            content: vec![],
            attrs: Default::default(),
        },
        Node::ListItem {
            id: "li".into(),
            content: vec![],
            attrs: Default::default(),
        },
        Node::text("t", "Hi", vec![Mark::Bold]),
        Node::HardBreak { id: "br".into() },
        Node::HorizontalRule {
            id: "hr".into(),
            attrs: Default::default(),
        },
        Node::TaskList {
            id: "tl".into(),
            content: vec![],
            attrs: Default::default(),
        },
        Node::TaskItem {
            id: "ti".into(),
            checked: false,
            content: vec![],
            attrs: Default::default(),
        },
        Node::Image {
            id: "img".into(),
            src: "a.png".into(),
            alt: "A".into(),
            caption: String::new(),
            attrs: Default::default(),
        },
        Node::Opaque {
            id: "op".into(),
            kind: "nft".into(),
            data: serde_json::json!({"type":"nft"}),
        },
    ];
    for mut node in nodes {
        assert!(!node.id().is_empty());
        let _ = node.is_block();
        let _ = node.is_inline();
        let _ = node.is_textblock();
        let _ = node.marks();
        let _ = node.caret_len();
        let _ = node.plain_text();
        let _ = node.content();
        let _ = node.content_mut();
        node.set_id(format!("{}x", node.id()));
        let mut ids = wys_core::IdGen::new();
        node.observe_ids(&mut ids);
    }
    for mark in [
        Mark::Bold,
        Mark::Italic,
        Mark::Underline,
        Mark::Strike,
        Mark::Code,
        Mark::Link { href: "h".into() },
        Mark::FontFamily { name: "G".into() },
        Mark::FontSize { size: 12.0 },
    ] {
        assert!(!mark.key().is_empty());
        assert!(mark.same_kind(&mark));
    }
    assert!(parse_document_value(serde_json::json!([])).is_err());
    assert!(parse_document_value(serde_json::json!({"type":"nope"})).is_err());
    assert!(parse_document_value(serde_json::json!({"type":"doc","content":{}})).is_err());
    assert!(parse_document_value(serde_json::json!({"type":"doc","content":[{}]})).is_err());
    assert!(parse_node_value(&serde_json::json!(1)).is_err());
    assert!(parse_node_value(&serde_json::json!({"id":"x"})).is_err());
    assert!(parse_node_value(&serde_json::json!({"type":"paragraph","id":1})).is_err());
    let empty = parse_document_value(serde_json::json!({"type":"doc"})).unwrap();
    assert!(empty.content.is_empty());
    let ordered: Document = serde_json::from_str(
        r#"{"type":"doc","id":"doc","content":[{"type":"orderedList","id":"ol","content":[{"type":"listItem","id":"li","content":[{"type":"paragraph","id":"p","content":[]}]}]}]}"#,
    )
    .unwrap();
    match &ordered.content[0] {
        Node::OrderedList { start, .. } => assert_eq!(*start, 1),
        other => panic!("{other:?}"),
    }
    assert!(Document::from_json("{").is_err());
    assert!(Session::from_json("{").is_err());
}

#[test]
fn schema_rejects_invalid_documents() {
    let mut doc = Document::empty();
    doc.kind = "nope".into();
    assert!(validate(&doc).is_err());
    doc = Document::empty();
    doc.id.clear();
    assert!(validate(&doc).is_err());
    doc = Document {
        kind: "doc".into(),
        id: "doc".into(),
        content: vec![],
    };
    assert!(validate(&doc).is_err());
    doc = Document::empty();
    doc.content[0].set_id(String::new());
    assert!(validate(&doc).is_err());
    doc = Document {
        kind: "doc".into(),
        id: "doc".into(),
        content: vec![Node::Heading {
            id: "h".into(),
            level: 9,
            content: vec![],
            attrs: Default::default(),
        }],
    };
    assert!(validate(&doc).is_err());
    for node in [
        Node::Quote {
            id: "q".into(),
            content: vec![],
            attrs: Default::default(),
        },
        Node::Aside {
            id: "a".into(),
            content: vec![],
            attrs: Default::default(),
        },
        Node::BulletList {
            id: "b".into(),
            content: vec![],
            attrs: Default::default(),
        },
        Node::TaskList {
            id: "t".into(),
            content: vec![],
            attrs: Default::default(),
        },
        Node::Quote {
            id: "qbad".into(),
            content: vec![Node::ListItem {
                id: "qli".into(),
                content: vec![Node::paragraph("qp")],
                attrs: Default::default(),
            }],
            attrs: Default::default(),
        },
        Node::Aside {
            id: "abad".into(),
            content: vec![Node::TaskItem {
                id: "ati".into(),
                checked: false,
                content: vec![Node::paragraph("ap")],
                attrs: Default::default(),
            }],
            attrs: Default::default(),
        },
        Node::BulletList {
            id: "bbad".into(),
            content: vec![Node::ListItem {
                id: "bli".into(),
                content: vec![Node::Quote {
                    id: "bq".into(),
                    content: vec![],
                    attrs: Default::default(),
                }],
                attrs: Default::default(),
            }],
            attrs: Default::default(),
        },
        Node::TaskList {
            id: "tbad".into(),
            content: vec![Node::TaskItem {
                id: "tti".into(),
                checked: false,
                content: vec![Node::Quote {
                    id: "tq".into(),
                    content: vec![],
                    attrs: Default::default(),
                }],
                attrs: Default::default(),
            }],
            attrs: Default::default(),
        },
        Node::ListItem {
            id: "li".into(),
            content: vec![Node::paragraph("p")],
            attrs: Default::default(),
        },
        Node::text("t", "x", vec![]),
    ] {
        doc = Document {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![node],
        };
        assert!(validate(&doc).is_err());
    }
    doc = Document {
        kind: "doc".into(),
        id: "doc".into(),
        content: vec![Node::BulletList {
            id: "b".into(),
            content: vec![Node::ListItem {
                id: "li".into(),
                content: vec![],
                attrs: Default::default(),
            }],
            attrs: Default::default(),
        }],
    };
    assert!(validate(&doc).is_err());
    doc = Document {
        kind: "doc".into(),
        id: "doc".into(),
        content: vec![Node::TaskList {
            id: "t".into(),
            content: vec![Node::TaskItem {
                id: "ti".into(),
                checked: false,
                content: vec![],
                attrs: Default::default(),
            }],
            attrs: Default::default(),
        }],
    };
    assert!(validate(&doc).is_err());
    doc = Document {
        kind: "doc".into(),
        id: "doc".into(),
        content: vec![Node::Paragraph {
            id: "p".into(),
            content: vec![Node::text("t", "", vec![])],
            attrs: Default::default(),
        }],
    };
    assert!(validate(&doc).is_err());
    doc = Document {
        kind: "doc".into(),
        id: "doc".into(),
        content: vec![Node::Paragraph {
            id: "p".into(),
            content: vec![Node::paragraph("inner")],
            attrs: Default::default(),
        }],
    };
    assert!(validate(&doc).is_err());
    for marks in [
        vec![Mark::Link { href: String::new() }],
        vec![Mark::FontFamily { name: String::new() }],
        vec![Mark::FontSize { size: 0.0 }],
        vec![Mark::Bold, Mark::Bold],
    ] {
        doc = Document {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![Node::Paragraph {
                id: "p".into(),
                content: vec![Node::text("t", "x", marks)],
                attrs: Default::default(),
            }],
        };
        assert!(validate(&doc).is_err());
    }
    doc = Document::empty();
    let dup = doc.content[0].id().to_string();
    let mut second = doc.content[0].clone();
    second.set_id(dup);
    doc.content.push(second);
    assert!(validate(&doc).is_err());
    assert!(selection_inside(&Document::empty(), "doc", 0));
    assert!(!selection_inside(&Document::empty(), "doc", 1));
    assert!(!selection_inside(&Document::empty(), "missing", 0));
    let session = Session::empty();
    assert!(selection_inside(&session.doc, session.doc.content[0].id(), 0));
}

#[test]
fn plugins_render_and_ignore_other_nodes() {
    let plugins = builtin_plugins();
    assert_eq!(plugins[0].id(), "taskList");
    assert_eq!(plugins[0].node_types(), &["taskList", "taskItem"]);
    assert_eq!(plugins[1].id(), "image");
    assert_eq!(plugins[1].node_types(), &["image"]);
    let para = Node::paragraph("p");
    assert!(TaskListPlugin.markdown(&para).is_none());
    assert!(TaskListPlugin.html(&para).is_none());
    assert!(ImagePlugin.markdown(&para).is_none());
    assert!(ImagePlugin.html(&para).is_none());
    let tasks = Node::TaskList {
        id: "tl".into(),
        content: vec![
            Node::TaskItem {
                id: "a".into(),
                checked: false,
                content: vec![Node::Paragraph {
                    id: "p1".into(),
                    content: vec![Node::text("t1", "Todo", vec![])],
                    attrs: Default::default(),
                }],
                attrs: Default::default(),
            },
            Node::TaskItem {
                id: "b".into(),
                checked: true,
                content: vec![Node::Paragraph {
                    id: "p2".into(),
                    content: vec![Node::text("t2", "Done", vec![])],
                    attrs: Default::default(),
                }],
                attrs: Default::default(),
            },
            Node::paragraph("skip"),
        ],
        attrs: Default::default(),
    };
    assert!(TaskListPlugin.markdown(&tasks).unwrap().contains("[x]"));
    assert!(TaskListPlugin.html(&tasks).unwrap().contains("[ ]"));
    let image = Node::Image {
        id: "img".into(),
        src: "a.png".into(),
        alt: "A".into(),
        caption: String::new(),
        attrs: Default::default(),
    };
    assert_eq!(ImagePlugin.markdown(&image).unwrap(), "![A](a.png)");
    let captioned = Node::Image {
        id: "img2".into(),
        src: "a.png".into(),
        alt: "A".into(),
        caption: "Cap".into(),
        attrs: Default::default(),
    };
    assert!(ImagePlugin.markdown(&captioned).unwrap().contains("Cap"));
    assert!(ImagePlugin.html(&image).unwrap().contains("a.png"));
}

#[test]
fn session_commands_cover_editing_paths() {
    let mut session = Session::empty();
    assert!(session.apply_json("{").is_err());
    session.apply(Command::InsertText { text: String::new() }).unwrap();
    type_text(&mut session, "Hello");
    type_text(&mut session, " world");
    session.apply(Command::BreakUndoGroup).unwrap();
    session
        .apply(Command::ReplaceText {
            text: "Hi".into(),
        })
        .unwrap();
    session.apply(Command::Undo).unwrap();
    session.apply(Command::Redo).unwrap();
    session.apply(Command::Undo).unwrap();
    session.apply(Command::Undo).unwrap();

    session = Session::empty();
    type_text(&mut session, "Hello");
    let text_id = first_text_id(&session);
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: Point {
                    id: text_id.clone(),
                    offset: 0,
                },
                head: Point {
                    id: text_id.clone(),
                    offset: 5,
                },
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
        .apply(Command::ToggleMark {
            mark: "italic".into(),
            href: None,
        })
        .unwrap();
    session
        .apply(Command::ToggleMark {
            mark: "underline".into(),
            href: None,
        })
        .unwrap();
    session
        .apply(Command::ToggleMark {
            mark: "strike".into(),
            href: None,
        })
        .unwrap();
    session
        .apply(Command::ToggleMark {
            mark: "code".into(),
            href: None,
        })
        .unwrap();
    session
        .apply(Command::ToggleMark {
            mark: "link".into(),
            href: Some("https://e.com".into()),
        })
        .unwrap();
    session
        .apply(Command::SetFont {
            family: Some("Georgia".into()),
            size: Some(16.0),
        })
        .unwrap();
    session
        .apply(Command::SetLink {
            href: Some("https://e.com".into()),
        })
        .unwrap();
    session.apply(Command::SetLink { href: None }).unwrap();
    session.apply(Command::DeleteSelection).unwrap();

    session = Session::empty();
    type_text(&mut session, "Hello");
    caret_end(&mut session);
    session.apply(Command::DeleteBackward).unwrap();
    session.apply(Command::DeleteForward).unwrap();
    session
        .apply(Command::MoveCaret {
            point: Point {
                id: session.doc.content[0].id().to_string(),
                offset: 0,
            },
        })
        .unwrap();
    session.apply(Command::DeleteForward).unwrap();
    session.apply(Command::Join).unwrap();

    session = Session::empty();
    type_text(&mut session, "One");
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "Two");
    session
        .apply(Command::SetBlock {
            block: "heading".into(),
            level: Some(2),
        })
        .unwrap();
    session.apply(Command::Join).unwrap();
    session
        .apply(Command::SetBlock {
            block: "h3".into(),
            level: None,
        })
        .unwrap();
    session
        .apply(Command::SetBlock {
            block: "paragraph".into(),
            level: None,
        })
        .unwrap();
    session
        .apply(Command::SetBlock {
            block: "quote".into(),
            level: None,
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "More");
    session
        .apply(Command::MoveCaret {
            point: Point {
                id: session.selection.head.id.clone(),
                offset: 0,
            },
        })
        .unwrap();
    session.apply(Command::Join).unwrap();
    session
        .apply(Command::SetBlock {
            block: "aside".into(),
            level: None,
        })
        .unwrap();
    session
        .apply(Command::SetBlock {
            block: "bulletList".into(),
            level: None,
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "Item");
    session.apply(Command::Indent).unwrap();
    session.apply(Command::Outdent).unwrap();
    session.apply(Command::Join).unwrap();
    session
        .apply(Command::SetBlock {
            block: "orderedList".into(),
            level: None,
        })
        .unwrap();
    session
        .apply(Command::SetBlock {
            block: "taskList".into(),
            level: None,
        })
        .unwrap();
    session.apply(Command::ToggleTask).unwrap();
    assert!(session
        .apply(Command::SetBlock {
            block: "nope".into(),
            level: None,
        })
        .is_err());
    assert!(session
        .apply(Command::ToggleMark {
            mark: "nope".into(),
            href: None,
        })
        .is_err());

    session = Session::empty();
    session
        .apply(Command::SetProfile {
            profile: "manuscript".into(),
        })
        .unwrap();
    type_text(&mut session, "[ ] todo");
    session
        .apply(Command::SetBlock {
            block: "taskList".into(),
            level: None,
        })
        .unwrap();
    session
        .apply(Command::ToggleMark {
            mark: "underline".into(),
            href: None,
        })
        .unwrap();
    session
        .apply(Command::ToggleMark {
            mark: "code".into(),
            href: None,
        })
        .unwrap();
    session
        .apply(Command::SetFont {
            family: Some("Georgia".into()),
            size: Some(12.0),
        })
        .unwrap();
    session.apply(Command::ToggleTask).unwrap();
    session
        .apply(Command::SetProfile {
            profile: "standard".into(),
        })
        .unwrap();

    session = Session::empty();
    type_text(&mut session, "# Title");
    session = Session::empty();
    type_text(&mut session, "## Two");
    session = Session::empty();
    type_text(&mut session, "### Three");
    session = Session::empty();
    type_text(&mut session, "#### Four");
    session = Session::empty();
    type_text(&mut session, "##### Five");
    session = Session::empty();
    type_text(&mut session, "###### Six");
    session = Session::empty();
    type_text(&mut session, "> Quote");
    session = Session::empty();
    type_text(&mut session, ">> Aside");
    session = Session::empty();
    type_text(&mut session, "- item");
    session = Session::empty();
    type_text(&mut session, "* item");
    session = Session::empty();
    type_text(&mut session, "1. item");
    session = Session::empty();
    type_text(&mut session, "[ ] todo");
    session = Session::empty();
    type_text(&mut session, "[x] done");
    session = Session::empty();
    type_text(&mut session, "---");
    session = Session::empty();
    type_text(&mut session, "***");
    session = Session::empty();
    type_text(&mut session, "**bold**");
    session = Session::empty();
    type_text(&mut session, "*em*");
    session = Session::empty();
    type_text(&mut session, "~~no~~");
    session = Session::empty();
    type_text(&mut session, "`code`");
    session = Session::empty();
    type_text(&mut session, "[slow](https://e.com)");

    session = Session::empty();
    type_text(&mut session, "Hello");
    session
        .apply(Command::Paste {
            text: "A\nB\n".into(),
        })
        .unwrap();
    session
        .apply(Command::InsertText {
            text: "X\nY".into(),
        })
        .unwrap();
    session
        .apply(Command::PasteFragment { nodes: vec![] })
        .unwrap();
    session
        .apply(Command::PasteFragment {
            nodes: vec![Node::paragraph("paste")],
        })
        .unwrap();

    session = Session::empty();
    session
        .apply(Command::InsertImage {
            src: "a.png".into(),
            alt: "A".into(),
            caption: "Cap".into(),
        })
        .unwrap();
    let image_id = session
        .doc
        .content
        .iter()
        .find(|n| matches!(n, Node::Image { .. }))
        .unwrap()
        .id()
        .to_string();
    session
        .apply(Command::MoveCaret {
            point: Point {
                id: image_id.clone(),
                offset: 0,
            },
        })
        .unwrap();
    type_text(&mut session, "Before");
    session
        .apply(Command::MoveCaret {
            point: Point {
                id: image_id.clone(),
                offset: 1,
            },
        })
        .unwrap();
    type_text(&mut session, "After");
    session
        .apply(Command::MoveCaret {
            point: Point {
                id: image_id.clone(),
                offset: 1,
            },
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    session
        .apply(Command::MoveCaret {
            point: Point {
                id: image_id.clone(),
                offset: 0,
            },
        })
        .unwrap();
    session.apply(Command::DeleteBackward).unwrap();
    session
        .apply(Command::MoveCaret {
            point: Point {
                id: image_id.clone(),
                offset: 1,
            },
        })
        .unwrap();
    session.apply(Command::DeleteBackward).unwrap();
    session
        .apply(Command::InsertImage {
            src: "b.png".into(),
            alt: "B".into(),
            caption: String::new(),
        })
        .unwrap();
    let image_id = session
        .doc
        .content
        .iter()
        .find(|n| matches!(n, Node::Image { .. }))
        .unwrap()
        .id()
        .to_string();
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
    session.apply(Command::DeleteSelection).unwrap();

    session = Session::empty();
    type_text(&mut session, "Hello");
    let text_id = first_text_id(&session);
    session
        .apply(Command::ToggleMark {
            mark: "bold".into(),
            href: None,
        })
        .unwrap();
    type_text(&mut session, "!");
    session
        .apply(Command::SetFont {
            family: Some("Georgia".into()),
            size: None,
        })
        .unwrap();
    session
        .apply(Command::SetLink {
            href: Some("https://e.com".into()),
        })
        .unwrap();
    type_text(&mut session, "?");
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: Point {
                    id: text_id,
                    offset: 0,
                },
                head: Point {
                    id: session.doc.content[0].id().to_string(),
                    offset: 1,
                },
            },
        })
        .unwrap();
    session
        .apply(Command::ToggleMark {
            mark: "bold".into(),
            href: None,
        })
        .unwrap();

    session = Session::empty();
    type_text(&mut session, "Alpha");
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "Bravo");
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "Charlie");
    let first = first_text_id(&session);
    let last = session.doc.content[2].content()[0].id().to_string();
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: Point { id: first, offset: 1 },
                head: Point { id: last, offset: 2 },
            },
        })
        .unwrap();
    session.apply(Command::DeleteSelection).unwrap();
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
        .apply(Command::ToggleMark {
            mark: "italic".into(),
            href: None,
        })
        .unwrap();

    let from_json = Session::from_json(
        r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hi"}]}]}"#,
    )
    .unwrap();
    assert_eq!(from_json.doc.content[0].plain_text(), "Hi");
}

#[test]
fn schema_public_paths_cover_instantiation() {
    let quote = Document {
        kind: "doc".into(),
        id: "doc".into(),
        content: vec![Node::Quote {
            id: "q".into(),
            content: vec![Node::paragraph("p")],
            attrs: Default::default(),
        }],
    };
    assert!(validate(&quote).is_ok());
    assert!(selection_inside(&quote, "q", 0));
    assert!(!selection_inside(&quote, "q", 1));
    let _ = validate(&Document {
        kind: "doc".into(),
        id: "doc".into(),
        content: vec![Node::ListItem {
            id: "li".into(),
            content: vec![Node::paragraph("p")],
            attrs: Default::default(),
        }],
    });
    let _ = validate(&Document {
        kind: "doc".into(),
        id: "doc".into(),
        content: vec![Node::Paragraph {
            id: "p".into(),
            content: vec![Node::text("t", "", vec![])],
            attrs: Default::default(),
        }],
    });
}
