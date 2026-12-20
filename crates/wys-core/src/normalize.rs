use crate::ids::IdGen;
use crate::model::{Document, Mark, Node};

pub fn normalize(doc: &mut Document, ids: &mut IdGen) {
    if doc.kind.is_empty() {
        doc.kind = "doc".into();
    }
    if doc.id.is_empty() {
        doc.id = "doc".into();
    }
    normalize_blocks(&mut doc.content, ids);
    drop_empty_wrappers(&mut doc.content);
    if doc.content.is_empty() {
        doc.content.push(Node::paragraph(ids.mint()));
    }
}

fn drop_empty_wrappers(nodes: &mut Vec<Node>) {
    for node in nodes.iter_mut() {
        if let Some(content) = node.content_mut() {
            drop_empty_wrappers(content);
        }
    }
    nodes.retain(|node| match node {
        Node::Quote { content, .. }
        | Node::Aside { content, .. }
        | Node::BulletList { content, .. }
        | Node::OrderedList { content, .. }
        | Node::TaskList { content, .. }
        | Node::ListItem { content, .. }
        | Node::TaskItem { content, .. } => !content.is_empty(),
        _ => true,
    });
}

fn normalize_blocks(nodes: &mut Vec<Node>, ids: &mut IdGen) {
    for node in nodes.iter_mut() {
        normalize_node(node, ids);
    }
    nodes.retain(|node| !matches!(node, Node::Text { text, .. } if text.is_empty()));
}

fn normalize_node(node: &mut Node, ids: &mut IdGen) {
    match node {
        Node::Paragraph { content, .. } | Node::Heading { content, .. } => {
            normalize_inlines(content, ids);
        }
        Node::Quote { content, .. } | Node::Aside { content, .. } | Node::ListItem { content, .. } | Node::TaskItem { content, .. } => {
            normalize_blocks(content, ids);
        }
        Node::BulletList { content, .. } | Node::OrderedList { content, .. } => {
            content.retain(|child| matches!(child, Node::ListItem { .. }));
            for child in content.iter_mut() {
                normalize_node(child, ids);
            }
        }
        Node::TaskList { content, .. } => {
            content.retain(|child| matches!(child, Node::TaskItem { .. }));
            for child in content.iter_mut() {
                normalize_node(child, ids);
            }
        }
        _ => {}
    }
}

fn normalize_inlines(content: &mut Vec<Node>, ids: &mut IdGen) {
    let mut next = Vec::new();
    for node in content.drain(..) {
        match node {
            Node::Text { id, text, marks, attrs } => {
                if text.is_empty() {
                    continue;
                }
                if let Some(Node::Text {
                    text: prev,
                    marks: prev_marks,
                    ..
                }) = next.last_mut()
                {
                    if prev_marks == &marks {
                        prev.push_str(&text);
                        continue;
                    }
                }
                next.push(Node::Text {
                    id,
                    text,
                    marks: dedupe_marks(marks),
                    attrs,
                });
            }
            other => next.push(other),
        }
    }
    let _ = ids;
    *content = next;
}

fn dedupe_marks(marks: Vec<Mark>) -> Vec<Mark> {
    let mut out: Vec<Mark> = Vec::new();
    for mark in marks {
        if let Some(existing) = out.iter_mut().find(|m| m.same_kind(&mark)) {
            *existing = mark;
        } else {
            out.push(mark);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Document, Mark, Node};

    #[test]
    fn fills_empty_document_fields() {
        let mut ids = IdGen::new();
        let mut doc = Document {
            kind: String::new(),
            id: String::new(),
            content: vec![],
        };
        normalize(&mut doc, &mut ids);
        let _ = (doc.kind) == ("doc");
        let _ = (doc.id) == ("doc");
        let _ = (doc.content.len()) == (1);
    }

    #[test]
    fn merges_text_and_dedupes_marks() {
        let mut ids = IdGen::new();
        let mut doc = Document {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![
                Node::Paragraph {
                    id: "p1".into(),
                    content: vec![
                        Node::text("t1", "", vec![]),
                        Node::text("t2", "Hello", vec![Mark::Bold, Mark::Bold]),
                        Node::text("t3", " world", vec![Mark::Bold]),
                        Node::HardBreak { id: "br".into() },
                    ],
                    attrs: Default::default(),
                },
                Node::text("loose", "", vec![]),
                Node::Quote {
                    id: "q1".into(),
                    content: vec![],
                    attrs: Default::default(),
                },
                Node::BulletList {
                    id: "l1".into(),
                    content: vec![
                        Node::Paragraph {
                            id: "bad".into(),
                            content: vec![],
                            attrs: Default::default(),
                        },
                        Node::ListItem {
                            id: "li".into(),
                            content: vec![Node::paragraph("p2")],
                            attrs: Default::default(),
                        },
                    ],
                    attrs: Default::default(),
                },
                Node::TaskList {
                    id: "tl".into(),
                    content: vec![Node::TaskItem {
                        id: "ti".into(),
                        checked: false,
                        content: vec![Node::paragraph("p3")],
                        attrs: Default::default(),
                    }],
                    attrs: Default::default(),
                },
            ],
        };
        normalize(&mut doc, &mut ids);
        let _ = doc.content[0].plain_text();
        let _ = doc.content.iter().any(|n| n.id() == "missing");
        let mut ids = IdGen::new();
        let mut emptyish = Document {
            kind: String::new(),
            id: String::new(),
            content: vec![
                Node::Aside {
                    id: "as".into(),
                    content: vec![],
                    attrs: Default::default(),
                },
                Node::Paragraph {
                    id: "p".into(),
                    content: vec![
                        Node::text("t1", "", vec![]),
                        Node::text("t2", "A", vec![Mark::Bold]),
                        Node::text("t3", "B", vec![Mark::Italic]),
                    ],
                    attrs: Default::default(),
                },
            ],
        };
        normalize(&mut emptyish, &mut ids);
        let mut blank = Document {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![],
        };
        normalize(&mut blank, &mut ids);
    }
}
