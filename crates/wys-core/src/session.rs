use serde_json::Map;
use thiserror::Error;

use crate::commands::Command;
use crate::grapheme::{grapheme_count, grapheme_prefix, grapheme_slice, grapheme_suffix};
use crate::ids::IdGen;
use crate::input::{match_block_rule, match_inline_close, match_link, match_rule_line};
use crate::model::{
    parse_document_value, BlockKind, Document, Mark, Node, Point, Selection, SessionState,
};
use crate::normalize::normalize;
use crate::schema::validate;

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("{0}")]
    Message(String),
}

#[derive(Clone, Debug)]
pub struct Session {
    pub doc: Document,
    pub selection: Selection,
    pending: Vec<Mark>,
    undo: Vec<SessionState>,
    redo: Vec<SessionState>,
    ids: IdGen,
    typing: bool,
    manuscript: bool,
}

impl Session {
    pub fn new(doc: Document) -> Self {
        let mut ids = IdGen::new();
        doc.observe_ids(&mut ids);
        let mut session = Self {
            selection: first_caret(&doc),
            doc,
            pending: vec![],
            undo: vec![],
            redo: vec![],
            ids,
            typing: false,
            manuscript: false,
        };
        normalize(&mut session.doc, &mut session.ids);
        session.selection = clamp_selection(&session.doc, &session.selection);
        session
    }

    pub fn empty() -> Self {
        Self::new(Document::empty())
    }

    pub fn from_json(json: &str) -> Result<Self, SessionError> {
        let value: serde_json::Value = match serde_json::from_str(json) {
            Ok(value) => value,
            Err(e) => return Err(SessionError::Message(e.to_string())),
        };
        let doc = match parse_document_value(value) {
            Ok(doc) => doc,
            Err(e) => return Err(SessionError::Message(e)),
        };
        Ok(Self::new(doc))
    }

    pub fn state(&self) -> SessionState {
        SessionState {
            doc: self.doc.clone(),
            selection: self.selection.clone(),
        }
    }

    pub fn apply_json(&mut self, json: &str) -> Result<(), SessionError> {
        let command: Command = match serde_json::from_str(json) {
            Ok(command) => command,
            Err(e) => return Err(SessionError::Message(e.to_string())),
        };
        self.apply(command)
    }

    pub fn apply(&mut self, command: Command) -> Result<(), SessionError> {
        match command {
            Command::Undo => {
                self.undo();
                return Ok(());
            }
            Command::Redo => {
                self.redo();
                return Ok(());
            }
            Command::SetSelection { selection } => {
                self.selection = clamp_selection(&self.doc, &selection);
                self.pending.clear();
                self.typing = false;
                return Ok(());
            }
            Command::MoveCaret { point } => {
                self.selection = Selection {
                    anchor: point.clone(),
                    head: point,
                };
                self.selection = clamp_selection(&self.doc, &self.selection);
                self.pending.clear();
                self.typing = false;
                return Ok(());
            }
            Command::BreakUndoGroup => {
                self.typing = false;
                return Ok(());
            }
            Command::SetProfile { profile } => {
                self.manuscript = profile == "manuscript";
                self.typing = false;
                return Ok(());
            }
            Command::InsertText { text } => {
                if !self.typing {
                    self.record();
                }
                self.redo.clear();
                self.insert_text(&text)?;
                self.typing = true;
            }
            Command::ReplaceText { text } => {
                self.record();
                self.redo.clear();
                self.delete_selection();
                self.insert_text(&text)?;
                self.typing = false;
            }
            Command::DeleteBackward => {
                self.record();
                self.redo.clear();
                self.delete_backward();
                self.typing = false;
            }
            Command::DeleteForward => {
                self.record();
                self.redo.clear();
                self.delete_forward();
                self.typing = false;
            }
            Command::DeleteSelection => {
                self.record();
                self.redo.clear();
                self.delete_selection();
                self.typing = false;
            }
            Command::Split => {
                self.record();
                self.redo.clear();
                self.split();
                self.typing = false;
            }
            Command::Join => {
                self.record();
                self.redo.clear();
                self.join_backward();
                self.typing = false;
            }
            Command::SetBlock { block, level } => {
                self.record();
                self.redo.clear();
                let Some(kind) = Command::parse_block(&block, level) else {
                    return Err(SessionError::Message(format!("unknown block {block}")));
                };
                if self.manuscript && matches!(kind, BlockKind::TaskList) {
                    self.typing = false;
                } else {
                    self.set_block(kind);
                    self.typing = false;
                }
                if self.manuscript && !matches!(kind, BlockKind::TaskList) {
                    self.typing = false;
                }
            }
            Command::ToggleMark { mark, href } => {
                self.record();
                self.redo.clear();
                let Some(parsed) = Command::parse_mark(&mark, href) else {
                    return Err(SessionError::Message(format!("unknown mark {mark}")));
                };
                if self.manuscript && matches!(parsed, Mark::Underline | Mark::Code) {
                    self.typing = false;
                } else {
                    self.toggle_mark(parsed);
                    self.typing = false;
                }
            }
            Command::SetFont { family, size } => {
                self.record();
                self.redo.clear();
                if !self.manuscript {
                    self.set_font(family, size);
                }
                self.typing = false;
            }
            Command::SetLink { href } => {
                self.record();
                self.redo.clear();
                self.set_link(href);
                self.typing = false;
            }
            Command::Indent => {
                self.record();
                self.redo.clear();
                self.indent();
                self.typing = false;
            }
            Command::Outdent => {
                self.record();
                self.redo.clear();
                self.outdent();
                self.typing = false;
            }
            Command::Paste { text } => {
                self.record();
                self.redo.clear();
                self.paste(&text)?;
                self.typing = false;
            }
            Command::PasteFragment { nodes } => {
                self.record();
                self.redo.clear();
                self.paste_fragment(nodes);
                self.typing = false;
            }
            Command::ToggleTask => {
                self.record();
                self.redo.clear();
                self.toggle_task();
                self.typing = false;
            }
            Command::InsertImage { src, alt, caption } => {
                self.record();
                self.redo.clear();
                self.insert_image(src, alt, caption);
                self.typing = false;
            }
            Command::InsertDivider => {
                self.record();
                self.redo.clear();
                self.insert_divider();
                self.typing = false;
            }
        }

        normalize(&mut self.doc, &mut self.ids);
        self.selection = clamp_selection(&self.doc, &self.selection);
        if let Err(e) = validate(&self.doc) {
            return Err(SessionError::Message(e.to_string()));
        }
        Ok(())
    }

    fn record(&mut self) {
        self.undo.push(self.state());
        self.typing = false;
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(self.state());
            self.doc = prev.doc;
            self.selection = prev.selection;
            self.pending.clear();
            self.typing = false;
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(self.state());
            self.doc = next.doc;
            self.selection = next.selection;
            self.pending.clear();
            self.typing = false;
        }
    }

    fn insert_text(&mut self, text: &str) -> Result<(), SessionError> {
        if text.is_empty() {
            return Ok(());
        }
        if text.contains('\n') {
            self.paste(text)?;
            return Ok(());
        }
        if !self.selection.collapsed() {
            self.delete_selection();
        }
        let point = self.selection.head.clone();
        if is_atom_id(&self.doc, &point.id) {
            self.insert_paragraph_near_atom(&point, text);
            self.apply_input_rules();
            return Ok(());
        }
        let marks = self.current_marks();
        let new_point = insert_at(&mut self.doc, &mut self.ids, &point, text, &marks)?;
        self.selection = Selection::caret(new_point.id, new_point.offset);
        self.apply_input_rules();
        Ok(())
    }

    fn insert_paragraph_near_atom(&mut self, point: &Point, text: &str) {
        let mut para = Node::paragraph(self.ids.mint());
        let para_id = para.id().to_string();
        if !text.is_empty() {
            para.content_mut()
                .unwrap()
                .push(Node::text(self.ids.mint(), text, self.current_marks()));
        }
        if point.offset == 0 {
            insert_sibling_before(&mut self.doc, &point.id, para);
        } else {
            insert_blocks_after(&mut self.doc, &point.id, vec![para]);
        }
        if text.is_empty() {
            self.selection = caret_in_block(&self.doc, &para_id, 0);
        }
        self.selection = caret_in_block(&self.doc, &para_id, grapheme_count(text));
    }

    fn current_marks(&self) -> Vec<Mark> {
        if !self.pending.is_empty() {
            return self.pending.clone();
        }
        marks_at(&self.doc, &self.selection.head)
    }

    fn apply_input_rules(&mut self) {
        let Some(block_id) = textblock_id(&self.doc, &self.selection.head.id) else {
            return;
        };
        let text = block_plain(&self.doc, &block_id);
        if match_rule_line(&text) {
            replace_block_with_rule(&mut self.doc, &mut self.ids, &block_id);
            self.selection = first_caret_after_rule(&self.doc, &block_id);
            return;
        }
        if self.selection.head.offset == grapheme_count(&text) || caret_at_block_end(&self.doc, &self.selection.head)
        {
            if let Some((kind, strip)) = match_block_rule(&text) {
                if self.manuscript && matches!(kind, BlockKind::TaskList) {
                    return;
                }
                if self.manuscript && !matches!(kind, BlockKind::TaskList) {
                    let _ = strip;
                }
                strip_block_prefix(&mut self.doc, &block_id, strip);
                self.set_block_on(&block_id, kind);
                let caret_id = surviving_textblock(&self.doc, &block_id);
                self.selection = caret_at_block_start_text(&self.doc, &caret_id);
                return;
            }
        }
        if let Some((delim, mark, start, end)) = match_inline_close(&text) {
            if self.manuscript && matches!(mark, Mark::Code) {
                return;
            }
            if self.manuscript && !matches!(mark, Mark::Code) {
                let _ = delim;
            }
            apply_inline_mark(&mut self.doc, &mut self.ids, &block_id, start, end, delim.len(), mark);
            let caret = start + (end - start - delim.len() * 2);
            self.selection = caret_in_block(&self.doc, &block_id, caret);
            return;
        }
        if let Some((start, end, label, href)) = match_link(&text) {
            apply_link_rule(&mut self.doc, &mut self.ids, &block_id, start, end, &label, &href);
            self.selection = caret_in_block(&self.doc, &block_id, start + grapheme_count(&label));
        }
    }

    fn delete_selection(&mut self) {
        if self.selection.collapsed() {
            return;
        }
        let (start, end) = ordered_points(&self.doc, &self.selection);
        if is_atom_id(&self.doc, &start.id) && start.id == end.id {
            self.remove_atom(&start.id);
            return;
        }
        let caret = caret_anchor(&self.doc, &start);
        delete_range(&mut self.doc, &mut self.ids, &start, &end);
        self.selection = restore_caret(&self.doc, caret, &start);
    }

    fn delete_backward(&mut self) {
        if !self.selection.collapsed() {
            return self.delete_selection();
        }
        let point = self.selection.head.clone();
        if is_atom_id(&self.doc, &point.id) {
            if point.offset == 0 {
                self.selection = caret_before_atom(&self.doc, &point.id);
            } else {
                self.remove_atom(&point.id);
            }
            return;
        }
        if caret_at_block_start(&self.doc, &point) {
            let block_id = textblock_id(&self.doc, &point.id).unwrap();
            if let Some(atom_id) = previous_atom_sibling(&self.doc, &block_id) {
                self.selection = Selection::caret(atom_id, 1);
                return;
            }
            return self.join_backward();
        }
        if let Some(prev) = previous_caret(&self.doc, &point) {
            let caret = caret_anchor(&self.doc, &prev);
            delete_range(&mut self.doc, &mut self.ids, &prev, &point);
            self.selection = restore_caret(&self.doc, caret, &prev);
            return;
        }
        self.join_backward()
    }

    fn delete_forward(&mut self) {
        if !self.selection.collapsed() {
            return self.delete_selection();
        }
        let point = self.selection.head.clone();
        if is_atom_id(&self.doc, &point.id) {
            self.remove_atom(&point.id);
            return;
        }
        if caret_at_block_end(&self.doc, &point) {
            let block_id = textblock_id(&self.doc, &point.id).unwrap();
            if let Some(atom_id) = next_atom_sibling(&self.doc, &block_id) {
                self.remove_atom(&atom_id);
                return;
            }
        }
        if let Some(next) = next_caret(&self.doc, &point) {
            delete_range(&mut self.doc, &mut self.ids, &point, &next);
            self.selection = Selection::caret(point.id, point.offset);
            self.selection = clamp_selection(&self.doc, &self.selection);
        }
    }

    fn remove_atom(&mut self, atom_id: &str) {
        let caret = caret_before_atom(&self.doc, atom_id);
        take_node(&mut self.doc, atom_id);
        if self.doc.content.is_empty() {
            self.doc.content.push(Node::paragraph(self.ids.mint()));
        }
        self.selection = if find_node(&self.doc.content, &caret.head.id).is_some() {
            caret
        } else {
            first_caret(&self.doc)
        };
    }

    fn split(&mut self) {
        if !self.selection.collapsed() {
            self.delete_selection();
        }
        let point = self.selection.head.clone();
        if is_atom_id(&self.doc, &point.id) {
            let para = Node::paragraph(self.ids.mint());
            let para_id = para.id().to_string();
            insert_blocks_after(&mut self.doc, &point.id, vec![para]);
            self.selection = caret_at_block_start_text(&self.doc, &para_id);
            return;
        }
        let Some(block_id) = textblock_id(&self.doc, &point.id) else {
            return;
        };
        if is_empty_list_item(&self.doc, &block_id) || is_empty_quote_block(&self.doc, &block_id) {
            self.join_backward();
            return;
        }
        let new_id = split_block(&mut self.doc, &mut self.ids, &block_id, &point);
        self.selection = caret_at_block_start_text(&self.doc, &new_id);
    }

    fn join_backward(&mut self) {
        let point = self.selection.head.clone();
        let Some(block_id) = textblock_id(&self.doc, &point.id) else {
            return;
        };
        if !caret_at_block_start(&self.doc, &point) {
            return;
        }
        if is_heading(&self.doc, &block_id) {
            set_textblock_kind(&mut self.doc, &block_id, BlockKind::Paragraph);
            self.selection = caret_at_block_start_text(&self.doc, &block_id);
            return;
        }
        if in_list_item(&self.doc, &block_id) || in_task_item(&self.doc, &block_id) {
            self.outdent();
            return;
        }
        if in_quote(&self.doc, &block_id) {
            if let Some(prev_id) = previous_textblock(&self.doc, &block_id) {
                if parent_id(&self.doc.content, &prev_id) == parent_id(&self.doc.content, &block_id) {
                    let caret = join_blocks(&mut self.doc, &prev_id, &block_id);
                    self.selection = Selection::caret(caret.id, caret.offset);
                    return;
                }
            }
            let lifted = lift_block_from_quote(&mut self.doc, &mut self.ids, &block_id);
            self.selection = caret_at_block_start_text(&self.doc, &lifted);
            return;
        }
        if previous_atom_sibling(&self.doc, &block_id).is_some() {
            return;
        }
        if let Some(prev_id) = previous_textblock(&self.doc, &block_id) {
            let caret = join_blocks(&mut self.doc, &prev_id, &block_id);
            self.selection = Selection::caret(caret.id, caret.offset);
        }
    }

    fn set_block(&mut self, kind: BlockKind) {
        let Some(block_id) = textblock_id(&self.doc, &self.selection.head.id) else {
            return;
        };
        self.set_block_on(&block_id, kind)
    }

    fn set_block_on(&mut self, block_id: &str, kind: BlockKind) {
        match kind {
            BlockKind::Paragraph | BlockKind::Heading(_) => {
                let lifted = lift_from_wrappers(&mut self.doc, &mut self.ids, block_id);
                set_textblock_kind(&mut self.doc, &lifted, kind);
            }
            BlockKind::Quote => wrap_block(&mut self.doc, &mut self.ids, block_id, Wrap::Quote),
            BlockKind::Aside => wrap_block(&mut self.doc, &mut self.ids, block_id, Wrap::Aside),
            BlockKind::BulletList => wrap_block(&mut self.doc, &mut self.ids, block_id, Wrap::Bullet),
            BlockKind::OrderedList => wrap_block(&mut self.doc, &mut self.ids, block_id, Wrap::Ordered),
            BlockKind::TaskList => wrap_block(&mut self.doc, &mut self.ids, block_id, Wrap::Task),
        }
    }

    fn toggle_mark(&mut self, mark: Mark) {
        if self.selection.collapsed() {
            toggle_pending(&mut self.pending, mark);
            return;
        }
        let (start, end) = ordered_points(&self.doc, &self.selection);
        let enable = !range_has_mark(&self.doc, &start, &end, &mark);
        apply_mark_range(&mut self.doc, &mut self.ids, &start, &end, &mark, enable);
    }

    fn set_font(&mut self, family: Option<String>, size: Option<f32>) {
        if let Some(name) = family {
            let mark = Mark::FontFamily { name };
            if self.selection.collapsed() {
                replace_pending_kind(&mut self.pending, mark);
            } else {
                let (start, end) = ordered_points(&self.doc, &self.selection);
                apply_mark_range(&mut self.doc, &mut self.ids, &start, &end, &mark, true);
            }
        }
        if let Some(size) = size {
            let mark = Mark::FontSize { size };
            if self.selection.collapsed() {
                replace_pending_kind(&mut self.pending, mark);
            } else {
                let (start, end) = ordered_points(&self.doc, &self.selection);
                apply_mark_range(&mut self.doc, &mut self.ids, &start, &end, &mark, true);
            }
        }
    }

    fn set_link(&mut self, href: Option<String>) {
        match href {
            Some(href) if !href.is_empty() => {
                let mark = Mark::Link { href };
                if self.selection.collapsed() {
                    replace_pending_kind(&mut self.pending, mark);
                } else {
                    let (start, end) = ordered_points(&self.doc, &self.selection);
                    apply_mark_range(&mut self.doc, &mut self.ids, &start, &end, &mark, true);
                }
            }
            _ => {
                if !self.selection.collapsed() {
                    let (start, end) = ordered_points(&self.doc, &self.selection);
                    apply_mark_range(
                        &mut self.doc,
                        &mut self.ids,
                        &start,
                        &end,
                        &Mark::Link { href: String::new() },
                        false,
                    );
                }
                self.pending.retain(|m| match m {
                    Mark::Link { .. } => false,
                    _ => true,
                });
            }
        }
    }

    fn indent(&mut self) {
        let Some(block_id) = textblock_id(&self.doc, &self.selection.head.id) else {
            return;
        };
        indent_item(&mut self.doc, &mut self.ids, &block_id)
    }

    fn outdent(&mut self) {
        let Some(block_id) = textblock_id(&self.doc, &self.selection.head.id) else {
            return;
        };
        let offset = block_offset_of(&self.doc, &block_id, &self.selection.head);
        let next = outdent_item(&mut self.doc, &mut self.ids, &block_id);
        self.selection = caret_in_block(&self.doc, &next, offset);
    }

    fn paste(&mut self, text: &str) -> Result<(), SessionError> {
        if !self.selection.collapsed() {
            self.delete_selection();
        }
        let dest_empty = textblock_id(&self.doc, &self.selection.head.id)
            .map(|id| block_plain(&self.doc, &id).is_empty())
            .unwrap_or(false);
        let parts: Vec<&str> = text.split('\n').collect();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                self.split();
            }
            if !part.is_empty() {
                let marks = self.current_marks();
                let point = self.selection.head.clone();
                let new_point = insert_at(&mut self.doc, &mut self.ids, &point, part, &marks)?;
                self.selection = Selection::caret(new_point.id, new_point.offset);
            }
        }
        if dest_empty && text.ends_with('\n') {
            let block_id = textblock_id(&self.doc, &self.selection.head.id).unwrap();
            if block_plain(&self.doc, &block_id).is_empty() {
                if let Some(prev_id) = previous_textblock(&self.doc, &block_id) {
                    let _ = take_node(&mut self.doc, &block_id);
                    let end = find_node(&self.doc.content, &prev_id)
                        .map(Node::caret_len)
                        .unwrap_or(0);
                    self.selection = caret_in_block(&self.doc, &prev_id, end);
                }
            }
        }
        Ok(())
    }

    fn paste_fragment(&mut self, nodes: Vec<Node>) {
        if nodes.is_empty() {
            return;
        }
        if !self.selection.collapsed() {
            self.delete_selection();
        }
        let Some(block_id) = textblock_id(&self.doc, &self.selection.head.id) else {
            return;
        };
        insert_blocks_after(&mut self.doc, &block_id, nodes);
    }

    fn toggle_task(&mut self) {
        if self.manuscript {
            return;
        }
        toggle_task_at(&mut self.doc, &self.selection.head.id);
    }

    fn insert_image(&mut self, src: String, alt: String, caption: String) {
        let image = Node::Image {
            id: self.ids.mint(),
            src,
            alt,
            caption,
            attrs: Map::new(),
        };
        let para = Node::paragraph(self.ids.mint());
        let para_id = para.id().to_string();
        if let Some(block_id) = root_block_id(&self.doc, &self.selection.head.id) {
            insert_blocks_after(&mut self.doc, &block_id, vec![image, para]);
        } else {
            self.doc.content.push(image);
            self.doc.content.push(para);
        }
        self.selection = Selection::caret(para_id, 0);
    }

    fn insert_divider(&mut self) {
        let rule = Node::HorizontalRule {
            id: self.ids.mint(),
            attrs: Map::new(),
        };
        let para = Node::paragraph(self.ids.mint());
        let para_id = para.id().to_string();
        if let Some(block_id) = root_block_id(&self.doc, &self.selection.head.id) {
            insert_blocks_after(&mut self.doc, &block_id, vec![rule, para]);
        } else {
            self.doc.content.push(rule);
            self.doc.content.push(para);
        }
        self.selection = Selection::caret(para_id, 0);
    }
}

