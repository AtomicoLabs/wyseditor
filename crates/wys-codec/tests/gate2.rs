use wys_codec::{doc_to_ghost, doc_to_html, doc_to_json, doc_to_markdown, ghost_to_doc, html_to_doc, markdown_to_doc};
use wys_core::{validate, Document, Node, Session, Command};

fn plain(doc: &Document) -> String {
    doc.content.iter().map(Node::plain_text).collect::<Vec<_>>().join("\n")
}

#[test]
fn json_round_trip() {
    let mut session = Session::empty();
    session.apply(Command::InsertText { text: "Hello".into() }).unwrap();
    let json = doc_to_json(&session.doc).unwrap();
    let again = wys_codec::doc_from_json(&json).unwrap();
    assert_eq!(session.doc, again);
}

#[test]
fn markdown_heading_list_quote() {
    let doc = markdown_to_doc("# Title\n\n> Said\n\n- One\n- Two\n").unwrap();
    assert!(matches!(doc.content[0], Node::Heading { level: 1, .. }));
    assert!(doc.content.iter().any(|n| matches!(n, Node::Quote { .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::BulletList { .. })));
    let md = doc_to_markdown(&doc);
    let again = markdown_to_doc(&md).unwrap();
    assert_eq!(plain(&doc), plain(&again));
}

#[test]
fn markdown_marks_and_link() {
    let doc = markdown_to_doc("A **bold** and [slow](https://example.com)\n").unwrap();
    let html = doc_to_html(&doc);
    assert!(html.contains("<strong>bold</strong>"));
    assert!(html.contains("https://example.com"));
}

#[test]
fn html_round_trip_subset() {
    let doc = html_to_doc("<h2>Title</h2><p>Hello <strong>bold</strong></p><ul><li>One</li></ul>").unwrap();
    validate(&doc).unwrap();
    let html = doc_to_html(&doc);
    let again = html_to_doc(&html).unwrap();
    assert_eq!(plain(&doc), plain(&again));
}

#[test]
fn html_unknown_becomes_opaque() {
    let doc = html_to_doc("<p>Hello</p><custom-widget></custom-widget>").unwrap();
    assert!(doc.content.iter().any(|n| matches!(n, Node::Opaque { .. })));
    let html = doc_to_html(&doc);
    assert!(html.contains("custom-widget"));
}

#[test]
fn ghost_round_trip_paragraph() {
    let lexical = r#"{"root":{"children":[{"children":[{"detail":0,"format":1,"mode":"normal","style":"","text":"Hello","type":"extended-text","version":1}],"direction":null,"format":"","indent":0,"type":"paragraph","version":1}],"direction":null,"format":"","indent":0,"type":"root","version":1}}"#;
    let doc = ghost_to_doc(lexical).unwrap();
    assert_eq!(plain(&doc), "Hello");
    let encoded = doc_to_ghost(&doc).unwrap();
    let again = ghost_to_doc(&encoded).unwrap();
    assert_eq!(plain(&doc), plain(&again));
}

#[test]
fn ghost_preserves_unknown_card() {
    let lexical = r#"{"root":{"children":[{"type":"nft","version":1,"token":"abc"}],"direction":null,"format":"","indent":0,"type":"root","version":1}}"#;
    let doc = ghost_to_doc(lexical).unwrap();
    assert!(matches!(doc.content[0], Node::Opaque { .. }));
    let encoded = doc_to_ghost(&doc).unwrap();
    assert!(encoded.contains("nft"));
    assert!(encoded.contains("abc"));
}

#[test]
fn junk_markdown_does_not_panic() {
    let _ = markdown_to_doc("<<<>>> ** [");
    let _ = html_to_doc("<<<>>>");
    let _ = ghost_to_doc("{");
}
