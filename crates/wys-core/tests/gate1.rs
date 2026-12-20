use wys_core::{validate, Command, Document, Mark, Node, Point, Selection, Session};

fn type_text(session: &mut Session, text: &str) {
    session
        .apply(Command::InsertText { text: text.into() })
        .unwrap();
}

#[test]
fn empty_doc_is_valid() {
    let session = Session::empty();
    validate(&session.doc).unwrap();
    assert_eq!(session.doc.content.len(), 1);
}

#[test]
fn delete_full_line_keeps_caret_on_that_line() {
    let mut session = Session::empty();
    type_text(&mut session, "Alpha");
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "Bravo");
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "Charlie");
    let block = &session.doc.content[1];
    let text_id = block.content()[0].id().to_string();
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: Point {
                    id: text_id.clone(),
                    offset: 0,
                },
                head: Point {
                    id: text_id,
                    offset: 5,
                },
            },
        })
        .unwrap();
    session.apply(Command::DeleteBackward).unwrap();
    assert_eq!(session.doc.content[1].plain_text(), "");
    assert_eq!(session.selection.head.id, session.doc.content[1].id());
    assert_eq!(session.selection.head.offset, 0);
}

#[test]
fn backspace_at_list_row_start_removes_the_row() {
    let mut session = Session::empty();
    type_text(&mut session, "One");
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "Two");
    session
        .apply(Command::SetBlock {
            block: "bulletList".into(),
            level: None,
        })
        .unwrap();
    let text_id = session.doc.content[1].content()[0].content()[0].content()[0]
        .id()
        .to_string();
    session
        .apply(Command::SetSelection {
            selection: Selection::caret(text_id, 0),
        })
        .unwrap();
    session.apply(Command::DeleteBackward).unwrap();
    assert_eq!(session.doc.content.len(), 2);
    assert!(matches!(session.doc.content[0], Node::Paragraph { .. }));
    assert!(matches!(session.doc.content[1], Node::Paragraph { .. }));
    assert_eq!(session.doc.content[0].plain_text(), "One");
    assert_eq!(session.doc.content[1].plain_text(), "Two");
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

#[test]
fn backspace_at_quote_start_unwraps_the_quote() {
    let mut session = Session::empty();
    type_text(&mut session, "Hello");
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "Said");
    session
        .apply(Command::SetBlock {
            block: "quote".into(),
            level: None,
        })
        .unwrap();
    caret_at_start(&mut session, 1);
    session.apply(Command::DeleteBackward).unwrap();
    assert_eq!(session.doc.content.len(), 2);
    assert!(matches!(session.doc.content[0], Node::Paragraph { .. }));
    assert!(matches!(session.doc.content[1], Node::Paragraph { .. }));
    assert_eq!(session.doc.content[0].plain_text(), "Hello");
    assert_eq!(session.doc.content[1].plain_text(), "Said");
}

#[test]
fn backspace_clears_an_empty_quote() {
    let mut session = Session::empty();
    type_text(&mut session, "Hello");
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "Said");
    session
        .apply(Command::SetBlock {
            block: "quote".into(),
            level: None,
        })
        .unwrap();
    for _ in 0..4 {
        session.apply(Command::DeleteBackward).unwrap();
    }
    session.apply(Command::DeleteBackward).unwrap();
    assert_eq!(session.doc.content.len(), 2);
    assert!(session.doc.content.iter().all(|node| matches!(node, Node::Paragraph { .. })));
    assert_eq!(session.doc.content[0].plain_text(), "Hello");
    assert_eq!(session.doc.content[1].plain_text(), "");
}

#[test]
fn backspace_at_heading_start_turns_it_into_a_paragraph() {
    let mut session = Session::empty();
    type_text(&mut session, "Hello");
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "Title");
    session
        .apply(Command::SetBlock {
            block: "heading".into(),
            level: Some(1),
        })
        .unwrap();
    caret_at_start(&mut session, 1);
    session.apply(Command::DeleteBackward).unwrap();
    assert_eq!(session.doc.content.len(), 2);
    assert!(matches!(session.doc.content[1], Node::Paragraph { .. }));
    assert_eq!(session.doc.content[0].plain_text(), "Hello");
    assert_eq!(session.doc.content[1].plain_text(), "Title");
}

#[test]
fn backspace_at_numbered_and_task_start_unwraps() {
    for block in ["orderedList", "taskList"] {
        let mut session = Session::empty();
        type_text(&mut session, "Hello");
        session.apply(Command::Split).unwrap();
        type_text(&mut session, "Item");
        session
            .apply(Command::SetBlock {
                block: block.into(),
                level: None,
            })
            .unwrap();
        caret_at_start(&mut session, 1);
        session.apply(Command::DeleteBackward).unwrap();
        assert_eq!(session.doc.content.len(), 2, "{block}");
        assert!(matches!(session.doc.content[1], Node::Paragraph { .. }), "{block}");
        assert_eq!(session.doc.content[1].plain_text(), "Item");
    }
}

#[test]
fn grapheme_backspace() {
    let mut session = Session::empty();
    type_text(&mut session, "Hi👋");
    session.apply(Command::DeleteBackward).unwrap();
    assert_eq!(session.doc.content[0].plain_text(), "Hi");
}