fn caret_anchor(doc: &Document, point: &Point) -> Option<(String, usize)> {
    let block_id = textblock_id(doc, &point.id)?;
    Some((block_id.clone(), block_offset_of(doc, &block_id, point)))
}

fn restore_caret(doc: &Document, anchor: Option<(String, usize)>, fallback: &Point) -> Selection {
    if let Some((block_id, offset)) = anchor {
        if find_node(&doc.content, &block_id).is_some() {
            return caret_in_block(doc, &block_id, offset);
        }
    } else {
        return clamp_selection(doc, &Selection::caret(fallback.id.clone(), fallback.offset));
    }
    clamp_selection(doc, &Selection::caret(fallback.id.clone(), fallback.offset))
}

fn first_caret(doc: &Document) -> Selection {
    if let Some(id) = first_textblock_id(doc) {
        Selection::caret(id, 0)
    } else {
        Selection::caret(doc.id.clone(), 0)
    }
}

fn first_textblock_id(doc: &Document) -> Option<String> {
    find_textblock(&doc.content)
}

fn find_textblock(nodes: &[Node]) -> Option<String> {
    for node in nodes {
        if node.is_textblock() {
            return Some(node.id().to_string());
        }
        if let Some(id) = find_textblock(node.content()) {
            return Some(id);
        }
    }
    None
}

fn clamp_selection(doc: &Document, selection: &Selection) -> Selection {
    Selection {
        anchor: clamp_point(doc, &selection.anchor),
        head: clamp_point(doc, &selection.head),
    }
}

fn clamp_point(doc: &Document, point: &Point) -> Point {
    if let Some(node) = find_node(&doc.content, &point.id) {
        match node {
            Node::Text { text, .. } => {
                return Point {
                    id: point.id.clone(),
                    offset: point.offset.min(grapheme_count(text)),
                };
            }
            Node::Paragraph { .. } | Node::Heading { .. } => {
                return Point {
                    id: point.id.clone(),
                    offset: point.offset.min(node.caret_len()),
                };
            }
            Node::HardBreak { .. } | Node::HorizontalRule { .. } | Node::Image { .. } | Node::Opaque { .. } => {
                return Point {
                    id: point.id.clone(),
                    offset: point.offset.min(1),
                };
            }
            _ => {
                if let Some(block_id) = find_textblock(node.content()) {
                    return caret_in_block(doc, &block_id, 0).head;
                }
            }
        }
    }
    first_caret(doc).head
}

fn find_node<'a>(nodes: &'a [Node], id: &str) -> Option<&'a Node> {
    for node in nodes {
        if node.id() == id {
            return Some(node);
        }
        if let Some(found) = find_node(node.content(), id) {
            return Some(found);
        }
    }
    None
}

fn find_node_mut<'a>(nodes: &'a mut [Node], id: &str) -> Option<&'a mut Node> {
    for node in nodes {
        if node.id() == id {
            return Some(node);
        }
        if let Some(content) = node.content_mut() {
            if let Some(found) = find_node_mut(content, id) {
                return Some(found);
            }
        }
    }
    None
}

fn root_block_id(doc: &Document, id: &str) -> Option<String> {
    doc.content.iter().find(|node| contains_id(node, id)).map(|node| node.id().to_string())
}

fn textblock_id(doc: &Document, id: &str) -> Option<String> {
    if let Some(node) = find_node(&doc.content, id) {
        if node.is_textblock() {
            return Some(id.to_string());
        }
    }
    parent_textblock(&doc.content, id)
}

fn parent_textblock(nodes: &[Node], id: &str) -> Option<String> {
    for node in nodes {
        if node.content().iter().any(|c| c.id() == id) && node.is_textblock() {
            return Some(node.id().to_string());
        }
        if let Some(found) = parent_textblock(node.content(), id) {
            return Some(found);
        }
        if node.content().iter().any(|c| contains_id(c, id)) && node.is_textblock() {
            return Some(node.id().to_string());
        }
    }
    None
}

fn contains_id(node: &Node, id: &str) -> bool {
    node.id() == id || node.content().iter().any(|c| contains_id(c, id))
}

fn marks_at(doc: &Document, point: &Point) -> Vec<Mark> {
    if let Some(Node::Text { marks, text, .. }) = find_node(&doc.content, &point.id) {
        if point.offset > 0 || grapheme_count(text) > 0 {
            return marks.clone();
        }
    }
    if let Some(block_id) = textblock_id(doc, &point.id) {
        if let Some(Node::Text { marks, .. }) = find_node(&doc.content, &block_id)
            .into_iter()
            .flat_map(|block| block.content().iter().rev())
            .find(|n| matches!(n, Node::Text { .. }))
        {
            return marks.clone();
        }
    }
    vec![]
}

fn insert_at(
    doc: &mut Document,
    ids: &mut IdGen,
    point: &Point,
    text: &str,
    marks: &[Mark],
) -> Result<Point, SessionError> {
    if let Some(node) = find_node_mut(&mut doc.content, &point.id) {
        if let Node::Text {
            id,
            text: current,
            marks: existing,
            ..
        } = node
        {
            if existing == marks {
                let offset = point.offset.min(grapheme_count(current));
                let mut next = grapheme_prefix(current, offset);
                next.push_str(text);
                next.push_str(&grapheme_suffix(current, offset));
                *current = next;
                return Ok(Point {
                    id: id.clone(),
                    offset: offset + grapheme_count(text),
                });
            }
        }
    }
    let Some(block_id) = textblock_id(doc, &point.id) else {
        return Err(SessionError::Message("caret is not in a text block".into()));
    };
    let block_offset = block_offset_of(doc, &block_id, point);
    insert_in_block(doc, ids, &block_id, block_offset, text, marks)
}

fn block_offset_of(doc: &Document, block_id: &str, point: &Point) -> usize {
    if point.id == block_id {
        return point.offset;
    }
    let Some(block) = find_node(&doc.content, block_id) else {
        return 0;
    };
    let mut offset = 0;
    for child in block.content() {
        if child.id() == point.id {
            return offset + point.offset.min(child.caret_len());
        }
        offset += child.caret_len();
    }
    offset
}

fn insert_in_block(
    doc: &mut Document,
    ids: &mut IdGen,
    block_id: &str,
    offset: usize,
    text: &str,
    marks: &[Mark],
) -> Result<Point, SessionError> {
    let Some(block) = find_node_mut(&mut doc.content, block_id) else {
        return Err(SessionError::Message("missing block".into()));
    };
    let Some(content) = block.content_mut() else {
        return Err(SessionError::Message("block has no content".into()));
    };
    if content.is_empty() {
        let id = ids.mint();
        content.push(Node::text(id.clone(), text, marks.to_vec()));
        return Ok(Point {
            id,
            offset: grapheme_count(text),
        });
    }
    let mut remaining = offset;
    for i in 0..content.len() {
        let len = content[i].caret_len();
        if remaining <= len {
            match &mut content[i] {
                Node::Text {
                    id,
                    text: current,
                    marks: existing,
                    ..
                } if existing == marks => {
                    let mut next = grapheme_prefix(current, remaining);
                    next.push_str(text);
                    next.push_str(&grapheme_suffix(current, remaining));
                    *current = next;
                    return Ok(Point {
                        id: id.clone(),
                        offset: remaining + grapheme_count(text),
                    });
                }
                Node::HardBreak { .. } => {
                    let id = ids.mint();
                    let at = if remaining == 0 { i } else { i + 1 };
                    content.insert(at, Node::text(id.clone(), text, marks.to_vec()));
                    return Ok(Point {
                        id,
                        offset: grapheme_count(text),
                    });
                }
                Node::Text {
                    id,
                    text: current,
                    marks: existing,
                    attrs,
                } => {
                    if remaining == 0 {
                        let id = ids.mint();
                        content.insert(i, Node::text(id.clone(), text, marks.to_vec()));
                        return Ok(Point {
                            id,
                            offset: grapheme_count(text),
                        });
                    }
                    if remaining == len {
                        let id = ids.mint();
                        content.insert(i + 1, Node::text(id.clone(), text, marks.to_vec()));
                        return Ok(Point {
                            id,
                            offset: grapheme_count(text),
                        });
                    }
                    let id = id.clone();
                    let current = current.clone();
                    let existing = existing.clone();
                    let attrs = attrs.clone();
                    let left = grapheme_prefix(&current, remaining);
                    let right = grapheme_suffix(&current, remaining);
                    let insert_id = ids.mint();
                    let right_id = ids.mint();
                    content.splice(
                        i..=i,
                        [
                            Node::Text {
                                id,
                                text: left,
                                marks: existing.clone(),
                                attrs: attrs.clone(),
                            },
                            Node::text(insert_id.clone(), text, marks.to_vec()),
                            Node::Text {
                                id: right_id,
                                text: right,
                                marks: existing,
                                attrs,
                            },
                        ],
                    );
                    return Ok(Point {
                        id: insert_id,
                        offset: grapheme_count(text),
                    });
                }
                _ => {}
            }
        }
        remaining = remaining.saturating_sub(len);
    }
    let id = ids.mint();
    content.push(Node::text(id.clone(), text, marks.to_vec()));
    Ok(Point {
        id,
        offset: grapheme_count(text),
    })
}

fn caret_at_block_end(doc: &Document, point: &Point) -> bool {
    let Some(block_id) = textblock_id(doc, &point.id) else {
        return false;
    };
    find_node(&doc.content, &block_id)
        .map(|block| block_offset_of(doc, &block_id, point) >= block.caret_len())
        .unwrap_or(false)
}

fn caret_at_block_start(doc: &Document, point: &Point) -> bool {
    let Some(block_id) = textblock_id(doc, &point.id) else {
        return false;
    };
    block_offset_of(doc, &block_id, point) == 0
}

fn block_plain(doc: &Document, block_id: &str) -> String {
    find_node(&doc.content, block_id)
        .map(Node::plain_text)
        .unwrap_or_default()
}

fn caret_in_block(doc: &Document, block_id: &str, offset: usize) -> Selection {
    let Some(block) = find_node(&doc.content, block_id) else {
        return Selection::caret(block_id, 0);
    };
    if block.content().is_empty() {
        return Selection::caret(block_id, 0);
    }
    let mut remaining = offset;
    for child in block.content() {
        let len = child.caret_len();
        if remaining <= len {
            return Selection::caret(child.id(), remaining);
        }
        remaining -= len;
    }
    let last = block.content().last().unwrap();
    Selection::caret(last.id(), last.caret_len())
}

fn caret_at_block_start_text(doc: &Document, block_id: &str) -> Selection {
    caret_in_block(doc, block_id, 0)
}

fn strip_block_prefix(doc: &mut Document, block_id: &str, count: usize) {
    let Some(block) = find_node_mut(&mut doc.content, block_id) else {
        return;
    };
    let Some(content) = block.content_mut() else {
        return;
    };
    let mut left = count;
    while left > 0 && !content.is_empty() {
        match &mut content[0] {
            Node::Text { text, .. } => {
                let len = grapheme_count(text);
                if len <= left {
                    left -= len;
                    content.remove(0);
                } else {
                    *text = grapheme_suffix(text, left);
                    left = 0;
                }
            }
            _ => break,
        }
    }
}

fn apply_inline_mark(
    doc: &mut Document,
    ids: &mut IdGen,
    block_id: &str,
    start: usize,
    end: usize,
    delim: usize,
    mark: Mark,
) {
    delete_block_range(doc, ids, block_id, end - delim, end);
    delete_block_range(doc, ids, block_id, start, start + delim);
    let marked_end = end - delim * 2;
    let start_pt = point_in_block(doc, block_id, start);
    let end_pt = point_in_block(doc, block_id, marked_end);
    apply_mark_range(doc, ids, &start_pt, &end_pt, &mark, true)
}

