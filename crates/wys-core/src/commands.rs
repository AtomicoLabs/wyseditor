use serde::{Deserialize, Serialize};

use crate::model::{BlockKind, Mark, Node, Point, Selection};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase")]
pub enum Command {
    InsertText { text: String },
    ReplaceText { text: String },
    DeleteBackward,
    DeleteForward,
    DeleteSelection,
    Split,
    Join,
    SetBlock { block: String, #[serde(default)] level: Option<u8> },
    ToggleMark { mark: String, #[serde(default)] href: Option<String> },
    SetFont {
        #[serde(default)]
        family: Option<String>,
        #[serde(default)]
        size: Option<f32>,
    },
    SetLink { href: Option<String> },
    Indent,
    Outdent,
    Undo,
    Redo,
    Paste { text: String },
    PasteFragment { nodes: Vec<Node> },
    SetSelection { selection: Selection },
    MoveCaret { point: Point },
    ToggleTask,
    InsertImage {
        src: String,
        #[serde(default)]
        alt: String,
        #[serde(default)]
        caption: String,
    },
    InsertDivider,
    BreakUndoGroup,
    SetProfile { profile: String },
}

impl Command {
    pub fn parse_mark(name: &str, href: Option<String>) -> Option<Mark> {
        match name {
            "bold" => Some(Mark::Bold),
            "italic" => Some(Mark::Italic),
            "underline" => Some(Mark::Underline),
            "strike" => Some(Mark::Strike),
            "code" => Some(Mark::Code),
            "link" => Some(Mark::Link {
                href: href.unwrap_or_default(),
            }),
            _ => None,
        }
    }

    pub fn parse_block(name: &str, level: Option<u8>) -> Option<BlockKind> {
        match name {
            "paragraph" => Some(BlockKind::Paragraph),
            "heading" => Some(BlockKind::Heading(level.unwrap_or(1))),
            "quote" => Some(BlockKind::Quote),
            "aside" => Some(BlockKind::Aside),
            "bulletList" => Some(BlockKind::BulletList),
            "orderedList" => Some(BlockKind::OrderedList),
            "taskList" => Some(BlockKind::TaskList),
            other if other.starts_with('h') => other[1..]
                .parse()
                .ok()
                .filter(|n| (1..=6).contains(n))
                .map(BlockKind::Heading),
            _ => None,
        }
    }
}
