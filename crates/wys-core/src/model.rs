use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::grapheme::grapheme_count;
use crate::ids::IdGen;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    #[serde(rename = "type")]
    pub kind: String,
    pub id: String,
    #[serde(default)]
    pub content: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Node {
    Paragraph {
        id: String,
        #[serde(default)]
        content: Vec<Node>,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        attrs: Map<String, Value>,
    },
    Heading {
        id: String,
        level: u8,
        #[serde(default)]
        content: Vec<Node>,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        attrs: Map<String, Value>,
    },
    Quote {
        id: String,
        #[serde(default)]
        content: Vec<Node>,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        attrs: Map<String, Value>,
    },
    Aside {
        id: String,
        #[serde(default)]
        content: Vec<Node>,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        attrs: Map<String, Value>,
    },
    BulletList {
        id: String,
        #[serde(default)]
        content: Vec<Node>,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        attrs: Map<String, Value>,
    },
    OrderedList {
        id: String,
        #[serde(default = "default_start")]
        start: u32,
        #[serde(default)]
        content: Vec<Node>,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        attrs: Map<String, Value>,
    },
    ListItem {
        id: String,
        #[serde(default)]
        content: Vec<Node>,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        attrs: Map<String, Value>,
    },
    Text {
        id: String,
        text: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        marks: Vec<Mark>,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        attrs: Map<String, Value>,
    },
    HardBreak {
        id: String,
    },
    HorizontalRule {
        id: String,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        attrs: Map<String, Value>,
    },
    TaskList {
        id: String,
        #[serde(default)]
        content: Vec<Node>,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        attrs: Map<String, Value>,
    },
    TaskItem {
        id: String,
        #[serde(default)]
        checked: bool,
        #[serde(default)]
        content: Vec<Node>,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        attrs: Map<String, Value>,
    },
    Image {
        id: String,
        #[serde(default)]
        src: String,
        #[serde(default)]
        alt: String,
        #[serde(default)]
        caption: String,
        #[serde(default, skip_serializing_if = "Map::is_empty")]
        attrs: Map<String, Value>,
    },
    Opaque {
        id: String,
        kind: String,
        data: Value,
    },
}

