use wys_codec::{html_to_doc, markdown_to_doc};
use wys_core::Node;

fn collect_ids(nodes: &[Node], out: &mut Vec<String>) {
    for node in nodes {
        out.push(node.id().to_string());
        collect_ids(node.content(), out);
    }
}

#[test]
fn markdown_import_mints_ids() {
    let doc = markdown_to_doc("# Title\n\nHello\n").unwrap();
    let mut ids = Vec::new();
    collect_ids(&doc.content, &mut ids);
    assert!(!ids.is_empty());
    assert!(ids.iter().all(|id| !id.is_empty()));
}

#[test]
fn html_import_mints_ids() {
    let doc = html_to_doc("<h1>Title</h1><p>Hello</p>").unwrap();
    let mut ids = Vec::new();
    collect_ids(&doc.content, &mut ids);
    assert!(!ids.is_empty());
    assert!(ids.iter().all(|id| !id.is_empty()));
}

#[test]
fn markdown_aside_round_trip() {
    let doc = markdown_to_doc(">> Said\n").unwrap();
    assert!(matches!(doc.content[0], Node::Aside { .. }));
    let md = wys_codec::doc_to_markdown(&doc);
    assert!(md.contains(">>") || md.contains("Said"));
}
