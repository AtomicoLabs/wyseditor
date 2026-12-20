use wys_codec::{doc_to_html, doc_to_markdown, html_to_doc, markdown_to_doc};
use wys_core::Node;

#[test]
fn markdown_image_and_caption_import() {
    let doc = markdown_to_doc("![Pier](assets/pier.jpg)\nAt dusk\n").unwrap();
    match &doc.content[0] {
        Node::Image { src, alt, caption, .. } => {
            assert_eq!(src, "assets/pier.jpg");
            assert_eq!(alt, "Pier");
            assert_eq!(caption, "At dusk");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn markdown_image_round_trip_keeps_src() {
    let doc = markdown_to_doc("![Pier](assets/pier.jpg)\nAt dusk\n").unwrap();
    let md = doc_to_markdown(&doc);
    let again = markdown_to_doc(&md).unwrap();
    match &again.content[0] {
        Node::Image { src, caption, .. } => {
            assert_eq!(src, "assets/pier.jpg");
            assert_eq!(caption, "At dusk");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn html_figure_round_trip() {
    let doc = html_to_doc(
        r#"<figure><img src="assets/pier.jpg" alt="Pier"><figcaption>At dusk</figcaption></figure>"#,
    )
    .unwrap();
    match &doc.content[0] {
        Node::Image { src, alt, caption, .. } => {
            assert_eq!(src, "assets/pier.jpg");
            assert_eq!(alt, "Pier");
            assert_eq!(caption, "At dusk");
        }
        other => panic!("{other:?}"),
    }
    let html = doc_to_html(&doc);
    assert!(html.contains("<figure>"));
    assert!(html.contains("<img"));
    assert!(html.contains("assets/pier.jpg"));
    assert!(html.contains("<figcaption>At dusk</figcaption>"));
}