fn default_start() -> u32 {
    1
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Mark {
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
    Link { href: String },
    FontFamily { name: String },
    FontSize { size: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading(u8),
    Quote,
    Aside,
    BulletList,
    OrderedList,
    TaskList,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    pub id: String,
    pub offset: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Selection {
    pub anchor: Point,
    pub head: Point,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionState {
    pub doc: Document,
    pub selection: Selection,
}

impl Document {
    pub fn empty() -> Self {
        Self {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![Node::paragraph("p1")],
        }
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("document serializes")
    }

    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).expect("document serializes")
    }

    pub fn observe_ids(&self, ids: &mut IdGen) {
        ids.observe(&self.id);
        for node in &self.content {
            node.observe_ids(ids);
        }
    }
}

impl Node {
    pub fn paragraph(id: impl Into<String>) -> Self {
        Node::Paragraph {
            id: id.into(),
            content: vec![],
            attrs: Map::new(),
        }
    }

    pub fn text(id: impl Into<String>, text: impl Into<String>, marks: Vec<Mark>) -> Self {
        Node::Text {
            id: id.into(),
            text: text.into(),
            marks,
            attrs: Map::new(),
        }
    }

    pub fn id(&self) -> &str {
        match self {
            Node::Paragraph { id, .. }
            | Node::Heading { id, .. }
            | Node::Quote { id, .. }
            | Node::Aside { id, .. }
            | Node::BulletList { id, .. }
            | Node::OrderedList { id, .. }
            | Node::ListItem { id, .. }
            | Node::Text { id, .. }
            | Node::HardBreak { id }
            | Node::HorizontalRule { id, .. }
            | Node::TaskList { id, .. }
            | Node::TaskItem { id, .. }
            | Node::Image { id, .. }
            | Node::Opaque { id, .. } => id,
        }
    }

    pub fn set_id(&mut self, next: String) {
        match self {
            Node::Paragraph { id, .. }
            | Node::Heading { id, .. }
            | Node::Quote { id, .. }
            | Node::Aside { id, .. }
            | Node::BulletList { id, .. }
            | Node::OrderedList { id, .. }
            | Node::ListItem { id, .. }
            | Node::Text { id, .. }
            | Node::HardBreak { id }
            | Node::HorizontalRule { id, .. }
            | Node::TaskList { id, .. }
            | Node::TaskItem { id, .. }
            | Node::Image { id, .. }
            | Node::Opaque { id, .. } => *id = next,
        }
    }

    pub fn content(&self) -> &[Node] {
        match self {
            Node::Paragraph { content, .. }
            | Node::Heading { content, .. }
            | Node::Quote { content, .. }
            | Node::Aside { content, .. }
            | Node::BulletList { content, .. }
            | Node::OrderedList { content, .. }
            | Node::ListItem { content, .. }
            | Node::TaskList { content, .. }
            | Node::TaskItem { content, .. } => content,
            _ => &[],
        }
    }

    pub fn content_mut(&mut self) -> Option<&mut Vec<Node>> {
        match self {
            Node::Paragraph { content, .. }
            | Node::Heading { content, .. }
            | Node::Quote { content, .. }
            | Node::Aside { content, .. }
            | Node::BulletList { content, .. }
            | Node::OrderedList { content, .. }
            | Node::ListItem { content, .. }
            | Node::TaskList { content, .. }
            | Node::TaskItem { content, .. } => Some(content),
            _ => None,
        }
    }

    pub fn is_block(&self) -> bool {
        matches!(
            self,
            Node::Paragraph { .. }
                | Node::Heading { .. }
                | Node::Quote { .. }
                | Node::Aside { .. }
                | Node::BulletList { .. }
                | Node::OrderedList { .. }
                | Node::ListItem { .. }
                | Node::HorizontalRule { .. }
                | Node::TaskList { .. }
                | Node::TaskItem { .. }
                | Node::Image { .. }
                | Node::Opaque { .. }
        )
    }

    pub fn is_inline(&self) -> bool {
        matches!(self, Node::Text { .. } | Node::HardBreak { .. })
    }

    pub fn is_textblock(&self) -> bool {
        matches!(self, Node::Paragraph { .. } | Node::Heading { .. })
    }

    pub fn marks(&self) -> &[Mark] {
        match self {
            Node::Text { marks, .. } => marks,
            _ => &[],
        }
    }

    pub fn caret_len(&self) -> usize {
        match self {
            Node::Text { text, .. } => grapheme_count(text),
            Node::HardBreak { .. } | Node::HorizontalRule { .. } | Node::Image { .. } | Node::Opaque { .. } => 1,
            Node::Paragraph { content, .. } | Node::Heading { content, .. } => {
                let len: usize = content.iter().map(Node::caret_len).sum();
                len.max(0)
            }
            _ => 0,
        }
    }

    pub fn observe_ids(&self, ids: &mut IdGen) {
        ids.observe(self.id());
        for child in self.content() {
            child.observe_ids(ids);
        }
    }

    pub fn plain_text(&self) -> String {
        match self {
            Node::Text { text, .. } => text.clone(),
            Node::HardBreak { .. } => "\n".into(),
            _ => self.content().iter().map(Node::plain_text).collect(),
        }
    }
}

impl Mark {
    pub fn key(&self) -> String {
        match self {
            Mark::Bold => "bold".into(),
            Mark::Italic => "italic".into(),
            Mark::Underline => "underline".into(),
            Mark::Strike => "strike".into(),
            Mark::Code => "code".into(),
            Mark::Link { href } => format!("link:{href}"),
            Mark::FontFamily { name } => format!("fontFamily:{name}"),
            Mark::FontSize { size } => format!("fontSize:{size}"),
        }
    }

    pub fn same_kind(&self, other: &Mark) -> bool {
        matches!(
            (self, other),
            (Mark::Bold, Mark::Bold)
                | (Mark::Italic, Mark::Italic)
                | (Mark::Underline, Mark::Underline)
                | (Mark::Strike, Mark::Strike)
                | (Mark::Code, Mark::Code)
                | (Mark::Link { .. }, Mark::Link { .. })
                | (Mark::FontFamily { .. }, Mark::FontFamily { .. })
                | (Mark::FontSize { .. }, Mark::FontSize { .. })
        )
    }
}

impl Selection {
    pub fn caret(id: impl Into<String>, offset: usize) -> Self {
        let point = Point {
            id: id.into(),
            offset,
        };
        Self {
            anchor: point.clone(),
            head: point,
        }
    }

    pub fn collapsed(&self) -> bool {
        self.anchor == self.head
    }
}

pub fn parse_document_value(value: Value) -> Result<Document, String> {
    let obj = value.as_object().ok_or("document must be an object")?;
    let kind = obj
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or("doc")
        .to_string();
    if kind != "doc" {
        return Err("root type must be doc".into());
    }
    let id = obj
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("doc")
        .to_string();
    let content = match obj.get("content") {
        Some(Value::Array(items)) => items
            .iter()
            .map(parse_node_value)
            .collect::<Result<Vec<_>, _>>()?,
        Some(_) => return Err("doc content must be an array".into()),
        None => vec![],
    };
    Ok(Document { kind, id, content })
}

pub fn parse_node_value(value: &Value) -> Result<Node, String> {
    let obj = value.as_object().ok_or("node must be an object")?;
    let kind = obj
        .get("type")
        .and_then(Value::as_str)
        .ok_or("node missing type")?;
    match kind {
        "paragraph" | "heading" | "quote" | "aside" | "bulletList" | "orderedList" | "listItem" | "text"
        | "hardBreak" | "horizontalRule" | "taskList" | "taskItem" | "image" => {
            serde_json::from_value(value.clone()).map_err(|e| e.to_string())
        }
        other => {
            let id = obj
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("opaque")
                .to_string();
            Ok(Node::Opaque {
                id,
                kind: other.to_string(),
                data: value.clone(),
            })
        }
    }
}
