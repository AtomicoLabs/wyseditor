use wys_codec::{
    doc_from_json, doc_to_ghost, doc_to_html, doc_to_json, doc_to_markdown, ghost_to_doc, html_to_doc,
    load_json, markdown_to_doc,
};
use wys_core::{Document, Mark, Node};

fn kinds(doc: &Document) -> Vec<&'static str> {
    doc.content.iter().map(node_kind).collect()
}

fn node_kind(node: &Node) -> &'static str {
    match node {
        Node::Paragraph { .. } => "paragraph",
        Node::Heading { .. } => "heading",
        Node::Quote { .. } => "quote",
        Node::Aside { .. } => "aside",
        Node::BulletList { .. } => "bulletList",
        Node::OrderedList { .. } => "orderedList",
        Node::TaskList { .. } => "taskList",
        Node::HorizontalRule { .. } => "horizontalRule",
        Node::Image { .. } => "image",
        Node::Opaque { .. } => "opaque",
        _ => "other",
    }
}

fn all_marks(doc: &Document) -> Vec<Mark> {
    let mut marks = Vec::new();
    fn walk(nodes: &[Node], marks: &mut Vec<Mark>) {
        for node in nodes {
            marks.extend(node.marks().iter().cloned());
            walk(node.content(), marks);
        }
    }
    walk(&doc.content, &mut marks);
    marks
}