#[test]
fn return_in_heading_opens_paragraph() {
    let mut session = Session::empty();
    type_text(&mut session, "Title");
    session
        .apply(Command::SetBlock {
            block: "heading".into(),
            level: Some(2),
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    assert!(matches!(session.doc.content[0], Node::Heading { level: 2, .. }));
    assert!(matches!(session.doc.content[1], Node::Paragraph { .. }));
}

#[test]
fn return_in_list_opens_item() {
    let mut session = Session::empty();
    type_text(&mut session, "One");
    session
        .apply(Command::SetBlock {
            block: "bulletList".into(),
            level: None,
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    match &session.doc.content[0] {
        Node::BulletList { content, .. } => {
            assert_eq!(content.len(), 2);
            assert_eq!(content[0].plain_text(), "One");
            assert_eq!(content[1].plain_text(), "");
        }
        other => panic!("expected list, got {other:?}"),
    }
}

#[test]
fn empty_list_item_exits() {
    let mut session = Session::empty();
    session
        .apply(Command::SetBlock {
            block: "bulletList".into(),
            level: None,
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    assert!(matches!(session.doc.content[0], Node::Paragraph { .. }));
}

#[test]
fn nested_lists_two_levels() {
    let mut session = Session::empty();
    type_text(&mut session, "One");
    session
        .apply(Command::SetBlock {
            block: "bulletList".into(),
            level: None,
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    type_text(&mut session, "Two");
    session.apply(Command::Indent).unwrap();
    match &session.doc.content[0] {
        Node::BulletList { content, .. } => {
            assert_eq!(content.len(), 1);
            match &content[0] {
                Node::ListItem { content, .. } => {
                    assert!(content.iter().any(|n| matches!(n, Node::BulletList { .. })));
                }
                other => panic!("{other:?}"),
            }
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn bold_across_selection() {
    let mut session = Session::empty();
    type_text(&mut session, "Hello");
    let text_id = session.doc.content[0].content()[0].id().to_string();
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: Point {
                    id: text_id.clone(),
                    offset: 0,
                },
                head: Point {
                    id: text_id,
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
    match &session.doc.content[0].content()[0] {
        Node::Text { marks, text, .. } => {
            assert_eq!(text, "Hello");
            assert!(marks.contains(&Mark::Bold));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn font_mark() {
    let mut session = Session::empty();
    type_text(&mut session, "Hello");
    let text_id = session.doc.content[0].content()[0].id().to_string();
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: Point {
                    id: text_id.clone(),
                    offset: 0,
                },
                head: Point {
                    id: text_id,
                    offset: 5,
                },
            },
        })
        .unwrap();
    session
        .apply(Command::SetFont {
            family: Some("Georgia".into()),
            size: Some(18.0),
        })
        .unwrap();
    match &session.doc.content[0].content()[0] {
        Node::Text { marks, .. } => {
            assert!(marks.iter().any(|m| matches!(m, Mark::FontFamily { name } if name == "Georgia")));
            assert!(marks.iter().any(|m| matches!(m, Mark::FontSize { size } if (*size - 18.0).abs() < f32::EPSILON)));
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn markdown_heading_rule() {
    let mut session = Session::empty();
    type_text(&mut session, "# Title");
    match &session.doc.content[0] {
        Node::Heading { level: 1, content, .. } => {
            assert_eq!(content.iter().map(Node::plain_text).collect::<String>(), "Title");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn markdown_inline_bold() {
    let mut session = Session::empty();
    type_text(&mut session, "**Hello**");
    match &session.doc.content[0].content()[0] {
        Node::Text { text, marks, .. } => {
            assert_eq!(text, "Hello");
            assert!(marks.contains(&Mark::Bold));
        }
        other => panic!("{other:?} in {:?}", session.doc.content[0]),
    }
}

#[test]
fn paste_multiline() {
    let mut session = Session::empty();
    session
        .apply(Command::Paste {
            text: "One\nTwo".into(),
        })
        .unwrap();
    assert_eq!(session.doc.content.len(), 2);
    assert_eq!(session.doc.content[0].plain_text(), "One");
    assert_eq!(session.doc.content[1].plain_text(), "Two");
}

#[test]
fn typing_burst_is_one_undo() {
    let mut session = Session::empty();
    type_text(&mut session, "a");
    type_text(&mut session, "b");
    session.apply(Command::Undo).unwrap();
    assert_eq!(session.doc.content[0].plain_text(), "");
}

#[test]
fn undo_redo_restores_selection() {
    let mut session = Session::empty();
    type_text(&mut session, "Hi");
    let before = session.selection.clone();
    session.apply(Command::Split).unwrap();
    session.apply(Command::Undo).unwrap();
    assert_eq!(session.selection, before);
    session.apply(Command::Redo).unwrap();
    assert_eq!(session.doc.content.len(), 2);
}

#[test]
fn schema_rejects_duplicate_ids() {
    let mut doc = Document::empty();
    doc.content.push(Node::paragraph("p1"));
    assert!(validate(&doc).is_err());
}

#[test]
fn quote_and_link() {
    let mut session = Session::empty();
    type_text(&mut session, "> Said");
    assert!(matches!(session.doc.content[0], Node::Quote { .. }));
    let mut session = Session::empty();
    type_text(&mut session, "[slow](https://example.com)");
    let text = &session.doc.content[0].content()[0];
    match text {
        Node::Text { text, marks, .. } => {
            assert_eq!(text, "slow");
            assert!(marks.iter().any(|m| matches!(m, Mark::Link { href } if href == "https://example.com")));
        }
        other => panic!("{other:?} {:?}", session.doc),
    }
}
