use wys_codec::{doc_to_html, doc_to_markdown, markdown_to_doc};
use wys_core::{validate, Node};

#[test]
fn gate2() {
    let doc = markdown_to_doc("# Title\n\nHello **world**\n").unwrap();
    validate(&doc).unwrap();
    assert!(matches!(doc.content[0], Node::Heading { .. }));
    let md = doc_to_markdown(&doc);
    let again = markdown_to_doc(&md).unwrap();
    assert_eq!(
        doc.content.iter().map(Node::plain_text).collect::<Vec<_>>(),
        again.content.iter().map(Node::plain_text).collect::<Vec<_>>()
    );
    assert!(doc_to_html(&doc).contains("<h1>"));
}