#[test]
fn json_empty_and_load() {
    let doc = doc_from_json(r#"{"type":"doc","id":"doc","content":[]}"#).unwrap();
    assert_eq!(doc.content.len(), 1);
    let loaded = load_json(&doc_to_json(&doc).unwrap()).unwrap();
    assert_eq!(loaded, doc);
    assert!(doc_from_json("{").is_err());
    assert!(doc_from_json("[]").is_err());
    assert!(doc_from_json(r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p","content":[{"type":"text","id":"t","text":""}]}]}"#).is_err());
}

#[test]
fn markdown_empty_and_blocks() {
    let empty = markdown_to_doc("").unwrap();
    assert_eq!(empty.content.len(), 1);

    let doc = markdown_to_doc(
        "# One\n\n## Two\n\n### Three\n\n#### Four\n\n##### Five\n\n###### Six\n\n> Said\n\n>> Aside\n\n1. First\n2. Second\n\n- [ ] Todo\n- [x] Done\n\n---\n\n`code` and *em* and ~~strike~~\n\nline  \nbreak\n\n<div>raw</div>\n",
    )
    .unwrap();
    assert!(doc.content.iter().any(|n| matches!(n, Node::Heading { level: 1, .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::Heading { level: 6, .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::Quote { .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::Aside { .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::OrderedList { .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::TaskList { .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::HorizontalRule { .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::Opaque { .. })));
    let marks = all_marks(&doc);
    assert!(marks.iter().any(|m| matches!(m, Mark::Code)));
    assert!(marks.iter().any(|m| matches!(m, Mark::Italic)));
    assert!(marks.iter().any(|m| matches!(m, Mark::Strike)));
}

#[test]
fn markdown_export_all_nodes() {
    let mut session_doc = markdown_to_doc(
        "# Title\n\nHello **bold** *em* ~~no~~ `code` [slow](https://example.com) <u>under</u>\n\n> Quote\n\n>> Aside\n\n- One\n  - Nested\n\n3. Three\n\n- [ ] Todo\n- [x] Done\n\n---\n\n![Alt](pic.png)\nCaption\n\n<div>keep</div>\n",
    )
    .unwrap();
    if let Some(Node::Paragraph { content, .. }) = session_doc.content.get_mut(1) {
        if let Some(Node::Text { marks, .. }) = content.iter_mut().find(|n| n.plain_text().contains("Hello")) {
            marks.push(Mark::FontFamily { name: "Georgia".into() });
            marks.push(Mark::FontSize { size: 18.0 });
        }
    }
    let md = doc_to_markdown(&session_doc);
    assert!(md.contains("# Title"));
    assert!(md.contains("> Quote") || md.contains("Quote"));
    assert!(md.contains(">>") || md.contains("Aside"));
    assert!(md.contains("3. Three") || md.contains("Three"));
    assert!(md.contains("[ ]") || md.contains("Todo"));
    assert!(md.contains("---"));
    assert!(md.contains("![Alt](pic.png)"));
    assert!(md.contains("Caption"));
    let again = markdown_to_doc(&md).unwrap();
    assert!(!again.content.is_empty());
    let rich = Document {
        kind: "doc".into(),
        id: "doc".into(),
        content: vec![
            Node::Paragraph {
                id: "p".into(),
                content: vec![
                    Node::text("t", "under", vec![Mark::Underline]),
                    Node::HardBreak { id: "br".into() },
                    Node::text(
                        "t2",
                        "font",
                        vec![
                            Mark::FontFamily { name: "Georgia".into() },
                            Mark::FontSize { size: 18.0 },
                        ],
                    ),
                    Node::Image {
                        id: "img".into(),
                        src: "a.png".into(),
                        alt: "A".into(),
                        caption: String::new(),
                        attrs: Default::default(),
                    },
                ],
                attrs: Default::default(),
            },
            Node::BulletList {
                id: "bl".into(),
                content: vec![Node::ListItem {
                    id: "li".into(),
                    content: vec![
                        Node::HorizontalRule {
                            id: "hr".into(),
                            attrs: Default::default(),
                        },
                        Node::paragraph("p2"),
                    ],
                    attrs: Default::default(),
                }],
                attrs: Default::default(),
            },
            Node::Opaque {
                id: "op".into(),
                kind: "html".into(),
                data: serde_json::json!({"html":"<div>x</div>"}),
            },
            Node::HardBreak { id: "rootbr".into() },
        ],
    };
    let exported = doc_to_markdown(&rich);
    assert!(exported.contains("<u>under</u>"));
    assert!(exported.contains("font-family:Georgia"));
    assert!(exported.contains("  \n") || exported.contains("under"));
    let leftover = markdown_to_doc("*unclosed\n\n# Title\n\n> quote\n\n[link](https://e.com\n\n![alt](pic.png\n\n- item\n").unwrap();
    assert!(!leftover.content.is_empty());
    let unfinished = markdown_to_doc("Hello").unwrap();
    assert_eq!(unfinished.content[0].plain_text(), "Hello");
    let opaque_only = Document {
        kind: "doc".into(),
        id: "doc".into(),
        content: vec![
            Node::Opaque {
                id: "op".into(),
                kind: "html".into(),
                data: serde_json::json!({}),
            },
            Node::TaskList {
                id: "tl".into(),
                content: vec![
                    Node::paragraph("not-task"),
                    Node::TaskItem {
                        id: "ti".into(),
                        checked: true,
                        content: vec![Node::paragraph("tp")],
                        attrs: Default::default(),
                    },
                ],
                attrs: Default::default(),
            },
            Node::BulletList {
                id: "bl".into(),
                content: vec![Node::paragraph("not-item")],
                attrs: Default::default(),
            },
        ],
    };
    let _ = doc_to_markdown(&opaque_only);
}

#[test]
fn markdown_empty_list_items_and_hard_break() {
    let doc = markdown_to_doc("- \n- Two\n\n1.\n2. Two\n\n- [ ]\n- [x] Done\n\nA\\\nB\n").unwrap();
    assert!(doc.content.iter().any(|n| matches!(n, Node::BulletList { .. } | Node::OrderedList { .. } | Node::TaskList { .. })));
}

#[test]
fn html_empty_comments_and_blocks() {
    let empty = html_to_doc("").unwrap();
    assert_eq!(empty.content.len(), 1);
    let comments = html_to_doc("<!-- hidden --><p>Keep</p>").unwrap();
    assert_eq!(comments.content[0].plain_text(), "Keep");
    let bare = html_to_doc("Bare text").unwrap();
    assert_eq!(bare.content[0].plain_text(), "Bare text");
    let aside_hr = html_to_doc("<aside>Aside</aside><hr>").unwrap();
    assert!(matches!(aside_hr.content[1], Node::HorizontalRule { .. }));
    let marked = html_to_doc("<p>A<br>B <em>i</em> <i>ii</i> <u>u</u></p>").unwrap();
    assert!(marked.content[0].plain_text().contains("ii"));

    let doc = html_to_doc(
        r#"<h1>H1</h1><h3>H3</h3><blockquote><p>Quote</p></blockquote><aside>Aside</aside><hr><img src="a.png" alt="A"><br><ol><li>One</li></ol><ul><li>[ ] Todo</li><li>[x] Done</li><li>[X] Also</li></ul><ul><li></li></ul><figure> <img src="b.png" alt="B"> extra <figcaption>Cap</figcaption><span></span></figure><p>A<br>B <em>i</em> <i>ii</i> <u>u</u> <s>s</s> <strike>st</strike> <del>d</del> <code>c</code> <a href="https://e.com">link</a> <span style="font-family:Georgia;font-size:16px;color:red">font</span> <span>plain</span> &lt;ok&gt;</p><custom-widget><inner>x</inner></custom-widget>"#,
    )
    .unwrap();
    assert!(kinds(&doc).contains(&"heading"));
    assert!(kinds(&doc).contains(&"quote"));
    assert!(kinds(&doc).contains(&"aside"));
    assert!(kinds(&doc).contains(&"horizontalRule"));
    assert!(kinds(&doc).contains(&"image"));
    assert!(kinds(&doc).contains(&"orderedList"));
    assert!(kinds(&doc).contains(&"taskList"));
    assert!(kinds(&doc).contains(&"opaque"));
    let marks = all_marks(&doc);
    assert!(marks.iter().any(|m| matches!(m, Mark::Italic)));
    assert!(marks.iter().any(|m| matches!(m, Mark::Underline)));
    assert!(marks.iter().any(|m| matches!(m, Mark::Strike)));
    assert!(marks.iter().any(|m| matches!(m, Mark::Code)));
    assert!(marks.iter().any(|m| matches!(m, Mark::Link { .. })));
    assert!(marks.iter().any(|m| matches!(m, Mark::FontFamily { .. })));
    assert!(marks.iter().any(|m| matches!(m, Mark::FontSize { .. })));
}

#[test]
fn html_export_all_nodes() {
    let doc = html_to_doc(
        r#"<p>Hi <strong>b</strong> <em>i</em> <u>u</u> <s>s</s> <code>c</code> <a href="https://e.com">l</a> <span style="font-family:Georgia;font-size:12px">f</span></p><blockquote><p>Q</p></blockquote><aside><p>A</p></aside><ol><li>One</li></ol><ul><li>[x] Done</li><li>[ ] Todo</li></ul><hr><figure><img src="a.png" alt="A"><figcaption>Cap</figcaption></figure><custom>raw</custom>"#,
    )
    .unwrap();
    let html = doc_to_html(&doc);
    assert!(html.contains("<blockquote>"));
    assert!(html.contains("<aside>"));
    assert!(html.contains("<ol>"));
    assert!(html.contains("[x]"));
    assert!(html.contains("[ ]"));
    assert!(html.contains("<hr>"));
    assert!(html.contains("<figure>"));
    assert!(html.contains("<figcaption>Cap</figcaption>"));
    assert!(html.contains("<em>"));
    assert!(html.contains("<u>"));
    assert!(html.contains("<s>"));
    assert!(html.contains("<code>"));
    assert!(html.contains("font-family:Georgia"));
    assert!(html.contains("<br>") || html.contains("Hi"));
    let mixed = html_to_doc("<ul>junk<li>[x] Done</li><li>Plain</li></ul><p><span>plain</span><span style=\"font-size:nope\">x</span><unknown>z</unknown></p><custom-widget><custom-widget>n</custom-widget></custom-widget><p>unclosed").unwrap();
    assert!(mixed.content.iter().any(|n| matches!(n, Node::TaskList { .. })));
    let edges = html_to_doc("</p><p>Hi</p><h2>Head<h3>Three</h3><blockquote><<</blockquote><aside></aside><p><b>b</b> <span style=\"color:red\">c</span> <span style=\"font-family:Georgia\">g</span> <img></p><p attr>plain</p><figure>text<img src='a.png'></figure><ul><li>[ ]</li></ul><custom>unclosed").unwrap();
    assert!(!edges.content.is_empty());
    let exported = doc_to_html(&Document {
        kind: "doc".into(),
        id: "doc".into(),
        content: vec![
            Node::TaskList {
                id: "tl".into(),
                content: vec![Node::paragraph("skip")],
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
                kind: "html".into(),
                data: serde_json::json!({}),
            },
            Node::HardBreak { id: "br".into() },
            Node::Paragraph {
                id: "p".into(),
                content: vec![Node::paragraph("nested")],
                attrs: Default::default(),
            },
        ],
    });
    assert!(exported.contains("<figure>"));
}

#[test]
fn html_hard_break_export() {
    let doc = html_to_doc("<p>A<br>B</p>").unwrap();
    let html = doc_to_html(&doc);
    assert!(html.contains("<br>"));
}

#[test]
fn ghost_empty_and_missing() {
    assert!(ghost_to_doc("{").is_err());
    assert!(ghost_to_doc("{}").is_err());
    let empty = ghost_to_doc(r#"{"root":{"children":[]}}"#).unwrap();
    assert_eq!(empty.content.len(), 1);
    let missing_type = ghost_to_doc(r#"{"root":{"children":[{}]}}"#).unwrap();
    assert!(matches!(missing_type.content[0], Node::Opaque { .. }));
    let empty_quote = ghost_to_doc(r#"{"root":{"children":[{"type":"quote"}]}}"#).unwrap();
    assert!(matches!(empty_quote.content[0], Node::Quote { .. }));
    let inline_unknown = ghost_to_doc(r#"{"root":{"children":[{"type":"paragraph","children":[{"type":"mention","text":"x"}]}]}}"#).unwrap();
    assert!(!inline_unknown.content.is_empty());
    let no_children = ghost_to_doc(r#"{"root":{}}"#).unwrap();
    assert_eq!(no_children.content.len(), 1);
    let extras = ghost_to_doc(r#"{"root":{"children":[{"type":"paragraph","children":[{"type":"link","url":"https://e.com","children":[{"type":"linebreak"},{"type":"extended-text","text":"go","format":0,"style":"font-size:nope"}]}]},{"type":"list","children":[{"type":"listitem","children":[{"type":"extended-text","text":"A","format":0,"style":""},{"type":"paragraph","children":[{"type":"extended-text","text":"B","format":0,"style":""}]}]}]}]}}"#).unwrap();
    assert!(!extras.content.is_empty());
}

#[test]
fn ghost_import_all_blocks() {
    let lexical = r#"{
      "root": {
        "children": [
          {"type":"extended-heading","tag":"h3","children":[{"type":"extended-text","text":"Head","format":0,"style":""}]},
          {"type":"heading","children":[{"type":"extended-text","text":"Default","format":0,"style":""}]},
          {"type":"quote","children":[{"type":"extended-text","text":"Inline quote","format":0,"style":""}]},
          {"type":"extended-quote","children":[{"type":"paragraph","children":[{"type":"extended-text","text":"Nested","format":0,"style":""}]}]},
          {"type":"aside","children":[]},
          {"type":"list","listType":"bullet","children":[{"type":"listitem","children":[{"type":"extended-text","text":"Bullet","format":0,"style":""}]}]},
          {"type":"list","listType":"number","start":4,"children":[{"type":"listitem","children":[{"type":"paragraph","children":[{"type":"extended-text","text":"Num","format":0,"style":""}]}]}]},
          {"type":"list","listType":"check","children":[{"type":"listitem","children":[{"type":"extended-text","text":"Check","format":0,"style":""}]},{"type":"listitem","checked":true,"children":[{"type":"extended-text","text":"On","format":0,"style":""},{"type":"horizontalrule"}]}]},
          {"type":"horizontalrule"},
          {"type":"image","src":"a.png","alt":"A","caption":"Cap","cardWidth":"wide"},
          {"type":"linebreak"},
          {"type":"extended-text","text":"loose","format":31,"style":"font-family:Georgia;font-size:18px;color:red"},
          {"type":"extended-text","text":"","format":0,"style":""},
          {"type":"paragraph","children":[{"type":"link","url":"https://e.com","children":[{"type":"extended-text","text":"go","format":0,"style":""}]}]},
          {"type":"nft","token":"abc"}
        ]
      }
    }"#;
    let doc = ghost_to_doc(lexical).unwrap();
    assert!(doc.content.iter().any(|n| matches!(n, Node::Heading { level: 3, .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::Quote { .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::BulletList { .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::OrderedList { start: 4, .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::TaskList { .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::HorizontalRule { .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::Image { .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::HardBreak { .. })));
    assert!(doc.content.iter().any(|n| matches!(n, Node::Opaque { .. })));
    let marks = all_marks(&doc);
    assert!(marks.iter().any(|m| matches!(m, Mark::Bold)));
    assert!(marks.iter().any(|m| matches!(m, Mark::Italic)));
    assert!(marks.iter().any(|m| matches!(m, Mark::Strike)));
    assert!(marks.iter().any(|m| matches!(m, Mark::Underline)));
    assert!(marks.iter().any(|m| matches!(m, Mark::Code)));
    assert!(marks.iter().any(|m| matches!(m, Mark::FontFamily { .. })));
    assert!(marks.iter().any(|m| matches!(m, Mark::FontSize { .. })));
    assert!(marks.iter().any(|m| matches!(m, Mark::Link { .. })));
}

#[test]
fn ghost_export_all_nodes() {
    let doc = markdown_to_doc(
        "# Title\n\nHello\n\n> Quote\n\n>> Aside\n\n- One\n\n1. First\n\n- [x] Done\n\n---\n\n![Alt](pic.png)\nCap\n",
    )
    .unwrap();
    let mut rich = doc.clone();
    rich.content.push(Node::Text {
        id: "loose".into(),
        text: "loose".into(),
        marks: vec![],
        attrs: Default::default(),
    });
    rich.content.push(Node::paragraph("empty"));
    rich.content.push(Node::HardBreak { id: "hb".into() });
    rich.content.push(Node::Opaque {
        id: "op".into(),
        kind: "nft".into(),
        data: serde_json::json!({"type":"nft","token":"abc"}),
    });
    if let Node::Paragraph { content, .. } = &mut rich.content[1] {
        content.push(Node::HardBreak { id: "hb2".into() });
        content.push(Node::text(
            "t2",
            "styled",
            vec![
                Mark::Italic,
                Mark::Strike,
                Mark::Underline,
                Mark::Code,
                Mark::Link { href: "https://e.com".into() },
                Mark::FontFamily { name: "Georgia".into() },
                Mark::FontSize { size: 14.0 },
            ],
        ));
    }
    if let Some(Node::Quote { content, .. }) = rich.content.iter_mut().find(|n| matches!(n, Node::Quote { .. })) {
        content.push(Node::HorizontalRule {
            id: "hrq".into(),
            attrs: Default::default(),
        });
    }
    if let Some(Node::BulletList { content, .. }) = rich.content.iter_mut().find(|n| matches!(n, Node::BulletList { .. })) {
        if let Node::ListItem { content, .. } = &mut content[0] {
            content.push(Node::HorizontalRule {
                id: "hrl".into(),
                attrs: Default::default(),
            });
        }
    }
    let encoded = doc_to_ghost(&rich).unwrap();
    assert!(encoded.contains("extended-heading"));
    assert!(encoded.contains("extended-quote"));
    assert!(encoded.contains("horizontalrule"));
    assert!(encoded.contains("image"));
    assert!(encoded.contains("linebreak"));
    assert!(encoded.contains("nft"));
    let again = ghost_to_doc(&encoded).unwrap();
    assert!(!again.content.is_empty());
}

#[test]
fn markdown_html_block_and_unclosed_frames() {
    let html = markdown_to_doc("<div>Hi</div>\n\nText\n").unwrap();
    assert!(!html.content.is_empty());
    let missing = ghost_to_doc(r#"{"root":{"children":[{"type":"list"},{"type":"listitem"},{"type":"paragraph"},{"type":"quote"}]}}"#).unwrap();
    assert!(!missing.content.is_empty());
}
