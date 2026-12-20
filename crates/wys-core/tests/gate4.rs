use wys_core::{builtin_plugins, validate, Command, Node, Session};

#[test]
fn gate4() {
    let plugins = builtin_plugins();
    assert_eq!(plugins.len(), 2);

    let mut session = Session::empty();
    session.apply(Command::InsertText { text: "Todo".into() }).unwrap();
    session
        .apply(Command::SetBlock {
            block: "taskList".into(),
            level: None,
        })
        .unwrap();
    validate(&session.doc).unwrap();
    assert!(matches!(session.doc.content[0], Node::TaskList { .. }));
    session.apply(Command::ToggleTask).unwrap();
    match &session.doc.content[0] {
        Node::TaskList { content, .. } => match &content[0] {
            Node::TaskItem { checked, .. } => assert!(*checked),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }
    let md = plugins[0].markdown(&session.doc.content[0]).unwrap();
    assert!(md.contains("[x]"));

    session
        .apply(Command::InsertImage {
            src: "https://cdn.example/a.jpg".into(),
            alt: "Pier".into(),
            caption: "North pier".into(),
        })
        .unwrap();
    validate(&session.doc).unwrap();
    let image = find_image(&session.doc.content).expect("image");
    let html = plugins[1].html(image).unwrap();
    assert!(html.contains("cdn.example"));
}

fn find_image(nodes: &[Node]) -> Option<&Node> {
    for node in nodes {
        if matches!(node, Node::Image { .. }) {
            return Some(node);
        }
        if let Some(found) = find_image(node.content()) {
            return Some(found);
        }
    }
    None
}

#[test]
fn unknown_plugin_node_round_trips_as_opaque() {
    let json = r#"{"type":"doc","id":"doc","content":[{"type":"widget","id":"w1","kind":"widget","data":{"type":"widget","foo":1}},{"type":"paragraph","id":"p1","content":[]}]}"#;
    let doc = wys_core::parse_document_value(serde_json::from_str(json).unwrap()).unwrap();
    assert!(matches!(doc.content[0], Node::Opaque { .. }));
}