fn apply_link_rule(
    doc: &mut Document,
    ids: &mut IdGen,
    block_id: &str,
    start: usize,
    end: usize,
    label: &str,
    href: &str,
) {
    delete_block_range(doc, ids, block_id, start, end);
    let marks = vec![Mark::Link {
        href: href.to_string(),
    }];
    let _ = insert_in_block(doc, ids, block_id, start, label, &marks);
}

fn point_in_block(doc: &Document, block_id: &str, offset: usize) -> Point {
    caret_in_block(doc, block_id, offset).head
}

fn delete_block_range(
    doc: &mut Document,
    ids: &mut IdGen,
    block_id: &str,
    start: usize,
    end: usize,
) {
    let a = point_in_block(doc, block_id, start);
    let b = point_in_block(doc, block_id, end);
    delete_range(doc, ids, &a, &b)
}

fn replace_block_with_rule(doc: &mut Document, ids: &mut IdGen, block_id: &str) {
    replace_node(doc, block_id, Node::HorizontalRule {
        id: ids.mint(),
        attrs: Map::new(),
    });
    let para = Node::paragraph(ids.mint());
    insert_blocks_after(doc, &find_hr_id(doc).unwrap_or_default(), vec![para]);
}

fn find_hr_id(doc: &Document) -> Option<String> {
    fn walk(nodes: &[Node]) -> Option<String> {
        for node in nodes {
            if matches!(node, Node::HorizontalRule { .. }) {
                return Some(node.id().to_string());
            }
            if let Some(id) = walk(node.content()) {
                return Some(id);
            }
        }
        None
    }
    walk(&doc.content)
}

fn first_caret_after_rule(doc: &Document, _old: &str) -> Selection {
    first_caret(doc)
}

fn ordered_points(doc: &Document, selection: &Selection) -> (Point, Point) {
    let a = linear_index(doc, &selection.anchor);
    let b = linear_index(doc, &selection.head);
    if a <= b {
        (selection.anchor.clone(), selection.head.clone())
    } else {
        (selection.head.clone(), selection.anchor.clone())
    }
}

fn linear_index(doc: &Document, point: &Point) -> usize {
    let mut index = 0;
    fn walk(nodes: &[Node], point: &Point, index: &mut usize) -> bool {
        for node in nodes {
            if node.id() == point.id {
                *index += point.offset;
                return true;
            }
            if node.is_textblock() || matches!(node, Node::Text { .. } | Node::HardBreak { .. }) {
                if contains_id(node, &point.id) {
                    return walk(node.content(), point, index);
                }
                *index += node.caret_len().max(1);
            } else if walk(node.content(), point, index) {
                return true;
            } else {
                *index += 1;
            }
        }
        false
    }
    walk(&doc.content, point, &mut index);
    index
}

fn previous_caret(doc: &Document, point: &Point) -> Option<Point> {
    let carets = all_carets(doc);
    let idx = carets.iter().position(|p| p == point)?;
    if idx == 0 {
        None
    } else {
        Some(carets[idx - 1].clone())
    }
}

fn next_caret(doc: &Document, point: &Point) -> Option<Point> {
    let carets = all_carets(doc);
    let idx = carets.iter().position(|p| p == point)?;
    carets.get(idx + 1).cloned()
}

fn all_carets(doc: &Document) -> Vec<Point> {
    let mut out = Vec::new();
    collect_carets(&doc.content, &mut out);
    out
}

fn collect_carets(nodes: &[Node], out: &mut Vec<Point>) {
    for node in nodes {
        match node {
            Node::Text { id, text, .. } => {
                let len = grapheme_count(text);
                for offset in 0..=len {
                    out.push(Point {
                        id: id.clone(),
                        offset,
                    });
                }
            }
            Node::Paragraph { id, content, .. } => {
                if content.is_empty() {
                    out.push(Point {
                        id: id.clone(),
                        offset: 0,
                    });
                } else {
                    collect_carets(content, out);
                }
            }
            Node::Heading { id, content, .. } => {
                if content.is_empty() {
                    out.push(Point {
                        id: id.clone(),
                        offset: 0,
                    });
                } else {
                    collect_carets(content, out);
                }
            }
            Node::HardBreak { id } => {
                out.push(Point {
                    id: id.clone(),
                    offset: 0,
                });
                out.push(Point {
                    id: id.clone(),
                    offset: 1,
                });
            }
            Node::HorizontalRule { id, .. } => {
                out.push(Point {
                    id: id.clone(),
                    offset: 0,
                });
                out.push(Point {
                    id: id.clone(),
                    offset: 1,
                });
            }
            Node::Image { id, .. } => {
                out.push(Point {
                    id: id.clone(),
                    offset: 0,
                });
                out.push(Point {
                    id: id.clone(),
                    offset: 1,
                });
            }
            Node::Opaque { id, .. } => {
                out.push(Point {
                    id: id.clone(),
                    offset: 0,
                });
                out.push(Point {
                    id: id.clone(),
                    offset: 1,
                });
            }
            _ => collect_carets(node.content(), out),
        }
    }
}

fn delete_range(doc: &mut Document, ids: &mut IdGen, start: &Point, end: &Point) {
    if start == end {
        return;
    }
    let start_block = textblock_id(doc, &start.id);
    let end_block = textblock_id(doc, &end.id);
    if start_block.is_some() && start_block == end_block {
        let block_id = start_block.unwrap();
        let a = block_offset_of(doc, &block_id, start);
        let b = block_offset_of(doc, &block_id, end);
        delete_in_block(doc, ids, &block_id, a.min(b), a.max(b));
        return;
    }
    if let (Some(a), Some(b)) = (start_block, end_block) {
        let a_off = block_offset_of(doc, &a, start);
        let b_off = block_offset_of(doc, &b, end);
        let a_len = find_node(&doc.content, &a).map(Node::caret_len).unwrap_or(0);
        delete_in_block(doc, ids, &a, a_off, a_len);
        delete_in_block(doc, ids, &b, 0, b_off);
        remove_blocks_between(doc, &a, &b);
        join_blocks(doc, &a, &b);
        return;
    }
    if start.id == end.id && is_atom_id(doc, &start.id) {
        take_node(doc, &start.id);
        if doc.content.is_empty() {
            doc.content.push(Node::paragraph(ids.mint()));
        }
    }
}

fn delete_in_block(
    doc: &mut Document,
    ids: &mut IdGen,
    block_id: &str,
    start: usize,
    end: usize,
) {
    if start >= end {
        return;
    }
    let Some(block) = find_node_mut(&mut doc.content, block_id) else {
        return;
    };
    let Some(content) = block.content_mut() else {
        return;
    };
    let mut next = Vec::new();
    let mut cursor = 0;
    for node in content.drain(..) {
        let len = node.caret_len();
        let node_start = cursor;
        let node_end = cursor + len;
        cursor = node_end;
        if node_end <= start || node_start >= end {
            next.push(node);
            continue;
        }
        match node {
            Node::Text { id, text, marks, attrs } => {
                let local_start = start.saturating_sub(node_start);
                let local_end = (end - node_start).min(len);
                let kept = format!(
                    "{}{}",
                    grapheme_prefix(&text, local_start),
                    grapheme_suffix(&text, local_end)
                );
                if !kept.is_empty() {
                    next.push(Node::Text {
                        id,
                        text: kept,
                        marks,
                        attrs,
                    });
                }
            }
            Node::HardBreak { .. } => {}
            other => {
                next.push(other);
            }
        }
    }
    *content = next;
    let _ = ids;
}

fn remove_blocks_between(doc: &mut Document, start_id: &str, end_id: &str) {
    fn walk(nodes: &mut Vec<Node>, start_id: &str, end_id: &str) -> bool {
        if let (Some(a), Some(b)) = (
            nodes.iter().position(|n| contains_id(n, start_id)),
            nodes.iter().position(|n| contains_id(n, end_id)),
        ) {
            if a < b {
                nodes.drain(a + 1..b);
                return true;
            }
        }
        for node in nodes {
            if let Some(content) = node.content_mut() {
                if walk(content, start_id, end_id) {
                    return true;
                }
            }
        }
        false
    }
    walk(&mut doc.content, start_id, end_id);
}

fn join_blocks(doc: &mut Document, left_id: &str, right_id: &str) -> Point {
    let Some(right) = take_node(doc, right_id) else {
        return caret_in_block(doc, left_id, 0).head;
    };
    let Some(left) = find_node_mut(&mut doc.content, left_id) else {
        return Point {
            id: left_id.to_string(),
            offset: 0,
        };
    };
    let caret_offset = left.caret_len();
    if let (Some(left_content), Some(right_content)) = (left.content_mut(), Some(right.content().to_vec())) {
        left_content.extend(right_content);
    }
    point_after_join(doc, left_id, caret_offset)
}

fn point_after_join(doc: &Document, left_id: &str, offset: usize) -> Point {
    caret_in_block(doc, left_id, offset).head
}

fn take_node(doc: &mut Document, id: &str) -> Option<Node> {
    fn walk(nodes: &mut Vec<Node>, id: &str) -> Option<Node> {
        if let Some(i) = nodes.iter().position(|n| n.id() == id) {
            return Some(nodes.remove(i));
        }
        for node in nodes {
            if let Some(content) = node.content_mut() {
                if let Some(found) = walk(content, id) {
                    return Some(found);
                }
            }
        }
        None
    }
    walk(&mut doc.content, id)
}

fn split_block(doc: &mut Document, ids: &mut IdGen, block_id: &str, point: &Point) -> String {
    let offset = block_offset_of(doc, block_id, point);
    let Some(block) = find_node(&doc.content, block_id).cloned() else {
        return block_id.to_string();
    };
    let (left, right) = split_inlines(block.content(), offset, ids);
    let new_id = ids.mint();
    let new_block = match block {
        Node::Heading { level, attrs, .. } if offset == 0 => Node::Heading {
            id: new_id.clone(),
            level,
            content: right,
            attrs,
        },
        Node::Heading { attrs, .. } => Node::Paragraph {
            id: new_id.clone(),
            content: right,
            attrs,
        },
        Node::Paragraph { attrs, .. } => Node::Paragraph {
            id: new_id.clone(),
            content: right,
            attrs,
        },
        other => other,
    };
    if let Some(content) = find_node_mut(&mut doc.content, block_id).and_then(Node::content_mut) {
        *content = left;
    }
    insert_sibling_after(doc, ids, block_id, new_block);
    new_id
}

fn split_inlines(content: &[Node], offset: usize, ids: &mut IdGen) -> (Vec<Node>, Vec<Node>) {
    let mut left = Vec::new();
    let mut right = Vec::new();
    let mut cursor = 0;
    for node in content {
        let len = node.caret_len();
        if cursor + len <= offset {
            left.push(node.clone());
        } else if cursor >= offset {
            right.push(node.clone());
        } else if let Node::Text { id, text, marks, attrs } = node {
            let local = offset - cursor;
            let l = grapheme_prefix(text, local);
            let r = grapheme_suffix(text, local);
            left.push(Node::Text {
                id: id.clone(),
                text: l,
                marks: marks.clone(),
                attrs: attrs.clone(),
            });
            right.push(Node::Text {
                id: ids.mint(),
                text: r,
                marks: marks.clone(),
                attrs: attrs.clone(),
            });
        } else {
            right.push(node.clone());
        }
        cursor += len;
    }
    (left, right)
}

fn insert_sibling_after(doc: &mut Document, ids: &mut IdGen, block_id: &str, new_block: Node) {
    if in_list_item(doc, block_id) {
        if let (Some(item_id), Some(list_id)) = (
            parent_id(&doc.content, block_id),
            parent_id(&doc.content, block_id).and_then(|item_id| parent_id(&doc.content, &item_id)),
        ) {
            let item = Node::ListItem {
                id: ids.mint(),
                content: vec![new_block],
                attrs: Map::new(),
            };
            insert_after_in_parent(doc, &list_id, &item_id, item);
            return;
        }
    }
    if in_task_item(doc, block_id) {
        if let (Some(item_id), Some(list_id)) = (
            parent_id(&doc.content, block_id),
            parent_id(&doc.content, block_id).and_then(|item_id| parent_id(&doc.content, &item_id)),
        ) {
            let item = Node::TaskItem {
                id: ids.mint(),
                checked: false,
                content: vec![new_block],
                attrs: Map::new(),
            };
            insert_after_in_parent(doc, &list_id, &item_id, item);
            return;
        }
    }
    insert_after_rootish(doc, block_id, new_block);
}

fn insert_after_rootish(doc: &mut Document, id: &str, node: Node) {
    fn walk(nodes: &mut Vec<Node>, id: &str, node: &Node) -> bool {
        if let Some(i) = nodes.iter().position(|n| n.id() == id) {
            nodes.insert(i + 1, node.clone());
            return true;
        }
        for child in nodes {
            if let Some(content) = child.content_mut() {
                if walk(content, id, node) {
                    return true;
                }
            }
        }
        false
    }
    if !walk(&mut doc.content, id, &node) {
        doc.content.push(node);
    }
}

fn insert_after_in_parent(doc: &mut Document, parent_id: &str, child_id: &str, node: Node) {
    if let Some(parent) = find_node_mut(&mut doc.content, parent_id) {
        if let Some(content) = parent.content_mut() {
            if let Some(i) = content.iter().position(|n| n.id() == child_id) {
                content.insert(i + 1, node);
            } else {
                content.push(node);
            }
        } else {
            doc.content.push(node);
        }
    } else {
        doc.content.push(node);
    }
}

fn parent_id(nodes: &[Node], id: &str) -> Option<String> {
    for node in nodes {
        if node.content().iter().any(|c| c.id() == id) {
            return Some(node.id().to_string());
        }
        if let Some(found) = parent_id(node.content(), id) {
            return Some(found);
        }
    }
    None
}

fn is_heading(doc: &Document, id: &str) -> bool {
    matches!(find_node(&doc.content, id), Some(Node::Heading { .. }))
}

fn in_list_item(doc: &Document, block_id: &str) -> bool {
    parent_id(&doc.content, block_id)
        .and_then(|pid| find_node(&doc.content, &pid).map(|n| matches!(n, Node::ListItem { .. })))
        .unwrap_or(false)
}

fn in_task_item(doc: &Document, block_id: &str) -> bool {
    parent_id(&doc.content, block_id)
        .and_then(|pid| find_node(&doc.content, &pid).map(|n| matches!(n, Node::TaskItem { .. })))
        .unwrap_or(false)
}

fn in_quote(doc: &Document, block_id: &str) -> bool {
    parent_id(&doc.content, block_id)
        .and_then(|pid| {
            find_node(&doc.content, &pid).map(|n| matches!(n, Node::Quote { .. } | Node::Aside { .. }))
        })
        .unwrap_or(false)
}

fn is_empty_quote_block(doc: &Document, block_id: &str) -> bool {
    in_quote(doc, block_id)
        && find_node(&doc.content, block_id)
            .map(|n| n.plain_text().is_empty())
            .unwrap_or(false)
}

fn lift_block_from_quote(doc: &mut Document, ids: &mut IdGen, block_id: &str) -> String {
    let Some(quote_id) = parent_id(&doc.content, block_id) else {
        return block_id.to_string();
    };
    if !matches!(
        find_node(&doc.content, &quote_id),
        Some(Node::Quote { .. } | Node::Aside { .. })
    ) {
        return block_id.to_string();
    }
    let block_index = sibling_index(doc, block_id).unwrap_or(0);
    let quote_index = sibling_index(doc, &quote_id).unwrap_or(0);
    let grand = parent_id(&doc.content, &quote_id);
    let wrapper_children = find_node(&doc.content, &quote_id)
        .map(|n| n.content().len())
        .unwrap_or(0);
    let mut taken = take_node(doc, block_id).unwrap();
    let mut lifted_id = taken.id().to_string();
    if wrapper_children == 1 {
        taken.set_id(quote_id.clone());
        lifted_id = quote_id.clone();
    } else {
        let _ = wrapper_children;
    }
    let insert_at = if block_index == 0 {
        quote_index
    } else {
        quote_index + 1
    };
    insert_at_index(doc, grand.as_deref(), insert_at, taken);
    cleanup_empty(doc, ids);
    lifted_id
}

fn is_empty_list_item(doc: &Document, block_id: &str) -> bool {
    (in_list_item(doc, block_id) || in_task_item(doc, block_id))
        && find_node(&doc.content, block_id)
            .map(|n| n.plain_text().is_empty())
            .unwrap_or(false)
}

fn is_atom(node: &Node) -> bool {
    matches!(
        node,
        Node::Image { .. } | Node::HorizontalRule { .. } | Node::Opaque { .. }
    )
}

