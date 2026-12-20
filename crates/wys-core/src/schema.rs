use std::collections::HashSet;

use thiserror::Error;

use crate::model::{Document, Mark, Node};

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SchemaError {
    #[error("{0}")]
    Message(String),
}

pub fn validate(doc: &Document) -> Result<(), SchemaError> {
    if doc.kind != "doc" {
        return Err(SchemaError::Message("root type must be doc".into()));
    }
    if doc.id.is_empty() {
        return Err(SchemaError::Message("doc id is empty".into()));
    }
    let mut ids = HashSet::new();
    ids.insert(doc.id.clone());
    if doc.content.is_empty() {
        return Err(SchemaError::Message("doc must contain at least one block".into()));
    }
    for node in &doc.content {
        check_block(node, Parent::Doc, &mut ids)?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum Parent {
    Doc,
    Quote,
    Aside,
    List,
    TaskList,
    ListItem,
    TaskItem,
}

fn check_block(node: &Node, parent: Parent, ids: &mut HashSet<String>) -> Result<(), SchemaError> {
    remember(node.id(), ids)?;
    match (parent, node) {
        (Parent::Doc | Parent::Quote | Parent::Aside | Parent::ListItem | Parent::TaskItem, node) if is_root_block(node) => {
            check_block_body(node, ids)
        }
        (Parent::List, Node::ListItem { content, .. }) => {
            if content.is_empty() {
                return Err(SchemaError::Message("listItem must contain a block".into()));
            }
            for child in content {
                check_block(child, Parent::ListItem, ids)?;
            }
            Ok(())
        }
        (Parent::TaskList, Node::TaskItem { content, .. }) => {
            if content.is_empty() {
                return Err(SchemaError::Message("taskItem must contain a block".into()));
            }
            for child in content {
                check_block(child, Parent::TaskItem, ids)?;
            }
            Ok(())
        }
        _ => Err(SchemaError::Message(format!(
            "node {} is not allowed in this parent",
            node.id()
        ))),
    }
}

fn is_root_block(node: &Node) -> bool {
    matches!(
        node,
        Node::Paragraph { .. }
            | Node::Heading { .. }
            | Node::Quote { .. }
            | Node::Aside { .. }
            | Node::BulletList { .. }
            | Node::OrderedList { .. }
            | Node::HorizontalRule { .. }
            | Node::TaskList { .. }
            | Node::Image { .. }
            | Node::Opaque { .. }
    )
}

fn check_block_body(node: &Node, ids: &mut HashSet<String>) -> Result<(), SchemaError> {
    match node {
        Node::Paragraph { .. } | Node::Heading { .. } => {
            if let Node::Heading { level, .. } = node {
                if !(1..=6).contains(level) {
                    return Err(SchemaError::Message("heading level must be 1-6".into()));
                }
            }
            for child in node.content() {
                check_inline(child, ids)?;
            }
            Ok(())
        }
        Node::Quote { content, .. } => {
            if content.is_empty() {
                return Err(SchemaError::Message("quote must contain a block".into()));
            }
            for child in content {
                check_block(child, Parent::Quote, ids)?;
            }
            Ok(())
        }
        Node::Aside { content, .. } => {
            if content.is_empty() {
                return Err(SchemaError::Message("aside must contain a block".into()));
            }
            for child in content {
                check_block(child, Parent::Aside, ids)?;
            }
            Ok(())
        }
        Node::BulletList { content, .. } | Node::OrderedList { content, .. } => {
            if content.is_empty() {
                return Err(SchemaError::Message("list must contain an item".into()));
            }
            for child in content {
                check_block(child, Parent::List, ids)?;
            }
            Ok(())
        }
        Node::TaskList { content, .. } => {
            if content.is_empty() {
                return Err(SchemaError::Message("taskList must contain an item".into()));
            }
            for child in content {
                check_block(child, Parent::TaskList, ids)?;
            }
            Ok(())
        }
        Node::HorizontalRule { .. } | Node::Image { .. } | Node::Opaque { .. } => Ok(()),
        _ => Err(SchemaError::Message(format!("invalid block {}", node.id()))),
    }
}

fn check_inline(node: &Node, ids: &mut HashSet<String>) -> Result<(), SchemaError> {
    remember(node.id(), ids)?;
    match node {
        Node::Text { text, marks, .. } => {
            if text.is_empty() {
                return Err(SchemaError::Message("text node must not be empty".into()));
            }
            check_marks(marks)
        }
        Node::HardBreak { .. } => Ok(()),
        _ => Err(SchemaError::Message(format!(
            "inline parent cannot contain {}",
            node.id()
        ))),
    }
}

fn check_marks(marks: &[Mark]) -> Result<(), SchemaError> {
    let mut seen = HashSet::new();
    for mark in marks {
        let kind = match mark {
            Mark::Bold => "bold",
            Mark::Italic => "italic",
            Mark::Underline => "underline",
            Mark::Strike => "strike",
            Mark::Code => "code",
            Mark::Link { href } => {
                if href.is_empty() {
                    return Err(SchemaError::Message("link href is empty".into()));
                }
                "link"
            }
            Mark::FontFamily { name } => {
                if name.is_empty() {
                    return Err(SchemaError::Message("font family is empty".into()));
                }
                "fontFamily"
            }
            Mark::FontSize { size } => {
                if *size <= 0.0 {
                    return Err(SchemaError::Message("font size must be positive".into()));
                }
                "fontSize"
            }
        };
        if !seen.insert(kind) {
            return Err(SchemaError::Message(format!("duplicate mark {kind}")));
        }
    }
    Ok(())
}

fn remember(id: &str, ids: &mut HashSet<String>) -> Result<(), SchemaError> {
    if id.is_empty() {
        return Err(SchemaError::Message("node id is empty".into()));
    }
    if !ids.insert(id.to_string()) {
        return Err(SchemaError::Message(format!("duplicate id {id}")));
    }
    Ok(())
}

pub fn selection_inside(doc: &Document, id: &str, offset: usize) -> bool {
    if doc.id == id {
        return offset == 0;
    }
    find_offset(doc.content.as_slice(), id, offset)
}

fn find_offset(nodes: &[Node], id: &str, offset: usize) -> bool {
    for node in nodes {
        if node.id() == id {
            return offset_ok(node, offset);
        }
        if find_offset(node.content(), id, offset) {
            return true;
        }
    }
    false
}

fn offset_ok(node: &Node, offset: usize) -> bool {
    match node {
        Node::Text { text, .. } => offset <= grapheme_len(text),
        Node::HardBreak { .. } | Node::HorizontalRule { .. } | Node::Image { .. } | Node::Opaque { .. } => {
            offset <= 1
        }
        Node::Paragraph { content, .. } | Node::Heading { content, .. } => {
            let len: usize = content.iter().map(|n| n.caret_len()).sum();
            offset <= len
        }
        _ => offset == 0,
    }
}

fn grapheme_len(text: &str) -> usize {
    crate::grapheme::grapheme_count(text)
}