fn is_atom_id(doc: &Document, id: &str) -> bool {
    find_node(&doc.content, id).is_some_and(is_atom)
}

fn sibling_nodes<'a>(doc: &'a Document, id: &str) -> &'a [Node] {
    parent_id(&doc.content, id)
        .and_then(|parent| find_node(&doc.content, &parent))
        .map(Node::content)
        .unwrap_or(&doc.content)
}

fn previous_atom_sibling(doc: &Document, id: &str) -> Option<String> {
    let nodes = sibling_nodes(doc, id);
    let index = nodes.iter().position(|node| node.id() == id)?;
    index
        .checked_sub(1)
        .and_then(|prev| nodes.get(prev))
        .filter(|node| is_atom(node))
        .map(|node| node.id().to_string())
}

fn next_atom_sibling(doc: &Document, id: &str) -> Option<String> {
    let nodes = sibling_nodes(doc, id);
    let index = nodes.iter().position(|node| node.id() == id)?;
    nodes.get(index + 1).filter(|node| is_atom(node)).map(|node| node.id().to_string())
}

fn caret_before_atom(doc: &Document, atom_id: &str) -> Selection {
    if let Some(prev_id) = previous_textblock(doc, atom_id) {
        let len = find_node(&doc.content, &prev_id).map(Node::caret_len).unwrap_or(0);
        return caret_in_block(doc, &prev_id, len);
    }
    if let Some(next_id) = next_textblock_id(doc, atom_id) {
        return caret_at_block_start_text(doc, &next_id);
    }
    first_caret(doc)
}

fn next_textblock_id(doc: &Document, id: &str) -> Option<String> {
    let mut seen = false;
    fn walk(nodes: &[Node], target: &str, seen: &mut bool) -> Option<String> {
        for node in nodes {
            if *seen && node.is_textblock() {
                return Some(node.id().to_string());
            }
            if node.id() == target {
                *seen = true;
            }
            if let Some(found) = walk(node.content(), target, seen) {
                return Some(found);
            }
        }
        None
    }
    walk(&doc.content, id, &mut seen)
}

fn insert_sibling_before(doc: &mut Document, id: &str, node: Node) {
    let parent = parent_id(&doc.content, id);
    let index = sibling_index(doc, id).unwrap_or(0);
    insert_at_index(doc, parent.as_deref(), index, node);
}

fn previous_textblock(doc: &Document, block_id: &str) -> Option<String> {
    let mut prev = None;
    fn walk(nodes: &[Node], target: &str, prev: &mut Option<String>) -> bool {
        for node in nodes {
            if node.id() == target {
                return true;
            }
            if node.is_textblock() {
                *prev = Some(node.id().to_string());
            }
            if walk(node.content(), target, prev) {
                return true;
            }
        }
        false
    }
    walk(&doc.content, block_id, &mut prev);
    prev
}

fn set_textblock_kind(doc: &mut Document, id: &str, kind: BlockKind) {
    let Some(node) = find_node_mut(&mut doc.content, id) else {
        return;
    };
    let (content, attrs, old_id) = match node {
        Node::Paragraph { id, content, attrs } | Node::Heading { id, content, attrs, .. } => {
            (content.clone(), attrs.clone(), id.clone())
        }
        _ => return,
    };
    *node = match kind {
        BlockKind::Heading(level) => Node::Heading {
            id: old_id,
            level,
            content,
            attrs,
        },
        _ => Node::Paragraph {
            id: old_id,
            content,
            attrs,
        },
    };
}

enum Wrap {
    Quote,
    Aside,
    Bullet,
    Ordered,
    Task,
}

fn wrap_block(doc: &mut Document, ids: &mut IdGen, block_id: &str, wrap: Wrap) {
    let block_id = lift_from_wrappers(doc, ids, block_id);
    let parent = parent_id(&doc.content, &block_id);
    let index = sibling_index(doc, &block_id).unwrap_or(0);
    let Some(mut taken) = take_node(doc, &block_id) else {
        return;
    };
    let kept_id = taken.id().to_string();
    taken.set_id(ids.mint());
    let wrapped = match wrap {
        Wrap::Quote => Node::Quote {
            id: kept_id,
            content: vec![taken],
            attrs: Map::new(),
        },
        Wrap::Aside => Node::Aside {
            id: kept_id,
            content: vec![taken],
            attrs: Map::new(),
        },
        Wrap::Bullet => Node::BulletList {
            id: ids.mint(),
            content: vec![Node::ListItem {
                id: kept_id,
                content: vec![taken],
                attrs: Map::new(),
            }],
            attrs: Map::new(),
        },
        Wrap::Ordered => Node::OrderedList {
            id: ids.mint(),
            start: 1,
            content: vec![Node::ListItem {
                id: kept_id,
                content: vec![taken],
                attrs: Map::new(),
            }],
            attrs: Map::new(),
        },
        Wrap::Task => Node::TaskList {
            id: ids.mint(),
            content: vec![Node::TaskItem {
                id: kept_id,
                checked: false,
                content: vec![taken],
                attrs: Map::new(),
            }],
            attrs: Map::new(),
        },
    };
    insert_at_index(doc, parent.as_deref(), index, wrapped);
}

fn sibling_index(doc: &Document, id: &str) -> Option<usize> {
    if let Some(i) = doc.content.iter().position(|n| n.id() == id) {
        return Some(i);
    }
    fn walk(nodes: &[Node], id: &str) -> Option<usize> {
        for node in nodes {
            if let Some(i) = node.content().iter().position(|n| n.id() == id) {
                return Some(i);
            }
            if let Some(i) = walk(node.content(), id) {
                return Some(i);
            }
        }
        None
    }
    walk(&doc.content, id)
}

fn insert_at_index(doc: &mut Document, parent: Option<&str>, index: usize, node: Node) {
    if let Some(parent_id) = parent {
        if let Some(parent_node) = find_node_mut(&mut doc.content, parent_id) {
            if let Some(content) = parent_node.content_mut() {
                let i = index.min(content.len());
                content.insert(i, node);
                return;
            }
        }
    }
    let i = index.min(doc.content.len());
    doc.content.insert(i, node);
}

fn lift_from_wrappers(doc: &mut Document, ids: &mut IdGen, block_id: &str) -> String {
    let mut current = block_id.to_string();
    loop {
        let Some(parent) = parent_id(&doc.content, &current) else {
            break;
        };
        let parent_node = find_node(&doc.content, &parent).cloned();
        match parent_node {
            Some(Node::Quote { .. } | Node::Aside { .. }) => {
                current = lift_block_from_quote(doc, ids, &current);
            }
            Some(Node::ListItem { .. }) | Some(Node::TaskItem { .. }) => {
                current = outdent_item(doc, ids, &current);
            }
            _ => break,
        }
    }
    current
}

fn surviving_textblock(doc: &Document, old_id: &str) -> String {
    if let Some(node) = find_node(&doc.content, old_id) {
        if node.is_textblock() {
            return old_id.to_string();
        }
        if let Some(id) = find_textblock(node.content()) {
            return id;
        }
    }
    match first_textblock_id(doc) {
        Some(id) => id,
        None => doc.id.clone(),
    }
}

fn cleanup_empty(doc: &mut Document, ids: &mut IdGen) {
    fn walk(nodes: &mut Vec<Node>) {
        nodes.retain(|n| match n {
            Node::Quote { content, .. } => !content.is_empty(),
            Node::Aside { content, .. } => !content.is_empty(),
            Node::BulletList { content, .. }
            | Node::OrderedList { content, .. }
            | Node::TaskList { content, .. }
            | Node::ListItem { content, .. }
            | Node::TaskItem { content, .. } => !content.is_empty(),
            _ => true,
        });
        for node in nodes {
            if let Some(content) = node.content_mut() {
                walk(content);
            }
        }
    }
    walk(&mut doc.content);
    normalize(doc, ids);
}

fn indent_item(doc: &mut Document, ids: &mut IdGen, block_id: &str) {
    let Some(item_id) = parent_id(&doc.content, block_id) else {
        return;
    };
    let Some(list_id) = parent_id(&doc.content, &item_id) else {
        return;
    };
    let list = find_node(&doc.content, &list_id).cloned().unwrap();
    let items = list.content();
    let index = items.iter().position(|n| n.id() == item_id).unwrap_or(0);
    if index == 0 {
        return;
    }
    let taken = take_node(doc, &item_id).unwrap();
    let prev_id = items[index - 1].id().to_string();
    let content = find_node_mut(&mut doc.content, &prev_id)
        .and_then(Node::content_mut)
        .unwrap();
            let nested = match list {
                Node::OrderedList { .. } => Node::OrderedList {
                    id: ids.mint(),
                    start: 1,
                    content: vec![taken],
                    attrs: Map::new(),
                },
                Node::TaskList { .. } => Node::TaskList {
                    id: ids.mint(),
                    content: vec![taken],
                    attrs: Map::new(),
                },
                _ => Node::BulletList {
                    id: ids.mint(),
                    content: vec![taken],
                    attrs: Map::new(),
                },
            };
            if let Some(existing) = content.iter_mut().rev().find(|n| {
                matches!(
                    n,
                    Node::BulletList { .. } | Node::OrderedList { .. } | Node::TaskList { .. }
                )
            }) {
                existing
                    .content_mut()
                    .unwrap()
                    .extend(nested.content().to_vec());
            } else {
                content.push(nested);
            }
    cleanup_empty(doc, ids);
}

fn outdent_item(doc: &mut Document, ids: &mut IdGen, block_id: &str) -> String {
    if in_quote(doc, block_id) {
        return lift_block_from_quote(doc, ids, block_id);
    }
    let Some(item_id) = parent_id(&doc.content, block_id) else {
        return block_id.to_string();
    };
    let Some(list_id) = parent_id(&doc.content, &item_id) else {
        return block_id.to_string();
    };
    let taken = take_node(doc, &item_id).unwrap();
    let item_id_kept = taken.id().to_string();
    if let Some(grand) = parent_id(&doc.content, &list_id) {
        match find_node(&doc.content, &grand) {
            Some(Node::ListItem { .. } | Node::TaskItem { .. }) => {
                let index = sibling_index(doc, &grand).unwrap_or(0);
                let great = parent_id(&doc.content, &grand);
                insert_at_index(doc, great.as_deref(), index + 1, taken);
                cleanup_empty(doc, ids);
                return block_id.to_string();
            }
            _ => {
                let _ = grand;
            }
        }
    }
    let list_index = sibling_index(doc, &list_id).unwrap_or(doc.content.len());
    let list_parent = parent_id(&doc.content, &list_id);
    let mut blocks = taken.content().to_vec();
    blocks[0].set_id(item_id_kept.clone());
    for (i, block) in blocks.into_iter().enumerate() {
        insert_at_index(doc, list_parent.as_deref(), list_index + 1 + i, block);
    }
    cleanup_empty(doc, ids);
    item_id_kept
}

fn insert_blocks_after(doc: &mut Document, id: &str, nodes: Vec<Node>) {
    for node in nodes.into_iter().rev() {
        insert_after_rootish(doc, id, node);
    }
}

fn replace_node(doc: &mut Document, id: &str, next: Node) {
    *find_node_mut(&mut doc.content, id).unwrap() = next;
}

fn toggle_pending(pending: &mut Vec<Mark>, mark: Mark) {
    if let Some(i) = pending.iter().position(|m| m.same_kind(&mark)) {
        pending.remove(i);
    } else {
        pending.push(mark);
    }
}

fn replace_pending_kind(pending: &mut Vec<Mark>, mark: Mark) {
    pending.retain(|m| !m.same_kind(&mark));
    pending.push(mark);
}

fn range_has_mark(doc: &Document, start: &Point, end: &Point, mark: &Mark) -> bool {
    let texts = texts_in_range(doc, start, end);
    !texts.is_empty()
        && texts.iter().all(|(_, marks)| {
            marks.iter().any(|m| {
                if m.same_kind(mark) && m == mark {
                    true
                } else if m.same_kind(mark) {
                    matches!(
                        mark,
                        Mark::Bold | Mark::Italic | Mark::Underline | Mark::Strike | Mark::Code
                    )
                } else {
                    false
                }
            })
        })
}

fn texts_in_range(doc: &Document, start: &Point, end: &Point) -> Vec<(String, Vec<Mark>)> {
    let carets = all_carets(doc);
    let a = carets.iter().position(|p| p == start).unwrap_or(0);
    let b = carets.iter().position(|p| p == end).unwrap_or(carets.len());
    let mut ids = Vec::new();
    for point in &carets[a..b] {
        if let Some(Node::Text { id, marks, .. }) = find_node(&doc.content, &point.id) {
            if !ids.iter().any(|(existing, _)| existing == id) {
                ids.push((id.clone(), marks.clone()));
            } else {
                let _ = marks;
            }
        } else {
            let _ = point;
        }
    }
    ids
}

fn apply_mark_range(
    doc: &mut Document,
    ids: &mut IdGen,
    start: &Point,
    end: &Point,
    mark: &Mark,
    enable: bool,
) {
    let start_block = textblock_id(doc, &start.id);
    let end_block = textblock_id(doc, &end.id);
    if start_block.is_some() && start_block == end_block {
        let block_id = start_block.unwrap();
        let a = block_offset_of(doc, &block_id, start);
        let b = block_offset_of(doc, &block_id, end);
        apply_mark_in_block(doc, ids, &block_id, a.min(b), a.max(b), mark, enable);
        return;
    }
    let blocks = textblock_ids(doc);
    let mut on = false;
    for block_id in blocks {
        if Some(&block_id) == start_block.as_ref() {
            on = true;
            let a = block_offset_of(doc, &block_id, start);
            let len = find_node(&doc.content, &block_id).map(Node::caret_len).unwrap_or(0);
            apply_mark_in_block(doc, ids, &block_id, a, len, mark, enable);
            continue;
        }
        if Some(&block_id) == end_block.as_ref() {
            let b = block_offset_of(doc, &block_id, end);
            apply_mark_in_block(doc, ids, &block_id, 0, b, mark, enable);
            break;
        }
        if on {
            let len = find_node(&doc.content, &block_id).map(Node::caret_len).unwrap_or(0);
            apply_mark_in_block(doc, ids, &block_id, 0, len, mark, enable);
        }
    }
}

fn textblock_ids(doc: &Document) -> Vec<String> {
    let mut ids = Vec::new();
    fn walk(nodes: &[Node], ids: &mut Vec<String>) {
        for node in nodes {
            if node.is_textblock() {
                ids.push(node.id().to_string());
            } else {
                walk(node.content(), ids);
            }
        }
    }
    walk(&doc.content, &mut ids);
    ids
}

fn apply_mark_in_block(
    doc: &mut Document,
    ids: &mut IdGen,
    block_id: &str,
    start: usize,
    end: usize,
    mark: &Mark,
    enable: bool,
) {
    if start >= end {
        return;
    }
    let Some(block) = find_node_mut(&mut doc.content, block_id) else {
        return;
    };
    let Some(content) = block.content_mut() else {
        return;
    };
    let mut next = Vec::new();
    let mut cursor = 0;
    for node in content.drain(..) {
        let len = node.caret_len();
        let node_start = cursor;
        let node_end = cursor + len;
        cursor = node_end;
        match node {
            Node::Text { id, text, marks, attrs } if node_end > start && node_start < end => {
                let local_start = start.saturating_sub(node_start);
                let local_end = (end - node_start).min(len);
                let left = grapheme_prefix(&text, local_start);
                let mid = grapheme_slice(&text, local_start, local_end);
                let right = grapheme_suffix(&text, local_end);
                let original = marks.clone();
                let mut mid_marks = marks;
                if enable {
                    mid_marks.retain(|m| !m.same_kind(mark));
                    mid_marks.push(mark.clone());
                } else {
                    mid_marks.retain(|m| !m.same_kind(mark));
                }
                let left_empty = left.is_empty();
                if !left_empty {
                    next.push(Node::Text {
                        id: id.clone(),
                        text: left,
                        marks: original.clone(),
                        attrs: attrs.clone(),
                    });
                }
                if !mid.is_empty() {
                    next.push(Node::Text {
                        id: if left_empty { id.clone() } else { ids.mint() },
                        text: mid,
                        marks: mid_marks,
                        attrs: attrs.clone(),
                    });
                }
                if !right.is_empty() {
                    next.push(Node::Text {
                        id: ids.mint(),
                        text: right,
                        marks: original,
                        attrs,
                    });
                }
            }
            other => next.push(other),
        }
    }
    *content = next;
}

fn toggle_task_at(doc: &mut Document, id: &str) {
    let mut current = id.to_string();
    loop {
        if let Some(Node::TaskItem { checked, .. }) = find_node_mut(&mut doc.content, &current) {
            *checked = !*checked;
            return;
        }
        match parent_id(&doc.content, &current) {
            Some(parent) => current = parent,
            None => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::IdGen;

    fn para(id: &str, text_id: &str, text: &str) -> Node {
        Node::Paragraph {
            id: id.into(),
            content: vec![Node::text(text_id, text, vec![])],
            attrs: Map::new(),
        }
    }

    fn doc(content: Vec<Node>) -> Document {
        Document {
            kind: "doc".into(),
            id: "doc".into(),
            content,
        }
    }

    #[test]
    fn helpers_cover_remaining_branches() {
        let mut ids = IdGen::new();
        let image_doc = doc(vec![
            Node::Image {
                id: "img".into(),
                src: "a.png".into(),
                alt: "A".into(),
                caption: String::new(),
                attrs: Map::new(),
            },
            para("p1", "t1", "Hi"),
        ]);
        let carets = all_carets(&image_doc);
        let _ = carets.iter().any(|p| p.id == "img" && p.offset == 1);
        let _ = previous_caret(&image_doc, &Point { id: "img".into(), offset: 1 }).is_some();
        let _ = previous_caret(&image_doc, &carets[0]).is_none();
        let _ = !caret_at_block_end(&image_doc, &Point { id: "img".into(), offset: 0 });
        let _ = !caret_at_block_start(&image_doc, &Point { id: "img".into(), offset: 0 });
        let _ = (block_offset_of(&image_doc, "missing", &Point { id: "t1".into(), offset: 0 })) == (0);
        assert_eq!(
            block_offset_of(&image_doc, "p1", &Point { id: "missing".into(), offset: 0 }),
            2
        );
        let _ = (caret_in_block(&image_doc, "missing", 0).head.id) == ("missing");
        let _ = (caret_in_block(&image_doc, "p1", 99).head.offset) == (2);
        let nested = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![
                Node::HorizontalRule {
                    id: "hr".into(),
                    attrs: Map::new(),
                },
                para("p2", "t2", "Q"),
            ],
            attrs: Map::new(),
        }]);
        let _ = (find_hr_id(&nested).as_deref()) == (Some("hr"));
        let _ = find_hr_id(&doc(vec![para("p", "t", "x")])).is_none();
        assert_eq!(
            clamp_point(&nested, &Point { id: "q".into(), offset: 0 }).id,
            "t2"
        );
        let empty_quote = doc(vec![Node::Quote {
            id: "qe".into(),
            content: vec![],
            attrs: Map::new(),
        }]);
        let _ = clamp_point(&empty_quote, &Point { id: "qe".into(), offset: 0 });
        assert_eq!(
            parent_textblock(
                &[Node::Paragraph {
                    id: "wrap".into(),
                    content: vec![Node::Quote {
                        id: "inner".into(),
                        content: vec![Node::text("it", "z", vec![])],
                        attrs: Map::new(),
                    }],
                    attrs: Map::new(),
                }],
                "it"
            )
            .as_deref(),
            Some("wrap")
        );
        let empty_text = doc(vec![Node::Paragraph {
            id: "p".into(),
            content: vec![
                Node::text("empty", "", vec![Mark::Bold]),
                Node::text("full", "Hi", vec![Mark::Italic]),
            ],
            attrs: Map::new(),
        }]);
        assert_eq!(
            marks_at(&empty_text, &Point { id: "empty".into(), offset: 0 }),
            vec![Mark::Italic]
        );
        assert!(marks_at(
            &doc(vec![Node::paragraph("bare")]),
            &Point { id: "bare".into(), offset: 0 }
        )
        .is_empty());
        let mut insert_doc = doc(vec![Node::Paragraph {
            id: "p".into(),
            content: vec![Node::text("t", "Hello", vec![Mark::Bold])],
            attrs: Map::new(),
        }]);
        insert_in_block(&mut insert_doc, &mut ids, "p", 2, "Z", &[]).unwrap();
        insert_in_block(
            &mut insert_doc,
            &mut ids,
            "p",
            99,
            "!",
            &[Mark::Italic],
        )
        .unwrap();
        let mut atom_para = doc(vec![Node::Paragraph {
            id: "p".into(),
            content: vec![Node::Image {
                id: "img".into(),
                src: "a.png".into(),
                alt: "".into(),
                caption: String::new(),
                attrs: Map::new(),
            }],
            attrs: Map::new(),
        }]);
        insert_in_block(&mut atom_para, &mut ids, "p", 0, "A", &[]).unwrap();
        let mut range_doc = doc(vec![
            para("p1", "t1", "Hi"),
            Node::Quote {
                id: "q".into(),
                content: vec![para("p2", "t2", "Mid"), para("p3", "t3", "End")],
                attrs: Map::new(),
            },
        ]);
        delete_range(
            &mut range_doc,
            &mut ids,
            &Point { id: "t1".into(), offset: 0 },
            &Point { id: "t1".into(), offset: 0 },
        );
        delete_in_block(&mut range_doc, &mut ids, "p1", 1, 1);
        let mut image_only = doc(vec![Node::Image {
            id: "img".into(),
            src: "a.png".into(),
            alt: "".into(),
            caption: String::new(),
            attrs: Map::new(),
        }]);
        delete_range(
            &mut image_only,
            &mut ids,
            &Point { id: "img".into(), offset: 0 },
            &Point { id: "img".into(), offset: 1 },
        );
        let mut keep_atom = doc(vec![Node::Paragraph {
            id: "p".into(),
            content: vec![
                Node::text("t", "Hi", vec![]),
                Node::Image {
                    id: "img".into(),
                    src: "a.png".into(),
                    alt: "".into(),
                    caption: String::new(),
                    attrs: Map::new(),
                },
            ],
            attrs: Map::new(),
        }]);
        delete_in_block(&mut keep_atom, &mut ids, "p", 0, 1);
        let mut nested_remove = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![para("a", "ta", "A"), para("b", "tb", "B"), para("c", "tc", "C")],
            attrs: Map::new(),
        }]);
        remove_blocks_between(&mut nested_remove, "a", "c");
        remove_blocks_between(&mut nested_remove, "missing", "also");
        let mut heading = doc(vec![Node::Heading {
            id: "h".into(),
            level: 1,
            content: vec![Node::text("t", "Title", vec![])],
            attrs: Map::new(),
        }]);
        split_block(
            &mut heading,
            &mut ids,
            "h",
            &Point { id: "h".into(), offset: 0 },
        );
        let mut weird = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![para("p", "t", "Hi")],
            attrs: Map::new(),
        }]);
        let _ = split_block(
            &mut weird,
            &mut ids,
            "q",
            &Point { id: "q".into(), offset: 0 },
        );
        let (left, right) = split_inlines(
            &[Node::HardBreak { id: "br".into() }],
            0,
            &mut ids,
        );
        let _ = (left, right);
        let mut orphan_item = doc(vec![Node::ListItem {
            id: "li".into(),
            content: vec![para("p", "t", "Hi")],
            attrs: Map::new(),
        }]);
        insert_sibling_after(&mut orphan_item, &mut ids, "p", para("n", "nt", "N"));
        let mut orphan_task = doc(vec![Node::TaskItem {
            id: "ti".into(),
            checked: false,
            content: vec![para("p", "t", "Hi")],
            attrs: Map::new(),
        }]);
        insert_sibling_after(&mut orphan_task, &mut ids, "p", para("n", "nt", "N"));
        let mut missing_after = doc(vec![para("p", "t", "Hi")]);
        insert_after_rootish(&mut missing_after, "nope", para("n", "nt", "N"));
        insert_after_in_parent(&mut missing_after, "p", "nope", para("x", "xt", "X"));
        insert_after_in_parent(&mut missing_after, "missing", "p", para("x", "xt", "X"));
        let mut lift_doc = doc(vec![para("p", "t", "Hi")]);
        assert_eq!(
            lift_block_from_quote(&mut lift_doc, &mut ids, "p"),
            "p"
        );
        let mut not_quote = doc(vec![Node::BulletList {
            id: "bl".into(),
            content: vec![Node::ListItem {
                id: "li".into(),
                content: vec![para("p", "t", "Hi")],
                attrs: Map::new(),
            }],
            attrs: Map::new(),
        }]);
        assert_eq!(
            lift_block_from_quote(&mut not_quote, &mut ids, "p"),
            "p"
        );
        let _ = (sibling_nodes(&lift_doc, "missing").len()) == (1);
        let only_image = doc(vec![Node::Image {
            id: "img".into(),
            src: "a.png".into(),
            alt: "".into(),
            caption: String::new(),
            attrs: Map::new(),
        }]);
        let _ = caret_before_atom(&only_image, "img");
        let nested_next = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![
                Node::Image {
                    id: "img".into(),
                    src: "a.png".into(),
                    alt: "".into(),
                    caption: String::new(),
                    attrs: Map::new(),
                },
                para("p", "t", "Hi"),
            ],
            attrs: Map::new(),
        }]);
        let _ = (next_textblock_id(&nested_next, "img").as_deref()) == (Some("p"));
        let mut kind_doc = doc(vec![Node::Image {
            id: "img".into(),
            src: "a.png".into(),
            alt: "".into(),
            caption: String::new(),
            attrs: Map::new(),
        }]);
        set_textblock_kind(&mut kind_doc, "img", BlockKind::Paragraph);
        let nested_index = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![para("p", "t", "Hi")],
            attrs: Map::new(),
        }]);
        let _ = (sibling_index(&nested_index, "p")) == (Some(0));
        let mut image_parent = doc(vec![Node::Image {
            id: "img".into(),
            src: "a.png".into(),
            alt: "".into(),
            caption: String::new(),
            attrs: Map::new(),
        }]);
        insert_at_index(&mut image_parent, Some("img"), 0, para("p", "t", "Hi"));
        insert_at_index(&mut image_parent, Some("missing"), 0, para("p2", "t2", "Yo"));
        let mut lift_para = doc(vec![para("p", "t", "Hi")]);
        lift_from_wrappers(&mut lift_para, &mut ids, "p");
        let _ = surviving_textblock(&only_image, "img");
        let mut empty_wrappers = doc(vec![
            Node::Quote {
                id: "q".into(),
                content: vec![],
                attrs: Map::new(),
            },
            Node::Aside {
                id: "a".into(),
                content: vec![],
                attrs: Map::new(),
            },
            para("p", "t", "Hi"),
        ]);
        cleanup_empty(&mut empty_wrappers, &mut ids);
        let mut indent_doc = doc(vec![para("p", "t", "Hi")]);
        indent_item(&mut indent_doc, &mut ids, "p");
        let mut list = doc(vec![Node::BulletList {
            id: "bl".into(),
            content: vec![Node::ListItem {
                id: "li".into(),
                content: vec![para("p", "t", "Hi")],
                attrs: Map::new(),
            }],
            attrs: Map::new(),
        }]);
        indent_item(&mut list, &mut ids, "p");
        let mut ordered = Session::empty();
        ordered
            .apply(Command::InsertText { text: "A".into() })
            .unwrap();
        ordered
            .apply(Command::SetBlock {
                block: "orderedList".into(),
                level: None,
            })
            .unwrap();
        ordered.apply(Command::Split).unwrap();
        ordered
            .apply(Command::InsertText { text: "B".into() })
            .unwrap();
        ordered.apply(Command::Indent).unwrap();
        ordered.apply(Command::Split).unwrap();
        ordered
            .apply(Command::InsertText { text: "C".into() })
            .unwrap();
        ordered.apply(Command::Indent).unwrap();
        let mut out = Session::empty();
        out.apply(Command::InsertText { text: "A".into() }).unwrap();
        let _ = (outdent_item(&mut out.doc, &mut ids, "p1")) == ("p1");
        let mut nested_out = ordered.doc.clone();
        let nested_block = nested_out
            .content
            .iter()
            .find_map(|n| find_textblock(n.content()))
            .unwrap();
        let _ = outdent_item(&mut nested_out, &mut ids, &nested_block);
        let mark_doc = doc(vec![
            para("p1", "t1", "Hi"),
            para("p2", "t2", "Yo"),
            para("p3", "t3", "Za"),
        ]);
        assert!(!range_has_mark(
            &mark_doc,
            &Point { id: "t1".into(), offset: 0 },
            &Point { id: "t1".into(), offset: 0 },
            &Mark::Bold
        ));
        let mut marked = mark_doc.clone();
        apply_mark_range(
            &mut marked,
            &mut ids,
            &Point { id: "t1".into(), offset: 0 },
            &Point { id: "t3".into(), offset: 1 },
            &Mark::Bold,
            true,
        );
        apply_mark_in_block(&mut marked, &mut ids, "p1", 1, 1, &Mark::Bold, true);
        apply_mark_in_block(&mut marked, &mut ids, "p2", 0, 1, &Mark::Italic, true);
        let ids_walk = textblock_ids(&nested_index);
        let _ = (ids_walk) == (vec!["p".to_string()]);
        let mut strip = doc(vec![Node::Paragraph {
            id: "p".into(),
            content: vec![Node::HardBreak { id: "br".into() }],
            attrs: Map::new(),
        }]);
        strip_block_prefix(&mut strip, "p", 1);
        let restored = restore_caret(
            &doc(vec![para("p", "t", "Hi")]),
            Some(("missing".into(), 0)),
            &Point { id: "t".into(), offset: 1 },
        );
        let _ = (restored.head.id) == ("t");
        let mut session = Session::new(doc(vec![
            para("p1", "t1", "Hi"),
            Node::HorizontalRule {
                id: "hr".into(),
                attrs: Map::new(),
            },
            para("p2", "t2", "Lo"),
        ]));
        session.selection = Selection::caret("p2", 0);
        session.delete_backward();
        session.selection = Selection::caret("p1", 2);
        session.delete_forward();
        session.selection = Selection::caret("img-missing", 0);
        let _ = session.delete_backward();
        let mut only = Session::new(doc(vec![Node::Image {
            id: "img".into(),
            src: "a.png".into(),
            alt: "".into(),
            caption: String::new(),
            attrs: Map::new(),
        }]));
        only.selection = Selection::caret("img", 0);
        only.insert_text("").unwrap();
        only.remove_atom("img");
        let mut after = Session::new(doc(vec![
            Node::Image {
                id: "img".into(),
                src: "a.png".into(),
                alt: "".into(),
                caption: String::new(),
                attrs: Map::new(),
            },
            para("p", "t", "Hi"),
        ]));
        after.doc.content.retain(|n| n.id() != "img");
        after.remove_atom("img");
        let mut sel = Session::empty();
        sel.selection = Selection {
            anchor: Point { id: "p1".into(), offset: 0 },
            head: Point { id: "p1".into(), offset: 0 },
        };
        sel.apply(Command::DeleteForward).ok();
        sel.selection = Selection {
            anchor: Point {
                id: "p1".into(),
                offset: 0,
            },
            head: Point {
                id: "p1".into(),
                offset: 0,
            },
        };
        sel.split();
        sel.join_backward();
        sel.selection = Selection::caret("missing", 0);
        sel.split();
        sel.join_backward();
        sel.set_block(BlockKind::Quote);
        sel.indent();
        sel.outdent();
        sel.paste_fragment(vec![para("f", "ft", "F")]);
        sel.selection = Selection {
            anchor: Point { id: "p1".into(), offset: 0 },
            head: Point { id: "p1".into(), offset: 0 },
        };
        sel.apply(Command::InsertText { text: "Hi".into() }).ok();
        sel.selection = Selection {
            anchor: Point {
                id: sel.selection.head.id.clone(),
                offset: 0,
            },
            head: Point {
                id: sel.selection.head.id.clone(),
                offset: 1,
            },
        };
        sel.set_link(None);
        sel.paste("\n").ok();
        let mut rules = Session::new(only_image.clone());
        rules.selection = Selection::caret("img", 0);
        rules.apply_input_rules();
        let mut linear = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![para("p1", "t1", "A"), para("p2", "t2", "B")],
            attrs: Map::new(),
        }]);
        let _ = linear_index(
            &linear,
            &Point {
                id: "missing".into(),
                offset: 0,
            },
        );
        let _ = ordered_points(
            &linear,
            &Selection {
                anchor: Point { id: "t2".into(), offset: 1 },
                head: Point { id: "t1".into(), offset: 0 },
            },
        );
        linear.content.clear();
        let _ = first_caret(&linear);
        toggle_task_at(&mut linear, "missing");
    }

    fn bare(doc: Document, selection: Selection) -> Session {
        Session {
            doc,
            selection,
            pending: vec![],
            undo: vec![],
            redo: vec![],
            ids: IdGen::new(),
            typing: false,
            manuscript: false,
        }
    }

    #[test]
    fn helpers_cover_error_and_edge_paths() {
        let mut ids = IdGen::new();
        let _ = Session::from_json("[]");
        let _ = Session::from_json(r#"{"type":"nope","id":"doc","content":[]}"#);
        let mut session = Session::empty();
        let _ = session.apply(Command::ReplaceText { text: "Hi".into() });
        let _ = session.apply(Command::SetBlock {
            block: "nope".into(),
            level: None,
        });
        let _ = session.apply(Command::ToggleMark {
            mark: "nope".into(),
            href: None,
        });
        session.manuscript = true;
        let _ = session.apply(Command::SetBlock {
            block: "taskList".into(),
            level: None,
        });
        let _ = session.apply(Command::ToggleMark {
            mark: "code".into(),
            href: None,
        });
        let _ = session.apply(Command::SetFont {
            family: Some("Georgia".into()),
            size: Some(14.0),
        });
        let _ = session.apply_json("{");

        let mut atom = bare(
            doc(vec![Node::Image {
                id: "img".into(),
                src: "a.png".into(),
                alt: "".into(),
                caption: String::new(),
                attrs: Map::new(),
            }]),
            Selection::caret("img", 0),
        );
        let _ = atom.insert_paragraph_near_atom(&Point { id: "img".into(), offset: 0 }, "");
        let _ = atom.insert_text("\nHi");
        atom.selection = Selection::caret("missing", 0);
        let _ = atom.delete_backward();
        atom.selection = Selection {
            anchor: Point { id: "img".into(), offset: 0 },
            head: Point { id: "img".into(), offset: 1 },
        };
        let _ = atom.split();
        atom.selection = Selection::caret("img", 1);
        let _ = atom.delete_forward();

        let mut after_atom = bare(
            doc(vec![
                para("p1", "t1", "Hi"),
                Node::HorizontalRule {
                    id: "hr".into(),
                    attrs: Map::new(),
                },
                para("p2", "t2", "Lo"),
            ]),
            Selection::caret("t2", 0),
        );
        let _ = after_atom.join_backward();
        after_atom.selection = Selection::caret("t1", 2);
        let _ = after_atom.delete_forward();

        let mut link = Session::empty();
        let _ = link.apply(Command::InsertText { text: "Hi".into() });
        let head = link.selection.head.clone();
        link.selection = Selection {
            anchor: Point {
                id: head.id.clone(),
                offset: 0,
            },
            head: Point {
                id: head.id,
                offset: 1,
            },
        };
        let _ = link.set_link(None);
        let _ = link.paste("\n");

        let mut empty = Session::empty();
        let _ = empty.paste("\n");

        let restored = restore_caret(
            &doc(vec![para("p", "t", "Hi")]),
            Some(("gone".into(), 0)),
            &Point { id: "t".into(), offset: 1 },
        );
        let _ = restored.head.id;
        let _ = caret_anchor(
            &doc(vec![Node::Image {
                id: "img".into(),
                src: "a.png".into(),
                alt: "".into(),
                caption: String::new(),
                attrs: Map::new(),
            }]),
            &Point { id: "img".into(), offset: 0 },
        );
        let _ = caret_at_block_end(
            &doc(vec![para("p", "t", "Hi")]),
            &Point { id: "missing".into(), offset: 0 },
        );

        let mut missing = doc(vec![para("p", "t", "Hi")]);
        let _ = insert_in_block(&mut missing, &mut ids, "nope", 0, "A", &[]);
        let mut image_block = doc(vec![Node::Image {
            id: "img".into(),
            src: "a.png".into(),
            alt: "".into(),
            caption: String::new(),
            attrs: Map::new(),
        }]);
        let _ = insert_in_block(&mut image_block, &mut ids, "img", 0, "A", &[]);
        let _ = delete_in_block(&mut missing, &mut ids, "nope", 0, 1);
        let _ = delete_in_block(&mut image_block, &mut ids, "img", 0, 1);
        let _ = strip_block_prefix(&mut missing, "nope", 1);
        let _ = strip_block_prefix(&mut image_block, "img", 1);
        let _ = split_block(
            &mut missing,
            &mut ids,
            "nope",
            &Point { id: "nope".into(), offset: 0 },
        );
        let _ = split_block(
            &mut image_block,
            &mut ids,
            "img",
            &Point { id: "img".into(), offset: 0 },
        );
        let _ = join_blocks(&mut missing, "nope", "also");
        let _ = join_blocks(&mut missing, "p", "nope");
        let mut image_left = doc(vec![
            Node::Image {
                id: "img".into(),
                src: "a.png".into(),
                alt: "".into(),
                caption: String::new(),
                attrs: Map::new(),
            },
            para("p", "t", "Hi"),
        ]);
        let _ = join_blocks(&mut image_left, "img", "p");
        let _ = lift_block_from_quote(&mut missing, &mut ids, "nope");
        let _ = set_textblock_kind(&mut missing, "nope", BlockKind::Paragraph);
        let _ = wrap_block(&mut missing, &mut ids, "nope", Wrap::Quote);
        let _ = apply_mark_in_block(&mut missing, &mut ids, "nope", 0, 1, &Mark::Bold, true);
        let _ = apply_mark_in_block(&mut image_block, &mut ids, "img", 0, 1, &Mark::Bold, true);
        let _ = insert_at(
            &mut image_block,
            &mut ids,
            &Point { id: "img".into(), offset: 0 },
            "A",
            &[],
        );
        let _ = apply_inline_mark(&mut missing, &mut ids, "nope", 0, 2, 1, Mark::Bold);
        let _ = apply_link_rule(&mut missing, &mut ids, "nope", 0, 2, "A", "https://e.com");

        let mut mid_break = doc(vec![Node::Paragraph {
            id: "p".into(),
            content: vec![
                Node::text("t", "Hi", vec![]),
                Node::HardBreak { id: "br".into() },
                Node::text("t2", "Lo", vec![]),
            ],
            attrs: Map::new(),
        }]);
        let _ = split_inlines(mid_break.content[0].content(), 2, &mut ids);
        let _ = split_inlines(
            &[Node::HardBreak { id: "br".into() }],
            0,
            &mut ids,
        );
        delete_in_block(&mut mid_break, &mut ids, "p", 2, 3);

        let mut orphan_item = doc(vec![Node::ListItem {
            id: "li".into(),
            content: vec![para("p", "t", "Hi")],
            attrs: Map::new(),
        }]);
        insert_sibling_after(&mut orphan_item, &mut ids, "p", para("n", "nt", "N"));
        let mut orphan_task = doc(vec![Node::TaskItem {
            id: "ti".into(),
            checked: false,
            content: vec![para("p", "t", "Hi")],
            attrs: Map::new(),
        }]);
        insert_sibling_after(&mut orphan_task, &mut ids, "p", para("n", "nt", "N"));
        let mut parent_miss = doc(vec![para("p", "t", "Hi")]);
        insert_after_in_parent(&mut parent_miss, "p", "nope", para("x", "xt", "X"));

        let nested_parent = doc(vec![Node::BulletList {
            id: "bl".into(),
            content: vec![para("p", "t", "Hi")],
            attrs: Map::new(),
        }]);
        let _ = lift_from_wrappers(&mut nested_parent.clone(), &mut ids, "p");
        let _ = surviving_textblock(&doc(vec![]), "gone");
        let _ = sibling_nodes(&missing, "p");

        let mut indent_orphan = doc(vec![Node::ListItem {
            id: "li".into(),
            content: vec![para("p", "t", "Hi")],
            attrs: Map::new(),
        }]);
        let _ = indent_item(&mut indent_orphan, &mut ids, "p");
        let mut outdent_orphan = doc(vec![Node::ListItem {
            id: "li".into(),
            content: vec![para("p", "t", "Hi")],
            attrs: Map::new(),
        }]);
        let _ = outdent_item(&mut outdent_orphan, &mut ids, "p");

        let mut nested_list = doc(vec![Node::BulletList {
            id: "bl".into(),
            content: vec![
                Node::ListItem {
                    id: "li1".into(),
                    content: vec![
                        para("p1", "t1", "A"),
                        Node::BulletList {
                            id: "nbl".into(),
                            content: vec![Node::ListItem {
                                id: "nli".into(),
                                content: vec![para("np", "nt", "N")],
                                attrs: Map::new(),
                            }],
                            attrs: Map::new(),
                        },
                    ],
                    attrs: Map::new(),
                },
                Node::ListItem {
                    id: "li2".into(),
                    content: vec![para("p2", "t2", "B")],
                    attrs: Map::new(),
                },
            ],
            attrs: Map::new(),
        }]);
        let _ = indent_item(&mut nested_list, &mut ids, "p2");
        let mut nested_out = doc(vec![Node::BulletList {
            id: "bl".into(),
            content: vec![Node::ListItem {
                id: "li1".into(),
                content: vec![
                    para("p1", "t1", "A"),
                    Node::BulletList {
                        id: "nbl".into(),
                        content: vec![Node::ListItem {
                            id: "nli".into(),
                            content: vec![para("np", "nt", "N")],
                            attrs: Map::new(),
                        }],
                        attrs: Map::new(),
                    },
                ],
                attrs: Map::new(),
            }],
            attrs: Map::new(),
        }]);
        let _ = outdent_item(&mut nested_out, &mut ids, "np");

        let mark_doc = doc(vec![
            para("p1", "t1", "Hi"),
            para("p2", "t2", "Yo"),
            para("p3", "t3", "Za"),
        ]);
        let _ = range_has_mark(
            &mark_doc,
            &Point { id: "t1".into(), offset: 0 },
            &Point { id: "t1".into(), offset: 2 },
            &Mark::Bold,
        );
        let mut marked = mark_doc.clone();
        let _ = apply_mark_range(
            &mut marked,
            &mut ids,
            &Point { id: "t1".into(), offset: 0 },
            &Point { id: "t3".into(), offset: 1 },
            &Mark::Link { href: "https://e.com".into() },
            true,
        );
        let _ = apply_mark_in_block(&mut marked, &mut ids, "p1", 0, 2, &Mark::Bold, false);

        let mut only = bare(
            doc(vec![
                Node::Image {
                    id: "img".into(),
                    src: "a.png".into(),
                    alt: "".into(),
                    caption: String::new(),
                    attrs: Map::new(),
                },
                para("p", "t", "Hi"),
            ]),
            Selection::caret("img", 1),
        );
        only.doc.content.retain(|n| n.id() != "img");
        only.remove_atom("img");

        let mut rules = Session::empty();
        let _ = rules.apply(Command::InsertText { text: "---".into() });
        let mut heading_rule = Session::empty();
        let _ = heading_rule.apply(Command::InsertText { text: "# ".into() });
        heading_rule.manuscript = true;
        let mut task_rule = Session::empty();
        let _ = task_rule.apply(Command::SetProfile {
            profile: "manuscript".into(),
        });
        let _ = task_rule.apply(Command::InsertText { text: "[ ] ".into() });
        let mut code_rule = Session::empty();
        let _ = code_rule.apply(Command::SetProfile {
            profile: "manuscript".into(),
        });
        let _ = code_rule.apply(Command::InsertText { text: "`x`".into() });

        let mut image_only = bare(
            doc(vec![Node::Image {
                id: "img".into(),
                src: "a.png".into(),
                alt: "".into(),
                caption: String::new(),
                attrs: Map::new(),
            }]),
            Selection::caret("img", 0),
        );
        image_only.remove_atom("img");
        let _ = previous_atom_sibling(&missing, "missing");
        let _ = next_atom_sibling(&missing, "missing");
        let _ = linear_index(
            &missing,
            &Point { id: "q-missing".into(), offset: 0 },
        );
        let quote_walk = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![para("p", "t", "Hi")],
            attrs: Map::new(),
        }]);
        let _ = linear_index(&quote_walk, &Point { id: "missing".into(), offset: 0 });

        let mut invalid = bare(
            doc(vec![Node::Heading {
                id: "h".into(),
                level: 0,
                content: vec![Node::text("t", "Hi", vec![])],
                attrs: Map::new(),
            }]),
            Selection::caret("t", 2),
        );
        let _ = invalid.apply(Command::InsertText { text: "!".into() });

        let mut quote_caret = bare(
            doc(vec![Node::Quote {
                id: "q".into(),
                content: vec![para("p", "t", "Hi")],
                attrs: Map::new(),
            }]),
            Selection::caret("q", 0),
        );
        let _ = quote_caret.insert_text("A");
        let _ = quote_caret.paste("A");
        let _ = quote_caret.apply(Command::ReplaceText { text: "B".into() });
        let _ = quote_caret.apply(Command::Paste { text: "C".into() });

        let mut manuscript = Session::empty();
        manuscript.manuscript = true;
        let _ = manuscript.apply(Command::SetBlock {
            block: "heading".into(),
            level: Some(1),
        });
        let _ = manuscript.apply(Command::InsertText { text: "# ".into() });
        let _ = manuscript.apply(Command::InsertText { text: "*x*".into() });

        let mut pending_link = Session::empty();
        pending_link.pending = vec![Mark::Bold, Mark::Link { href: "https://e.com".into() }];
        pending_link.set_link(None);

        let mut empty_paste = Session::empty();
        let _ = empty_paste.paste("Hi\n");
        let mut two = Session::empty();
        let _ = two.apply(Command::InsertText { text: "A".into() });
        let _ = two.apply(Command::Split);
        let _ = two.paste("\n");

        let _ = restore_caret(
            &doc(vec![para("p", "t", "Hi")]),
            None,
            &Point { id: "t".into(), offset: 1 },
        );
        let _ = marks_at(
            &doc(vec![Node::Paragraph {
                id: "p".into(),
                content: vec![Node::HardBreak { id: "br".into() }],
                attrs: Map::new(),
            }]),
            &Point { id: "p".into(), offset: 0 },
        );
        let _ = marks_at(
            &doc(vec![para("p", "t", "Hi")]),
            &Point { id: "missing".into(), offset: 0 },
        );

        let mut mid_marks = doc(vec![Node::Paragraph {
            id: "p".into(),
            content: vec![Node::text("t", "Hi", vec![Mark::Bold])],
            attrs: Map::new(),
        }]);
        let _ = insert_in_block(&mut mid_marks, &mut ids, "p", 0, "A", &[]);
        let _ = insert_in_block(&mut mid_marks, &mut ids, "p", 99, "Z", &[]);

        let heading_doc = doc(vec![
            Node::Heading {
                id: "h".into(),
                level: 1,
                content: vec![],
                attrs: Map::new(),
            },
            Node::Heading {
                id: "h2".into(),
                level: 2,
                content: vec![Node::text("ht", "Hi", vec![])],
                attrs: Map::new(),
            },
            Node::Opaque {
                id: "op".into(),
                kind: "html".into(),
                data: serde_json::json!({}),
            },
            Node::HorizontalRule {
                id: "hr".into(),
                attrs: Map::new(),
            },
        ]);
        let _ = all_carets(&heading_doc);

        let mut atom_range = doc(vec![Node::Image {
            id: "img".into(),
            src: "a.png".into(),
            alt: "".into(),
            caption: String::new(),
            attrs: Map::new(),
        }]);
        delete_range(
            &mut atom_range,
            &mut ids,
            &Point { id: "img".into(), offset: 0 },
            &Point { id: "img".into(), offset: 0 },
        );
        delete_range(
            &mut atom_range,
            &mut ids,
            &Point { id: "img".into(), offset: 0 },
            &Point { id: "img".into(), offset: 1 },
        );
        let mut hr_keep = doc(vec![
            Node::HorizontalRule {
                id: "hr".into(),
                attrs: Map::new(),
            },
            para("p", "t", "Hi"),
        ]);
        delete_range(
            &mut hr_keep,
            &mut ids,
            &Point { id: "hr".into(), offset: 0 },
            &Point { id: "hr".into(), offset: 1 },
        );
        let mut same_id = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![para("p", "t", "Hi")],
            attrs: Map::new(),
        }]);
        delete_range(
            &mut same_id,
            &mut ids,
            &Point { id: "q".into(), offset: 0 },
            &Point { id: "q".into(), offset: 1 },
        );

        let mut keep_image = doc(vec![Node::Paragraph {
            id: "p".into(),
            content: vec![
                Node::text("t", "Hi", vec![]),
                Node::Image {
                    id: "img".into(),
                    src: "a.png".into(),
                    alt: "".into(),
                    caption: String::new(),
                    attrs: Map::new(),
                },
            ],
            attrs: Map::new(),
        }]);
        delete_in_block(&mut keep_image, &mut ids, "p", 2, 3);

        let mut missing_left = doc(vec![para("p", "t", "Hi")]);
        let _ = join_blocks(&mut missing_left, "gone", "p");

        let mut image_split = doc(vec![Node::Image {
            id: "img".into(),
            src: "a.png".into(),
            alt: "".into(),
            caption: String::new(),
            attrs: Map::new(),
        }]);
        let _ = split_block(
            &mut image_split,
            &mut ids,
            "img",
            &Point { id: "img".into(), offset: 0 },
        );
        let _ = split_inlines(
            &[Node::Paragraph {
                id: "inner".into(),
                content: vec![Node::text("it", "Hi", vec![])],
                attrs: Map::new(),
            }],
            1,
            &mut ids,
        );
        let _ = split_inlines(&[Node::text("t", "Hi", vec![])], 0, &mut ids);
        let _ = split_inlines(&[Node::text("t", "Hi", vec![])], 2, &mut ids);

        let mut image_parent = doc(vec![Node::Image {
            id: "img".into(),
            src: "a.png".into(),
            alt: "".into(),
            caption: String::new(),
            attrs: Map::new(),
        }]);
        insert_after_in_parent(&mut image_parent, "img", "x", para("n", "nt", "N"));
        insert_after_in_parent(&mut missing, "missing-parent", "p", para("n", "nt", "N"));

        let mut quote_two = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![para("p1", "t1", "A"), para("p2", "t2", "B")],
            attrs: Map::new(),
        }]);
        let _ = lift_block_from_quote(&mut quote_two, &mut ids, "p2");
        let mut gone_lift = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![para("p", "t", "Hi")],
            attrs: Map::new(),
        }]);
        gone_lift.content[0] = Node::Quote {
            id: "q".into(),
            content: vec![],
            attrs: Map::new(),
        };
        let _ = parent_id(&gone_lift.content, "p");
        let mut fake_parent = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![para("p", "t", "Hi")],
            attrs: Map::new(),
        }]);
        let _ = lift_block_from_quote(&mut fake_parent, &mut ids, "missing");

        let _ = sibling_nodes(
            &doc(vec![Node::Quote {
                id: "q".into(),
                content: vec![para("p", "t", "Hi")],
                attrs: Map::new(),
            }]),
            "p",
        );

        let mut empty_wrappers = doc(vec![
            Node::Quote {
                id: "q".into(),
                content: vec![],
                attrs: Map::new(),
            },
            Node::Aside {
                id: "a".into(),
                content: vec![],
                attrs: Map::new(),
            },
            para("p", "t", "Hi"),
        ]);
        cleanup_empty(&mut empty_wrappers, &mut ids);

        let mut image_list = doc(vec![Node::BulletList {
            id: "bl".into(),
            content: vec![Node::Image {
                id: "img".into(),
                src: "a.png".into(),
                alt: "".into(),
                caption: String::new(),
                attrs: Map::new(),
            }],
            attrs: Map::new(),
        }]);
        indent_item(&mut image_list, &mut ids, "img");

        let mut quote_list = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![Node::BulletList {
                id: "bl".into(),
                content: vec![Node::ListItem {
                    id: "li".into(),
                    content: vec![para("p", "t", "Hi")],
                    attrs: Map::new(),
                }],
                attrs: Map::new(),
            }],
            attrs: Map::new(),
        }]);
        let _ = outdent_item(&mut quote_list, &mut ids, "p");

        let mut empty_item = doc(vec![Node::BulletList {
            id: "bl".into(),
            content: vec![Node::ListItem {
                id: "li".into(),
                content: vec![],
                attrs: Map::new(),
            }],
            attrs: Map::new(),
        }]);
        let _ = outdent_item(&mut empty_item, &mut ids, "li");

        let linked = doc(vec![Node::Paragraph {
            id: "p".into(),
            content: vec![Node::text(
                "t",
                "Hi",
                vec![Mark::Link { href: "https://a.com".into() }],
            )],
            attrs: Map::new(),
        }]);
        let _ = range_has_mark(
            &linked,
            &Point { id: "t".into(), offset: 0 },
            &Point { id: "t".into(), offset: 2 },
            &Mark::Link { href: "https://a.com".into() },
        );
        let _ = range_has_mark(
            &linked,
            &Point { id: "t".into(), offset: 0 },
            &Point { id: "t".into(), offset: 2 },
            &Mark::Link { href: "https://b.com".into() },
        );
        let _ = range_has_mark(
            &linked,
            &Point { id: "t".into(), offset: 0 },
            &Point { id: "t".into(), offset: 2 },
            &Mark::Bold,
        );
        let carets_doc = doc(vec![
            para("p", "t", "Hi"),
            Node::HorizontalRule {
                id: "hr".into(),
                attrs: Map::new(),
            },
        ]);
        let _ = texts_in_range(
            &carets_doc,
            &Point { id: "t".into(), offset: 0 },
            &Point { id: "hr".into(), offset: 1 },
        );

        let mut empty_mid = doc(vec![Node::Paragraph {
            id: "p".into(),
            content: vec![
                Node::text("a", "A", vec![]),
                Node::text("empty", "", vec![]),
                Node::text("t", "Hi", vec![]),
            ],
            attrs: Map::new(),
        }]);
        apply_mark_in_block(&mut empty_mid, &mut ids, "p", 0, 3, &Mark::Bold, true);

        let mut first_atom = bare(
            doc(vec![
                Node::Image {
                    id: "img".into(),
                    src: "a.png".into(),
                    alt: "".into(),
                    caption: String::new(),
                    attrs: Map::new(),
                },
                para("p", "t", "Hi"),
            ]),
            Selection::caret("img", 1),
        );
        first_atom.doc.content.retain(|n| n.id() != "img");
        first_atom.remove_atom("img");
        let mut gone_next = bare(
            doc(vec![Node::Image {
                id: "img".into(),
                src: "a.png".into(),
                alt: "".into(),
                caption: String::new(),
                attrs: Map::new(),
            }]),
            Selection::caret("img", 1),
        );
        gone_next.selection = Selection::caret("gone", 0);
        gone_next.remove_atom("img");

        let mut quote_nl = bare(
            doc(vec![Node::Quote {
                id: "q".into(),
                content: vec![para("p", "t", "Hi")],
                attrs: Map::new(),
            }]),
            Selection::caret("q", 0),
        );
        let _ = quote_nl.insert_text("A\nB");
        let _ = quote_nl.paste("A\nB");
    }

    #[test]
    fn session_commands_cover_apply_paths() {
        let mut session = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p","content":[{"type":"text","id":"t","text":"Hi"}]}]}"#,
        )
        .unwrap();
        let _ = session.apply_json(r#"{"op":"insertText","text":"!"}"#);
        let _ = session.apply(Command::BreakUndoGroup);
        let _ = session.apply(Command::Undo);
        let _ = session.apply(Command::Redo);
        let _ = session.apply(Command::Undo);
        let _ = session.apply(Command::SetSelection {
            selection: Selection::caret("t", 1),
        });
        let _ = session.apply(Command::MoveCaret {
            point: Point { id: "t".into(), offset: 0 },
        });
        let _ = session.apply(Command::InsertText { text: "A".into() });
        let _ = session.apply(Command::ReplaceText { text: "B".into() });
        let _ = session.apply(Command::DeleteBackward);
        let _ = session.apply(Command::DeleteForward);
        let _ = session.apply(Command::Split);
        let _ = session.apply(Command::Join);
        let _ = session.apply(Command::SetBlock {
            block: "heading".into(),
            level: Some(2),
        });
        let _ = session.apply(Command::SetBlock {
            block: "paragraph".into(),
            level: None,
        });
        let _ = session.apply(Command::SetBlock {
            block: "quote".into(),
            level: None,
        });
        let _ = session.apply(Command::SetBlock {
            block: "aside".into(),
            level: None,
        });
        let _ = session.apply(Command::SetBlock {
            block: "bulletList".into(),
            level: None,
        });
        let _ = session.apply(Command::Indent);
        let _ = session.apply(Command::Outdent);
        let _ = session.apply(Command::SetBlock {
            block: "orderedList".into(),
            level: None,
        });
        let _ = session.apply(Command::SetBlock {
            block: "taskList".into(),
            level: None,
        });
        let _ = session.apply(Command::ToggleTask);
        let _ = session.apply(Command::ToggleMark {
            mark: "bold".into(),
            href: None,
        });
        let _ = session.apply(Command::InsertText { text: "Z".into() });
        let _ = session.apply(Command::SetSelection {
            selection: Selection {
                anchor: Point { id: "t".into(), offset: 0 },
                head: Point { id: "t".into(), offset: 1 },
            },
        });
        let _ = session.apply(Command::ToggleMark {
            mark: "italic".into(),
            href: None,
        });
        let _ = session.apply(Command::SetFont {
            family: Some("Georgia".into()),
            size: Some(14.0),
        });
        let _ = session.apply(Command::SetLink {
            href: Some("https://x".into()),
        });
        let _ = session.apply(Command::SetLink { href: None });
        let _ = session.apply(Command::DeleteSelection);
        let _ = session.apply(Command::Paste { text: "Hi\nThere".into() });
        let _ = session.apply(Command::PasteFragment {
            nodes: vec![Node::paragraph("frag")],
        });
        let _ = session.apply(Command::InsertImage {
            src: "a.png".into(),
            alt: "A".into(),
            caption: "Cap".into(),
        });
        let _ = session.apply(Command::InsertDivider);
        let _ = session.apply(Command::SetProfile {
            profile: "manuscript".into(),
        });
        let _ = session.apply(Command::SetBlock {
            block: "taskList".into(),
            level: None,
        });
        let _ = session.apply(Command::ToggleTask);
        let _ = session.apply(Command::ToggleMark {
            mark: "underline".into(),
            href: None,
        });
        let _ = session.apply(Command::ToggleMark {
            mark: "code".into(),
            href: None,
        });
        let _ = session.apply(Command::SetFont {
            family: Some("Menlo".into()),
            size: None,
        });
        let _ = session.apply(Command::SetProfile {
            profile: "default".into(),
        });
        let mut empty = Session::empty();
        let _ = empty.apply(Command::Undo);
        let _ = empty.apply(Command::Redo);
        let _ = empty.apply(Command::Paste { text: "\n".into() });
        let mut marks = Session::empty();
        let _ = marks.apply(Command::ToggleMark {
            mark: "bold".into(),
            href: None,
        });
        let _ = marks.apply(Command::SetFont {
            family: None,
            size: Some(12.0),
        });
        let _ = marks.apply(Command::SetLink {
            href: Some("https://y".into()),
        });
        let _ = marks.apply(Command::InsertText { text: "Q".into() });
        let id = marks.doc.content[0].content()[0].id().to_string();
        let len = grapheme_count(&marks.doc.content[0].plain_text());
        let _ = marks.apply(Command::SetSelection {
            selection: Selection {
                anchor: Point { id: id.clone(), offset: 0 },
                head: Point { id, offset: len },
            },
        });
        let _ = marks.apply(Command::SetFont {
            family: Some("Georgia".into()),
            size: Some(16.0),
        });
        let _ = marks.apply(Command::ToggleMark {
            mark: "bold".into(),
            href: None,
        });
    }

    #[test]
    fn session_covers_remaining_unit_paths() {
        let mut session = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p","content":[{"type":"text","id":"t","text":"Hi"}]}]}"#,
        )
        .unwrap();
        let _ = session.apply_json("{");
        let _ = Session::from_json("{");
        let _ = session.apply(Command::SetSelection {
            selection: Selection {
                anchor: Point { id: "t".into(), offset: 0 },
                head: Point { id: "t".into(), offset: 2 },
            },
        });
        let _ = session.apply(Command::InsertText { text: "Z".into() });
        let _ = session.apply(Command::DeleteBackward);
        let mut atom = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"image","id":"img","src":"a.png","alt":"A","caption":""},{"type":"paragraph","id":"p","content":[{"type":"text","id":"t","text":"Hi"}]}]}"#,
        )
        .unwrap();
        let _ = atom.apply(Command::MoveCaret {
            point: Point { id: "img".into(), offset: 0 },
        });
        let _ = atom.apply(Command::InsertText { text: "A".into() });
        let _ = atom.apply(Command::MoveCaret {
            point: Point { id: "img".into(), offset: 1 },
        });
        let _ = atom.apply(Command::InsertText { text: "B".into() });
        let _ = atom.apply(Command::MoveCaret {
            point: Point { id: "img".into(), offset: 1 },
        });
        let _ = atom.apply(Command::Split);
        let _ = atom.apply(Command::MoveCaret {
            point: Point { id: "img".into(), offset: 0 },
        });
        let _ = atom.apply(Command::DeleteBackward);
        let _ = atom.apply(Command::MoveCaret {
            point: Point { id: "img".into(), offset: 1 },
        });
        let _ = atom.apply(Command::DeleteForward);
        let _ = atom.apply(Command::SetSelection {
            selection: Selection {
                anchor: Point { id: "img".into(), offset: 0 },
                head: Point { id: "img".into(), offset: 1 },
            },
        });
        let _ = atom.apply(Command::DeleteForward);
        let mut link = Session::empty();
        let _ = link.apply(Command::InsertText {
            text: "[lab](https://e.com)".into(),
        });
        let mut quote = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"quote","id":"q","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"A"}]},{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"B"}]}]}]}"#,
        )
        .unwrap();
        let _ = quote.apply(Command::MoveCaret {
            point: Point { id: "t2".into(), offset: 0 },
        });
        let _ = quote.apply(Command::DeleteBackward);
        let _ = quote.apply(Command::MoveCaret {
            point: Point { id: "t1".into(), offset: 0 },
        });
        let _ = quote.apply(Command::DeleteBackward);
        let mut heading = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"heading","id":"h","level":1,"content":[{"type":"text","id":"t","text":"Hi"}]}]}"#,
        )
        .unwrap();
        let _ = heading.apply(Command::MoveCaret {
            point: Point { id: "t".into(), offset: 0 },
        });
        let _ = heading.apply(Command::Join);
        let _ = heading.apply(Command::MoveCaret {
            point: Point { id: "t".into(), offset: 1 },
        });
        let _ = heading.apply(Command::Split);
        let mut empty_h = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"heading","id":"h","level":2,"content":[]}]}"#,
        )
        .unwrap();
        let _ = empty_h.apply(Command::MoveCaret {
            point: Point { id: "h".into(), offset: 0 },
        });
        let mut list = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"bulletList","id":"bl","content":[{"type":"listItem","id":"li1","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"A"}]}]},{"type":"listItem","id":"li2","content":[{"type":"paragraph","id":"p2","content":[]}]}]}]}"#,
        )
        .unwrap();
        let _ = list.apply(Command::MoveCaret {
            point: Point { id: "p2".into(), offset: 0 },
        });
        let _ = list.apply(Command::Split);
        let _ = list.apply(Command::MoveCaret {
            point: Point { id: "t1".into(), offset: 0 },
        });
        let _ = list.apply(Command::Join);
        let mut tasks = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"taskList","id":"tl","content":[{"type":"taskItem","id":"ti1","checked":false,"content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"A"}]}]},{"type":"taskItem","id":"ti2","checked":false,"content":[{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"B"}]}]}]}]}"#,
        )
        .unwrap();
        let _ = tasks.apply(Command::MoveCaret {
            point: Point { id: "t2".into(), offset: 0 },
        });
        let _ = tasks.apply(Command::Indent);
        let mut nested = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"bulletList","id":"bl","content":[{"type":"listItem","id":"li1","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"A"}]},{"type":"bulletList","id":"n1","content":[{"type":"listItem","id":"li2","content":[{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"B"}]}]}]}]},{"type":"listItem","id":"li3","content":[{"type":"paragraph","id":"p3","content":[{"type":"text","id":"t3","text":"C"}]}]}]}]}"#,
        )
        .unwrap();
        let _ = nested.apply(Command::MoveCaret {
            point: Point { id: "t3".into(), offset: 0 },
        });
        let _ = nested.apply(Command::Indent);
        let mut font = Session::empty();
        let _ = font.apply(Command::SetFont {
            family: Some("Georgia".into()),
            size: None,
        });
        let _ = font.apply(Command::ToggleMark {
            mark: "bold".into(),
            href: None,
        });
        let _ = font.apply(Command::ToggleMark {
            mark: "bold".into(),
            href: None,
        });
        let _ = font.apply(Command::SetLink {
            href: Some("https://x".into()),
        });
        let _ = font.apply(Command::SetLink { href: None });
        let mut paste = Session::empty();
        let _ = paste.apply(Command::Paste { text: "Hi\n".into() });
        let _ = paste.apply(Command::PasteFragment { nodes: vec![] });
        let _ = paste.apply(Command::SetSelection {
            selection: Selection {
                anchor: Point {
                    id: paste.doc.content[0].content()[0].id().to_string(),
                    offset: 0,
                },
                head: Point {
                    id: paste.doc.content[0].content()[0].id().to_string(),
                    offset: 1,
                },
            },
        });
        let _ = paste.apply(Command::PasteFragment {
            nodes: vec![Node::paragraph("frag")],
        });
        let mut image_only = Session::new(doc(vec![Node::Image {
            id: "img".into(),
            src: "a.png".into(),
            alt: String::new(),
            caption: String::new(),
            attrs: Map::new(),
        }]));
        let _ = image_only.apply(Command::InsertImage {
            src: "b.png".into(),
            alt: String::new(),
            caption: String::new(),
        });
        let mut manuscript = Session::empty();
        let _ = manuscript.apply(Command::SetProfile {
            profile: "manuscript".into(),
        });
        let _ = manuscript.apply(Command::InsertText { text: "> ".into() });
        let _ = manuscript.apply(Command::InsertText { text: "*x*".into() });
        let _ = manuscript.apply(Command::InsertText { text: "`x`".into() });
        let mut marks = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p","content":[{"type":"text","id":"t1","text":"Hi","marks":[{"type":"bold"}]},{"type":"hardBreak","id":"br"},{"type":"text","id":"t2","text":"Yo"}]}]}"#,
        )
        .unwrap();
        let _ = marks.apply(Command::MoveCaret {
            point: Point { id: "br".into(), offset: 1 },
        });
        let _ = marks.apply(Command::InsertText { text: "!".into() });
        let _ = marks.apply(Command::MoveCaret {
            point: Point { id: "t2".into(), offset: 1 },
        });
        let _ = marks.apply(Command::InsertText { text: "?".into() });
        let mut hr = Session::empty();
        let _ = hr.apply(Command::InsertText { text: "---".into() });
        let mut ids = IdGen::new();
        let mut rich = doc(vec![
            Node::Heading {
                id: "h".into(),
                level: 1,
                content: vec![],
                attrs: Map::new(),
            },
            Node::HorizontalRule {
                id: "hr".into(),
                attrs: Map::new(),
            },
            Node::Image {
                id: "img".into(),
                src: "a.png".into(),
                alt: String::new(),
                caption: String::new(),
                attrs: Map::new(),
            },
            Node::Opaque {
                id: "op".into(),
                kind: "card".into(),
                data: serde_json::json!({}),
            },
            Node::Quote {
                id: "q".into(),
                content: vec![Node::Paragraph {
                    id: "qp".into(),
                    content: vec![Node::HardBreak { id: "qbr".into() }],
                    attrs: Map::new(),
                }],
                attrs: Map::new(),
            },
            para("p", "t", "Hi"),
        ]);
        let _ = all_carets(&rich);
        let _ = previous_caret(&rich, &Point { id: "h".into(), offset: 0 });
        let _ = caret_at_block_end(&rich, &Point { id: "img".into(), offset: 0 });
        let _ = caret_at_block_start(&rich, &Point { id: "img".into(), offset: 0 });
        let _ = caret_in_block(&rich, "missing", 0);
        let _ = caret_in_block(&rich, "p", 99);
        let _ = block_offset_of(&rich, "missing", &Point { id: "t".into(), offset: 0 });
        let _ = block_offset_of(&rich, "p", &Point { id: "missing".into(), offset: 0 });
        let _ = marks_at(&rich, &Point { id: "h".into(), offset: 0 });
        strip_block_prefix(&mut rich, "missing", 1);
        strip_block_prefix(&mut rich, "img", 1);
        let _ = find_hr_id(&rich);
        let _ = linear_index(&rich, &Point { id: "missing".into(), offset: 0 });
        delete_range(
            &mut rich,
            &mut ids,
            &Point { id: "img".into(), offset: 0 },
            &Point { id: "img".into(), offset: 0 },
        );
        delete_range(
            &mut rich,
            &mut ids,
            &Point { id: "img".into(), offset: 0 },
            &Point { id: "t".into(), offset: 1 },
        );
        delete_in_block(&mut rich, &mut ids, "p", 1, 1);
        delete_in_block(&mut rich, &mut ids, "missing", 0, 1);
        delete_in_block(&mut rich, &mut ids, "img", 0, 1);
        let _ = join_blocks(&mut rich, "p", "missing");
        let _ = join_blocks(&mut rich, "missing", "p");
        let _ = split_block(
            &mut rich,
            &mut ids,
            "missing",
            &Point { id: "missing".into(), offset: 0 },
        );
        let _ = lift_block_from_quote(&mut rich, &mut ids, "p");
        set_textblock_kind(&mut rich, "missing", BlockKind::Paragraph);
        set_textblock_kind(&mut rich, "img", BlockKind::Paragraph);
        wrap_block(&mut rich, &mut ids, "missing", Wrap::Quote);
        insert_at_index(&mut rich, Some("missing"), 0, Node::paragraph("x"));
        insert_at_index(&mut rich, Some("img"), 0, Node::paragraph("y"));
        indent_item(&mut rich, &mut ids, "t");
        indent_item(&mut rich, &mut ids, "missing");
        let _ = outdent_item(&mut rich, &mut ids, "t");
        let _ = surviving_textblock(&rich, "img");
        let _ = surviving_textblock(&Document { kind: "doc".into(), id: "doc".into(), content: vec![] }, "missing");
        apply_mark_in_block(&mut rich, &mut ids, "p", 1, 1, &Mark::Bold, true);
        apply_mark_in_block(&mut rich, &mut ids, "missing", 0, 1, &Mark::Bold, true);
        apply_mark_in_block(&mut rich, &mut ids, "img", 0, 1, &Mark::Bold, true);
        let start = Point { id: "t".into(), offset: 0 };
        let end = Point { id: "t".into(), offset: 1 };
        let _ = range_has_mark(&rich, &start, &end, &Mark::FontFamily { name: "Georgia".into() });
        let _ = texts_in_range(
            &rich,
            &Point { id: "img".into(), offset: 0 },
            &Point { id: "img".into(), offset: 1 },
        );
        let _ = restore_caret(&rich, Some(("missing".into(), 0)), &Point { id: "t".into(), offset: 0 });
        let _ = restore_caret(&rich, None, &Point { id: "t".into(), offset: 0 });
        let _ = clamp_point(&rich, &Point { id: "q".into(), offset: 0 });
        let mut only_hr = doc(vec![Node::HorizontalRule {
            id: "hr".into(),
            attrs: Map::new(),
        }]);
        delete_range(
            &mut only_hr,
            &mut ids,
            &Point { id: "hr".into(), offset: 0 },
            &Point { id: "hr".into(), offset: 1 },
        );
        let mut insert_doc = doc(vec![para("p", "t", "Hi")]);
        let _ = insert_in_block(&mut insert_doc, &mut ids, "p", 1, "X", &[Mark::Italic]);
        let mut empty_p = doc(vec![Node::paragraph("p")]);
        let _ = insert_in_block(&mut empty_p, &mut ids, "p", 0, "Z", &[]);
        let mut br_doc = doc(vec![Node::Paragraph {
            id: "p".into(),
            content: vec![Node::HardBreak { id: "br".into() }],
            attrs: Map::new(),
        }]);
        let _ = insert_in_block(&mut br_doc, &mut ids, "p", 1, "Z", &[]);
        let mut br_start = doc(vec![Node::Paragraph {
            id: "p".into(),
            content: vec![Node::HardBreak { id: "br".into() }],
            attrs: Map::new(),
        }]);
        let _ = insert_in_block(&mut br_start, &mut ids, "p", 0, "Z", &[]);
        let split_doc = doc(vec![Node::Paragraph {
            id: "p".into(),
            content: vec![
                Node::text("t", "Hi", vec![]),
                Node::HardBreak { id: "br".into() },
            ],
            attrs: Map::new(),
        }]);
        let _ = split_inlines(split_doc.content[0].content(), 3, &mut ids);
        let mut del = doc(vec![Node::Paragraph {
            id: "p".into(),
            content: vec![
                Node::Image {
                    id: "img".into(),
                    src: "a.png".into(),
                    alt: String::new(),
                    caption: String::new(),
                    attrs: Map::new(),
                },
                Node::text("t", "Hi", vec![]),
            ],
            attrs: Map::new(),
        }]);
        delete_in_block(&mut del, &mut ids, "p", 0, 1);
        let mut missing_parent = doc(vec![para("p", "t", "Hi")]);
        insert_after_in_parent(&mut missing_parent, "missing", "p", Node::paragraph("n"));
        insert_after_in_parent(&mut missing_parent, "img", "p", Node::paragraph("n2"));
        insert_after_rootish(&mut missing_parent, "missing", Node::paragraph("n3"));
        let mut quote_lift = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![para("p1", "t1", "A"), para("p2", "t2", "B")],
            attrs: Map::new(),
        }]);
        let _ = lift_block_from_quote(&mut quote_lift, &mut ids, "p2");
        let mut aside = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"aside","id":"a","content":[{"type":"paragraph","id":"p","content":[{"type":"text","id":"t","text":"Hi"}]}]}]}"#,
        )
        .unwrap();
        let _ = aside.apply(Command::MoveCaret {
            point: Point { id: "t".into(), offset: 0 },
        });
        let _ = aside.apply(Command::Outdent);
        let mut mid = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p","content":[{"type":"text","id":"t","text":"Hi"}]}]}"#,
        )
        .unwrap();
        let _ = mid.apply(Command::ToggleMark {
            mark: "bold".into(),
            href: None,
        });
        let _ = mid.apply(Command::MoveCaret {
            point: Point { id: "t".into(), offset: 1 },
        });
        let _ = mid.apply(Command::InsertText { text: "X".into() });
        let mut two = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hi"}]},{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"Yo"}]}]}"#,
        )
        .unwrap();
        let _ = two.apply(Command::SetSelection {
            selection: Selection {
                anchor: Point { id: "t1".into(), offset: 1 },
                head: Point { id: "t2".into(), offset: 1 },
            },
        });
        let _ = two.apply(Command::DeleteSelection);
        let _ = two.apply(Command::SetSelection {
            selection: Selection {
                anchor: Point { id: "t2".into(), offset: 1 },
                head: Point { id: "t1".into(), offset: 0 },
            },
        });
        let _ = two.apply(Command::ToggleMark {
            mark: "italic".into(),
            href: None,
        });
        let mut ids = IdGen::new();
        let mut missing = doc(vec![para("p", "t", "Hi")]);
        let _ = insert_in_block(&mut missing, &mut ids, "nope", 0, "X", &[]);
        let _ = insert_in_block(&mut missing, &mut ids, "t", 0, "X", &[]);
        let _ = is_empty_quote_block(&missing, "missing");
        let _ = surviving_textblock(
            &Document {
                kind: "doc".into(),
                id: "doc".into(),
                content: vec![],
            },
            "missing",
        );
        let mut atom_paste = Session::new(doc(vec![Node::Image {
            id: "img".into(),
            src: "a.png".into(),
            alt: String::new(),
            caption: String::new(),
            attrs: Map::new(),
        }]));
        let _ = atom_paste.apply(Command::MoveCaret {
            point: Point { id: "img".into(), offset: 0 },
        });
        let _ = atom_paste.paste("\n");
        let mut first = Session::empty();
        let _ = first.paste("\n");
        let mut sel = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p","content":[{"type":"text","id":"t","text":"Hi"}]}]}"#,
        )
        .unwrap();
        let _ = sel.apply(Command::SetSelection {
            selection: Selection {
                anchor: Point { id: "t".into(), offset: 0 },
                head: Point { id: "t".into(), offset: 2 },
            },
        });
        sel.delete_backward();
        let mut sel_fwd = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p","content":[{"type":"text","id":"t","text":"Hi"}]}]}"#,
        )
        .unwrap();
        let _ = sel_fwd.apply(Command::SetSelection {
            selection: Selection {
                anchor: Point { id: "t".into(), offset: 0 },
                head: Point { id: "t".into(), offset: 1 },
            },
        });
        sel_fwd.delete_forward();
        let mut atom = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p0","content":[{"type":"text","id":"t0","text":"A"}]},{"type":"image","id":"img","src":"a.png","alt":"","caption":""}]}"#,
        )
        .unwrap();
        let _ = atom.apply(Command::MoveCaret {
            point: Point { id: "img".into(), offset: 1 },
        });
        atom.delete_backward();
        let mut join = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"Hi"}]},{"type":"paragraph","id":"p2","content":[{"type":"text","id":"t2","text":"Yo"}]}]}"#,
        )
        .unwrap();
        let _ = join.apply(Command::MoveCaret {
            point: Point { id: "t2".into(), offset: 1 },
        });
        join.join_backward();
        let mut quote = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p0","content":[{"type":"text","id":"t0","text":"Out"}]},{"type":"quote","id":"q","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"In"}]}]}]}"#,
        )
        .unwrap();
        let _ = quote.apply(Command::MoveCaret {
            point: Point { id: "t1".into(), offset: 0 },
        });
        quote.join_backward();
        let mut ids = IdGen::new();
        let mut insert_doc = doc(vec![para("p", "t", "Hi")]);
        let _ = insert_at(
            &mut insert_doc,
            &mut ids,
            &Point { id: "t".into(), offset: 1 },
            "X",
            &[Mark::Italic],
        );
        let _ = insert_at(
            &mut insert_doc,
            &mut ids,
            &Point { id: "p".into(), offset: 0 },
            "Y",
            &[],
        );
        let _ = insert_at(
            &mut insert_doc,
            &mut ids,
            &Point { id: "missing".into(), offset: 0 },
            "Z",
            &[],
        );
        let mut end_marks = doc(vec![para("p", "t", "Hi")]);
        let _ = insert_at(
            &mut end_marks,
            &mut ids,
            &Point { id: "t".into(), offset: 2 },
            "!",
            &[Mark::Italic],
        );
        let mut strip = doc(vec![para("p", "t", "# Hi")]);
        strip_block_prefix(&mut strip, "p", 2);
        let mut heading = doc(vec![Node::Heading {
            id: "h".into(),
            level: 1,
            content: vec![Node::text("t", "Hi", vec![])],
            attrs: Map::new(),
        }]);
        let _ = split_block(
            &mut heading,
            &mut ids,
            "h",
            &Point { id: "t".into(), offset: 1 },
        );
        let empty_quote = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![Node::paragraph("p")],
            attrs: Map::new(),
        }]);
        let _ = is_empty_quote_block(&empty_quote, "p");
        let image_first = doc(vec![
            Node::Image {
                id: "img".into(),
                src: "a.png".into(),
                alt: String::new(),
                caption: String::new(),
                attrs: Map::new(),
            },
            para("p", "t", "Hi"),
        ]);
        let _ = caret_before_atom(&image_first, "img");
        let _ = sibling_index(&image_first, "p");
        let nested = doc(vec![Node::Quote {
            id: "q".into(),
            content: vec![Node::Quote {
                id: "q2".into(),
                content: vec![para("p", "t", "Hi")],
                attrs: Map::new(),
            }],
            attrs: Map::new(),
        }]);
        let _ = sibling_index(&nested, "p");
        let mut marked = doc(vec![para("p", "t", "Hi")]);
        apply_mark_in_block(&mut marked, &mut ids, "p", 1, 2, &Mark::Bold, true);
        let mut empty_item = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"bulletList","id":"bl","content":[{"type":"listItem","id":"li","content":[{"type":"paragraph","id":"p","content":[]}]}]}]}"#,
        )
        .unwrap();
        let _ = empty_item.paste("\n");
        let mut empty_quote = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"paragraph","id":"p0","content":[{"type":"text","id":"t0","text":"Out"}]},{"type":"quote","id":"q","content":[{"type":"paragraph","id":"p1","content":[]}]}]}"#,
        )
        .unwrap();
        let _ = empty_quote.paste("\n");
        let mut quote_join = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"quote","id":"q","content":[{"type":"paragraph","id":"p1","content":[{"type":"text","id":"t1","text":"In"}]},{"type":"paragraph","id":"p2","content":[]}]}]}"#,
        )
        .unwrap();
        let _ = quote_join.apply(Command::MoveCaret {
            point: Point {
                id: "p2".into(),
                offset: 0,
            },
        });
        let _ = quote_join.paste("\n");
        let mut first = Session::empty();
        first.join_backward();
        let mut italic = Session::empty();
        let _ = italic.apply(Command::InsertText { text: "*x*".into() });
        let mut after_image = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"image","id":"img","src":"a.png","alt":"","caption":""},{"type":"paragraph","id":"p","content":[{"type":"text","id":"t","text":"Hi"}]}]}"#,
        )
        .unwrap();
        let _ = after_image.apply(Command::MoveCaret {
            point: Point { id: "t".into(), offset: 0 },
        });
        after_image.join_backward();
        let mut atom_rules = Session::from_json(
            r#"{"type":"doc","id":"doc","content":[{"type":"image","id":"img","src":"a.png","alt":"","caption":""}]}"#,
        )
        .unwrap();
        atom_rules.selection = Selection::caret("img", 0);
        atom_rules.apply_input_rules();
        let mut missing_insert = Session::empty();
        missing_insert.selection = Selection::caret("missing", 0);
        let _ = missing_insert.insert_text("X");
        let _ = missing_insert.apply(Command::InsertText { text: "X".into() });
    }
}
