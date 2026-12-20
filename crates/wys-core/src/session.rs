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
use crate::schema::{selection_inside, validate};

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
        let value: serde_json::Value =
            serde_json::from_str(json).map_err(|e| SessionError::Message(e.to_string()))?;
        let doc = parse_document_value(value).map_err(SessionError::Message)?;
        Ok(Self::new(doc))
    }

    pub fn state(&self) -> SessionState {
        SessionState {
            doc: self.doc.clone(),
            selection: self.selection.clone(),
        }
    }

    pub fn apply_json(&mut self, json: &str) -> Result<(), SessionError> {
        let command: Command =
            serde_json::from_str(json).map_err(|e| SessionError::Message(e.to_string()))?;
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
            _ => {}
        }

        let coalesce = matches!(command, Command::InsertText { .. }) && self.typing;
        if !coalesce {
            self.record();
        }
        self.redo.clear();

        match command {
            Command::InsertText { text } => {
                self.insert_text(&text)?;
                self.typing = true;
            }
            Command::ReplaceText { text } => {
                self.delete_selection()?;
                self.insert_text(&text)?;
                self.typing = false;
            }
            Command::DeleteBackward => {
                self.delete_backward()?;
                self.typing = false;
            }
            Command::DeleteForward => {
                self.delete_forward()?;
                self.typing = false;
            }
            Command::DeleteSelection => {
                self.delete_selection()?;
                self.typing = false;
            }
            Command::Split => {
                self.split()?;
                self.typing = false;
            }
            Command::Join => {
                self.join_backward()?;
                self.typing = false;
            }
            Command::SetBlock { block, level } => {
                let kind = Command::parse_block(&block, level)
                    .ok_or_else(|| SessionError::Message(format!("unknown block {block}")))?;
                if self.manuscript && matches!(kind, BlockKind::TaskList) {
                    self.typing = false;
                } else {
                    self.set_block(kind)?;
                    self.typing = false;
                }
            }
            Command::ToggleMark { mark, href } => {
                let parsed = Command::parse_mark(&mark, href)
                    .ok_or_else(|| SessionError::Message(format!("unknown mark {mark}")))?;
                if self.manuscript && matches!(parsed, Mark::Underline | Mark::Code) {
                    self.typing = false;
                } else {
                    self.toggle_mark(parsed)?;
                    self.typing = false;
                }
            }
            Command::SetFont { family, size } => {
                if !self.manuscript {
                    self.set_font(family, size)?;
                }
                self.typing = false;
            }
            Command::SetLink { href } => {
                self.set_link(href)?;
                self.typing = false;
            }
            Command::Indent => {
                self.indent()?;
                self.typing = false;
            }
            Command::Outdent => {
                self.outdent()?;
                self.typing = false;
            }
            Command::Paste { text } => {
                self.paste(&text)?;
                self.typing = false;
            }
            Command::PasteFragment { nodes } => {
                self.paste_fragment(nodes)?;
                self.typing = false;
            }
            Command::ToggleTask => {
                self.toggle_task()?;
                self.typing = false;
            }
            Command::InsertImage { src, alt, caption } => {
                self.insert_image(src, alt, caption)?;
                self.typing = false;
            }
            Command::Undo
            | Command::Redo
            | Command::SetSelection { .. }
            | Command::MoveCaret { .. }
            | Command::BreakUndoGroup
            | Command::SetProfile { .. } => {}
        }

        normalize(&mut self.doc, &mut self.ids);
        self.selection = clamp_selection(&self.doc, &self.selection);
        validate(&self.doc).map_err(|e| SessionError::Message(e.to_string()))?;
        if !selection_inside(&self.doc, &self.selection.anchor.id, self.selection.anchor.offset)
            || !selection_inside(&self.doc, &self.selection.head.id, self.selection.head.offset)
        {
            return Err(SessionError::Message("selection left the document".into()));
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
            self.delete_selection()?;
        }
        let point = self.selection.head.clone();
        if is_atom_id(&self.doc, &point.id) {
            self.insert_paragraph_near_atom(&point, text)?;
            self.apply_input_rules()?;
            return Ok(());
        }
        let marks = self.current_marks();
        let new_point = insert_at(&mut self.doc, &mut self.ids, &point, text, &marks)?;
        self.selection = Selection::caret(new_point.id, new_point.offset);
        self.apply_input_rules()?;
        Ok(())
    }

    fn insert_paragraph_near_atom(&mut self, point: &Point, text: &str) -> Result<(), SessionError> {
        let mut para = Node::paragraph(self.ids.mint());
        let para_id = para.id().to_string();
        if !text.is_empty() {
            if let Some(content) = para.content_mut() {
                content.push(Node::text(self.ids.mint(), text, self.current_marks()));
            }
        }
        if point.offset == 0 {
            insert_sibling_before(&mut self.doc, &point.id, para);
        } else {
            insert_blocks_after(&mut self.doc, &point.id, vec![para]);
        }
        self.selection = caret_in_block(&self.doc, &para_id, grapheme_count(text));
        Ok(())
    }

    fn current_marks(&self) -> Vec<Mark> {
        if !self.pending.is_empty() {
            return self.pending.clone();
        }
        marks_at(&self.doc, &self.selection.head)
    }

    fn apply_input_rules(&mut self) -> Result<(), SessionError> {
        let Some(block_id) = textblock_id(&self.doc, &self.selection.head.id) else {
            return Ok(());
        };
        let text = block_plain(&self.doc, &block_id);
        if match_rule_line(&text) {
            replace_block_with_rule(&mut self.doc, &mut self.ids, &block_id)?;
            self.selection = first_caret_after_rule(&self.doc, &block_id);
            return Ok(());
        }
        if self.selection.head.offset == grapheme_count(&text) || caret_at_block_end(&self.doc, &self.selection.head)
        {
            if let Some((kind, strip)) = match_block_rule(&text) {
                if self.manuscript && matches!(kind, BlockKind::TaskList) {
                    return Ok(());
                }
                strip_block_prefix(&mut self.doc, &block_id, strip)?;
                self.set_block_on(&block_id, kind)?;
                let caret_id = surviving_textblock(&self.doc, &block_id)
                    .unwrap_or_else(|| block_id.clone());
                self.selection = caret_at_block_start_text(&self.doc, &caret_id);
                return Ok(());
            }
        }
        if let Some((delim, mark, start, end)) = match_inline_close(&text) {
            if self.manuscript && matches!(mark, Mark::Code) {
                return Ok(());
            }
            apply_inline_mark(&mut self.doc, &mut self.ids, &block_id, start, end, delim.len(), mark)?;
            let caret = start + (end - start - delim.len() * 2);
            self.selection = caret_in_block(&self.doc, &block_id, caret);
            return Ok(());
        }
        if let Some((start, end, label, href)) = match_link(&text) {
            apply_link_rule(&mut self.doc, &mut self.ids, &block_id, start, end, &label, &href)?;
            self.selection = caret_in_block(&self.doc, &block_id, start + grapheme_count(&label));
        }
        Ok(())
    }

    fn delete_selection(&mut self) -> Result<(), SessionError> {
        if self.selection.collapsed() {
            return Ok(());
        }
        let (start, end) = ordered_points(&self.doc, &self.selection);
        if is_atom_id(&self.doc, &start.id) && start.id == end.id {
            self.remove_atom(&start.id);
            return Ok(());
        }
        let caret = caret_anchor(&self.doc, &start);
        delete_range(&mut self.doc, &mut self.ids, &start, &end)?;
        self.selection = restore_caret(&self.doc, caret, &start);
        Ok(())
    }

    fn delete_backward(&mut self) -> Result<(), SessionError> {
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
            return Ok(());
        }
        if caret_at_block_start(&self.doc, &point) {
            if let Some(block_id) = textblock_id(&self.doc, &point.id) {
                if let Some(atom_id) = previous_atom_sibling(&self.doc, &block_id) {
                    self.selection = Selection::caret(atom_id, 1);
                    return Ok(());
                }
            }
            return self.join_backward();
        }
        if let Some(prev) = previous_caret(&self.doc, &point) {
            let caret = caret_anchor(&self.doc, &prev);
            delete_range(&mut self.doc, &mut self.ids, &prev, &point)?;
            self.selection = restore_caret(&self.doc, caret, &prev);
            return Ok(());
        }
        self.join_backward()
    }

    fn delete_forward(&mut self) -> Result<(), SessionError> {
        if !self.selection.collapsed() {
            return self.delete_selection();
        }
        let point = self.selection.head.clone();
        if is_atom_id(&self.doc, &point.id) {
            self.remove_atom(&point.id);
            return Ok(());
        }
        if caret_at_block_end(&self.doc, &point) {
            if let Some(block_id) = textblock_id(&self.doc, &point.id) {
                if let Some(atom_id) = next_atom_sibling(&self.doc, &block_id) {
                    self.remove_atom(&atom_id);
                    return Ok(());
                }
            }
        }
        if let Some(next) = next_caret(&self.doc, &point) {
            delete_range(&mut self.doc, &mut self.ids, &point, &next)?;
            self.selection = Selection::caret(point.id, point.offset);
            self.selection = clamp_selection(&self.doc, &self.selection);
        }
        Ok(())
    }

    fn remove_atom(&mut self, atom_id: &str) {
        let caret = caret_before_atom(&self.doc, atom_id);
        take_node(&mut self.doc, atom_id);
        if self.doc.content.is_empty() {
            self.doc.content.push(Node::paragraph(self.ids.mint()));
        }
        self.selection = if find_node(&self.doc.content, &caret.head.id).is_some() {
            caret
        } else if let Some(next_id) = next_textblock_id(&self.doc, atom_id) {
            caret_at_block_start_text(&self.doc, &next_id)
        } else {
            first_caret(&self.doc)
        };
    }

    fn split(&mut self) -> Result<(), SessionError> {
        if !self.selection.collapsed() {
            self.delete_selection()?;
        }
        let point = self.selection.head.clone();
        if is_atom_id(&self.doc, &point.id) {
            let para = Node::paragraph(self.ids.mint());
            let para_id = para.id().to_string();
            insert_blocks_after(&mut self.doc, &point.id, vec![para]);
            self.selection = caret_at_block_start_text(&self.doc, &para_id);
            return Ok(());
        }
        let Some(block_id) = textblock_id(&self.doc, &point.id) else {
            return Ok(());
        };
        if is_empty_list_item(&self.doc, &block_id) || is_empty_quote_block(&self.doc, &block_id) {
            self.join_backward()?;
            return Ok(());
        }
        let new_id = split_block(&mut self.doc, &mut self.ids, &block_id, &point)?;
        self.selection = caret_at_block_start_text(&self.doc, &new_id);
        Ok(())
    }

    fn join_backward(&mut self) -> Result<(), SessionError> {
        let point = self.selection.head.clone();
        let Some(block_id) = textblock_id(&self.doc, &point.id) else {
            return Ok(());
        };
        if !caret_at_block_start(&self.doc, &point) {
            return Ok(());
        }
        if is_heading(&self.doc, &block_id) {
            set_textblock_kind(&mut self.doc, &block_id, BlockKind::Paragraph)?;
            self.selection = caret_at_block_start_text(&self.doc, &block_id);
            return Ok(());
        }
        if in_list_item(&self.doc, &block_id) || in_task_item(&self.doc, &block_id) {
            self.outdent()?;
            return Ok(());
        }
        if in_quote(&self.doc, &block_id) {
            if let Some(prev_id) = previous_textblock(&self.doc, &block_id) {
                if parent_id(&self.doc.content, &prev_id) == parent_id(&self.doc.content, &block_id) {
                    let caret = join_blocks(&mut self.doc, &prev_id, &block_id)?;
                    self.selection = Selection::caret(caret.id, caret.offset);
                    return Ok(());
                }
            }
            let lifted = lift_block_from_quote(&mut self.doc, &mut self.ids, &block_id)?;
            self.selection = caret_at_block_start_text(&self.doc, &lifted);
            return Ok(());
        }
        if previous_atom_sibling(&self.doc, &block_id).is_some() {
            return Ok(());
        }
        if let Some(prev_id) = previous_textblock(&self.doc, &block_id) {
            let caret = join_blocks(&mut self.doc, &prev_id, &block_id)?;
            self.selection = Selection::caret(caret.id, caret.offset);
        }
        Ok(())
    }

    fn set_block(&mut self, kind: BlockKind) -> Result<(), SessionError> {
        let Some(block_id) = textblock_id(&self.doc, &self.selection.head.id) else {
            return Ok(());
        };
        self.set_block_on(&block_id, kind)
    }

    fn set_block_on(&mut self, block_id: &str, kind: BlockKind) -> Result<(), SessionError> {
        match kind {
            BlockKind::Paragraph | BlockKind::Heading(_) => {
                let lifted = lift_from_wrappers(&mut self.doc, &mut self.ids, block_id)?;
                set_textblock_kind(&mut self.doc, &lifted, kind)?;
            }
            BlockKind::Quote => wrap_block(&mut self.doc, &mut self.ids, block_id, Wrap::Quote)?,
            BlockKind::Aside => wrap_block(&mut self.doc, &mut self.ids, block_id, Wrap::Aside)?,
            BlockKind::BulletList => wrap_block(&mut self.doc, &mut self.ids, block_id, Wrap::Bullet)?,
            BlockKind::OrderedList => wrap_block(&mut self.doc, &mut self.ids, block_id, Wrap::Ordered)?,
            BlockKind::TaskList => wrap_block(&mut self.doc, &mut self.ids, block_id, Wrap::Task)?,
        }
        Ok(())
    }

    fn toggle_mark(&mut self, mark: Mark) -> Result<(), SessionError> {
        if self.selection.collapsed() {
            toggle_pending(&mut self.pending, mark);
            return Ok(());
        }
        let (start, end) = ordered_points(&self.doc, &self.selection);
        let enable = !range_has_mark(&self.doc, &start, &end, &mark);
        apply_mark_range(&mut self.doc, &mut self.ids, &start, &end, &mark, enable)?;
        Ok(())
    }

    fn set_font(&mut self, family: Option<String>, size: Option<f32>) -> Result<(), SessionError> {
        if let Some(name) = family {
            let mark = Mark::FontFamily { name };
            if self.selection.collapsed() {
                replace_pending_kind(&mut self.pending, mark);
            } else {
                let (start, end) = ordered_points(&self.doc, &self.selection);
                apply_mark_range(&mut self.doc, &mut self.ids, &start, &end, &mark, true)?;
            }
        }
        if let Some(size) = size {
            let mark = Mark::FontSize { size };
            if self.selection.collapsed() {
                replace_pending_kind(&mut self.pending, mark);
            } else {
                let (start, end) = ordered_points(&self.doc, &self.selection);
                apply_mark_range(&mut self.doc, &mut self.ids, &start, &end, &mark, true)?;
            }
        }
        Ok(())
    }

    fn set_link(&mut self, href: Option<String>) -> Result<(), SessionError> {
        match href {
            Some(href) if !href.is_empty() => {
                let mark = Mark::Link { href };
                if self.selection.collapsed() {
                    replace_pending_kind(&mut self.pending, mark);
                } else {
                    let (start, end) = ordered_points(&self.doc, &self.selection);
                    apply_mark_range(&mut self.doc, &mut self.ids, &start, &end, &mark, true)?;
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
                    )?;
                }
                self.pending.retain(|m| !matches!(m, Mark::Link { .. }));
            }
        }
        Ok(())
    }

    fn indent(&mut self) -> Result<(), SessionError> {
        let Some(block_id) = textblock_id(&self.doc, &self.selection.head.id) else {
            return Ok(());
        };
        indent_item(&mut self.doc, &mut self.ids, &block_id)
    }

    fn outdent(&mut self) -> Result<(), SessionError> {
        let Some(block_id) = textblock_id(&self.doc, &self.selection.head.id) else {
            return Ok(());
        };
        let offset = block_offset_of(&self.doc, &block_id, &self.selection.head);
        let next = outdent_item(&mut self.doc, &mut self.ids, &block_id)?;
        self.selection = caret_in_block(&self.doc, &next, offset);
        Ok(())
    }

    fn paste(&mut self, text: &str) -> Result<(), SessionError> {
        if !self.selection.collapsed() {
            self.delete_selection()?;
        }
        let dest_empty = textblock_id(&self.doc, &self.selection.head.id)
            .map(|id| block_plain(&self.doc, &id).is_empty())
            .unwrap_or(false);
        let parts: Vec<&str> = text.split('\n').collect();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                self.split()?;
            }
            if !part.is_empty() {
                let marks = self.current_marks();
                let point = self.selection.head.clone();
                let new_point = insert_at(&mut self.doc, &mut self.ids, &point, part, &marks)?;
                self.selection = Selection::caret(new_point.id, new_point.offset);
            }
        }
        if dest_empty && text.ends_with('\n') {
            if let Some(block_id) = textblock_id(&self.doc, &self.selection.head.id) {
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
        }
        Ok(())
    }

    fn paste_fragment(&mut self, nodes: Vec<Node>) -> Result<(), SessionError> {
        if nodes.is_empty() {
            return Ok(());
        }
        if !self.selection.collapsed() {
            self.delete_selection()?;
        }
        let Some(block_id) = textblock_id(&self.doc, &self.selection.head.id) else {
            return Ok(());
        };
        insert_blocks_after(&mut self.doc, &block_id, nodes);
        Ok(())
    }

    fn toggle_task(&mut self) -> Result<(), SessionError> {
        if self.manuscript {
            return Ok(());
        }
        toggle_task_at(&mut self.doc, &self.selection.head.id);
        Ok(())
    }

    fn insert_image(&mut self, src: String, alt: String, caption: String) -> Result<(), SessionError> {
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
        Ok(())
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
        if let Some(block) = find_node(&doc.content, &block_id) {
            if let Some(Node::Text { marks, .. }) = block.content().iter().rev().find(|n| matches!(n, Node::Text { .. }))
            {
                return marks.clone();
            }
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
    let block_id = textblock_id(doc, &point.id)
        .ok_or_else(|| SessionError::Message("caret is not in a text block".into()))?;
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
    let block = find_node_mut(&mut doc.content, block_id)
        .ok_or_else(|| SessionError::Message("missing block".into()))?;
    let content = block
        .content_mut()
        .ok_or_else(|| SessionError::Message("block has no content".into()))?;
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
                Node::Text { .. } | Node::HardBreak { .. } => {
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
                    if let Node::Text {
                        id,
                        text: current,
                        marks: existing,
                        attrs,
                    } = content[i].clone()
                    {
                        let left = grapheme_prefix(&current, remaining);
                        let right = grapheme_suffix(&current, remaining);
                        let insert_id = ids.mint();
                        let right_id = ids.mint();
                        let mut replacement = Vec::new();
                        if !left.is_empty() {
                            replacement.push(Node::Text {
                                id,
                                text: left,
                                marks: existing.clone(),
                                attrs: attrs.clone(),
                            });
                        }
                        replacement.push(Node::text(insert_id.clone(), text, marks.to_vec()));
                        if !right.is_empty() {
                            replacement.push(Node::Text {
                                id: right_id,
                                text: right,
                                marks: existing,
                                attrs,
                            });
                        }
                        content.splice(i..=i, replacement);
                        return Ok(Point {
                            id: insert_id,
                            offset: grapheme_count(text),
                        });
                    }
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
    let Some(block) = find_node(&doc.content, &block_id) else {
        return false;
    };
    block_offset_of(doc, &block_id, point) >= block.caret_len()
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

fn strip_block_prefix(doc: &mut Document, block_id: &str, count: usize) -> Result<(), SessionError> {
    let block = find_node_mut(&mut doc.content, block_id)
        .ok_or_else(|| SessionError::Message("missing block".into()))?;
    let content = block
        .content_mut()
        .ok_or_else(|| SessionError::Message("no content".into()))?;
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
    Ok(())
}

fn apply_inline_mark(
    doc: &mut Document,
    ids: &mut IdGen,
    block_id: &str,
    start: usize,
    end: usize,
    delim: usize,
    mark: Mark,
) -> Result<(), SessionError> {
    let inner_start = start + delim;
    let inner_end = end - delim;
    delete_block_range(doc, ids, block_id, end - delim, end)?;
    delete_block_range(doc, ids, block_id, start, start + delim)?;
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
) -> Result<(), SessionError> {
    delete_block_range(doc, ids, block_id, start, end)?;
    let marks = vec![Mark::Link {
        href: href.to_string(),
    }];
    insert_in_block(doc, ids, block_id, start, label, &marks)?;
    Ok(())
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
) -> Result<(), SessionError> {
    let a = point_in_block(doc, block_id, start);
    let b = point_in_block(doc, block_id, end);
    delete_range(doc, ids, &a, &b)
}

fn replace_block_with_rule(doc: &mut Document, ids: &mut IdGen, block_id: &str) -> Result<(), SessionError> {
    replace_node(doc, block_id, Node::HorizontalRule {
        id: ids.mint(),
        attrs: Map::new(),
    });
    let para = Node::paragraph(ids.mint());
    insert_blocks_after(doc, &find_hr_id(doc).unwrap_or_default(), vec![para]);
    Ok(())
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
            Node::Paragraph { id, content, .. } | Node::Heading { id, content, .. } => {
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
            Node::HorizontalRule { id, .. } | Node::Image { id, .. } | Node::Opaque { id, .. } => {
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

fn delete_range(doc: &mut Document, ids: &mut IdGen, start: &Point, end: &Point) -> Result<(), SessionError> {
    if start == end {
        return Ok(());
    }
    let start_block = textblock_id(doc, &start.id);
    let end_block = textblock_id(doc, &end.id);
    if start_block.is_some() && start_block == end_block {
        let block_id = start_block.unwrap();
        let a = block_offset_of(doc, &block_id, start);
        let b = block_offset_of(doc, &block_id, end);
        return delete_in_block(doc, ids, &block_id, a.min(b), a.max(b));
    }
    if let (Some(a), Some(b)) = (start_block, end_block) {
        let a_off = block_offset_of(doc, &a, start);
        let b_off = block_offset_of(doc, &b, end);
        let a_len = find_node(&doc.content, &a).map(Node::caret_len).unwrap_or(0);
        delete_in_block(doc, ids, &a, a_off, a_len)?;
        delete_in_block(doc, ids, &b, 0, b_off)?;
        remove_blocks_between(doc, &a, &b);
        join_blocks(doc, &a, &b)?;
        return Ok(());
    }
    if start.id == end.id {
        if matches!(
            find_node(&doc.content, &start.id),
            Some(Node::Image { .. } | Node::HorizontalRule { .. } | Node::Opaque { .. })
        ) {
            take_node(doc, &start.id);
            if doc.content.is_empty() {
                doc.content.push(Node::paragraph(ids.mint()));
            }
        }
    }
    Ok(())
}

fn delete_in_block(
    doc: &mut Document,
    ids: &mut IdGen,
    block_id: &str,
    start: usize,
    end: usize,
) -> Result<(), SessionError> {
    if start >= end {
        return Ok(());
    }
    let block = find_node_mut(&mut doc.content, block_id)
        .ok_or_else(|| SessionError::Message("missing block".into()))?;
    let content = block
        .content_mut()
        .ok_or_else(|| SessionError::Message("no content".into()))?;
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
            other => next.push(other),
        }
    }
    *content = next;
    let _ = ids;
    Ok(())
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

fn join_blocks(doc: &mut Document, left_id: &str, right_id: &str) -> Result<Point, SessionError> {
    let right = take_node(doc, right_id).ok_or_else(|| SessionError::Message("missing right block".into()))?;
    let left = find_node_mut(&mut doc.content, left_id)
        .ok_or_else(|| SessionError::Message("missing left block".into()))?;
    let caret_offset = left.caret_len();
    if let (Some(left_content), Some(right_content)) = (left.content_mut(), Some(right.content().to_vec())) {
        left_content.extend(right_content);
    }
    Ok(point_after_join(doc, left_id, caret_offset))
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

fn split_block(doc: &mut Document, ids: &mut IdGen, block_id: &str, point: &Point) -> Result<String, SessionError> {
    let offset = block_offset_of(doc, block_id, point);
    let block = find_node(&doc.content, block_id)
        .cloned()
        .ok_or_else(|| SessionError::Message("missing block".into()))?;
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
    if let Some(node) = find_node_mut(&mut doc.content, block_id) {
        if let Some(content) = node.content_mut() {
            *content = left;
        }
    }
    insert_sibling_after(doc, ids, block_id, new_block);
    Ok(new_id)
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
            if !l.is_empty() {
                left.push(Node::Text {
                    id: id.clone(),
                    text: l,
                    marks: marks.clone(),
                    attrs: attrs.clone(),
                });
            }
            if !r.is_empty() {
                right.push(Node::Text {
                    id: ids.mint(),
                    text: r,
                    marks: marks.clone(),
                    attrs: attrs.clone(),
                });
            }
        } else {
            right.push(node.clone());
        }
        cursor += len;
    }
    (left, right)
}

fn insert_sibling_after(doc: &mut Document, ids: &mut IdGen, block_id: &str, new_block: Node) {
    if in_list_item(doc, block_id) {
        if let Some(item_id) = parent_id(&doc.content, block_id) {
            if let Some(list_id) = parent_id(&doc.content, &item_id) {
                let item = Node::ListItem {
                    id: ids.mint(),
                    content: vec![new_block],
                    attrs: Map::new(),
                };
                insert_after_in_parent(doc, &list_id, &item_id, item);
                return;
            }
        }
    }
    if in_task_item(doc, block_id) {
        if let Some(item_id) = parent_id(&doc.content, block_id) {
            if let Some(list_id) = parent_id(&doc.content, &item_id) {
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
            }
        }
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

fn lift_block_from_quote(doc: &mut Document, ids: &mut IdGen, block_id: &str) -> Result<String, SessionError> {
    let Some(quote_id) = parent_id(&doc.content, block_id) else {
        return Ok(block_id.to_string());
    };
    if !matches!(
        find_node(&doc.content, &quote_id),
        Some(Node::Quote { .. } | Node::Aside { .. })
    ) {
        return Ok(block_id.to_string());
    }
    let block_index = sibling_index(doc, block_id).unwrap_or(0);
    let quote_index = sibling_index(doc, &quote_id).unwrap_or(0);
    let grand = parent_id(&doc.content, &quote_id);
    let wrapper_children = find_node(&doc.content, &quote_id)
        .map(|n| n.content().len())
        .unwrap_or(0);
    let mut taken = take_node(doc, block_id).ok_or_else(|| SessionError::Message("missing block".into()))?;
    let mut lifted_id = taken.id().to_string();
    if wrapper_children == 1 {
        taken.set_id(quote_id.clone());
        lifted_id = quote_id.clone();
    }
    let insert_at = if block_index == 0 { quote_index } else { quote_index + 1 };
    insert_at_index(doc, grand.as_deref(), insert_at, taken);
    cleanup_empty(doc, ids);
    Ok(lifted_id)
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
    if let Some(parent) = parent_id(&doc.content, id) {
        if let Some(node) = find_node(&doc.content, &parent) {
            return node.content();
        }
    }
    &doc.content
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

fn set_textblock_kind(doc: &mut Document, id: &str, kind: BlockKind) -> Result<(), SessionError> {
    let node = find_node_mut(&mut doc.content, id)
        .ok_or_else(|| SessionError::Message("missing block".into()))?;
    let (content, attrs, old_id) = match node {
        Node::Paragraph { id, content, attrs } | Node::Heading { id, content, attrs, .. } => {
            (content.clone(), attrs.clone(), id.clone())
        }
        _ => return Ok(()),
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
    Ok(())
}

enum Wrap {
    Quote,
    Aside,
    Bullet,
    Ordered,
    Task,
}

fn wrap_block(doc: &mut Document, ids: &mut IdGen, block_id: &str, wrap: Wrap) -> Result<(), SessionError> {
    let block_id = lift_from_wrappers(doc, ids, block_id)?;
    let parent = parent_id(&doc.content, &block_id);
    let index = sibling_index(doc, &block_id).unwrap_or(0);
    let mut taken = take_node(doc, &block_id).ok_or_else(|| SessionError::Message("missing block".into()))?;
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
    Ok(())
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

fn lift_from_wrappers(doc: &mut Document, ids: &mut IdGen, block_id: &str) -> Result<String, SessionError> {
    let mut current = block_id.to_string();
    loop {
        let Some(parent) = parent_id(&doc.content, &current) else {
            break;
        };
        let parent_node = find_node(&doc.content, &parent).cloned();
        match parent_node {
            Some(Node::Quote { .. } | Node::Aside { .. }) => {
                current = lift_block_from_quote(doc, ids, &current)?;
            }
            Some(Node::ListItem { .. }) | Some(Node::TaskItem { .. }) => {
                current = outdent_item(doc, ids, &current)?;
            }
            _ => break,
        }
    }
    Ok(current)
}

fn surviving_textblock(doc: &Document, old_id: &str) -> Option<String> {
    if let Some(node) = find_node(&doc.content, old_id) {
        if node.is_textblock() {
            return Some(old_id.to_string());
        }
        return find_textblock(node.content());
    }
    first_textblock_id(doc)
}

fn cleanup_empty(doc: &mut Document, ids: &mut IdGen) {
    normalize(doc, ids);
    fn walk(nodes: &mut Vec<Node>) {
        nodes.retain(|n| match n {
            Node::Quote { content, .. }
            | Node::Aside { content, .. }
            | Node::BulletList { content, .. }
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
}

fn indent_item(doc: &mut Document, ids: &mut IdGen, block_id: &str) -> Result<(), SessionError> {
    let Some(item_id) = parent_id(&doc.content, block_id) else {
        return Ok(());
    };
    let Some(list_id) = parent_id(&doc.content, &item_id) else {
        return Ok(());
    };
    let list = find_node(&doc.content, &list_id).cloned();
    let Some(list) = list else { return Ok(()) };
    let items = list.content();
    let Some(index) = items.iter().position(|n| n.id() == item_id) else {
        return Ok(());
    };
    if index == 0 {
        return Ok(());
    }
    let taken = take_node(doc, &item_id).unwrap();
    let prev_id = items[index - 1].id().to_string();
    if let Some(prev) = find_node_mut(&mut doc.content, &prev_id) {
        if let Some(content) = prev.content_mut() {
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
                if let Some(kids) = existing.content_mut() {
                    kids.extend(nested.content().to_vec());
                }
            } else {
                content.push(nested);
            }
        }
    }
    cleanup_empty(doc, ids);
    Ok(())
}

fn outdent_item(doc: &mut Document, ids: &mut IdGen, block_id: &str) -> Result<String, SessionError> {
    if in_quote(doc, block_id) {
        return lift_block_from_quote(doc, ids, block_id);
    }
    let Some(item_id) = parent_id(&doc.content, block_id) else {
        return Ok(block_id.to_string());
    };
    let Some(list_id) = parent_id(&doc.content, &item_id) else {
        return Ok(block_id.to_string());
    };
    let taken = take_node(doc, &item_id).unwrap();
    let item_id_kept = taken.id().to_string();
    if let Some(grand) = parent_id(&doc.content, &list_id) {
        if matches!(
            find_node(&doc.content, &grand),
            Some(Node::ListItem { .. } | Node::TaskItem { .. })
        ) {
            let index = sibling_index(doc, &grand).unwrap_or(0);
            let great = parent_id(&doc.content, &grand);
            insert_at_index(doc, great.as_deref(), index + 1, taken);
            cleanup_empty(doc, ids);
            return Ok(block_id.to_string());
        }
    }
    let list_index = sibling_index(doc, &list_id).unwrap_or(doc.content.len());
    let list_parent = parent_id(&doc.content, &list_id);
    let mut blocks = taken.content().to_vec();
    if let Some(first) = blocks.first_mut() {
        first.set_id(item_id_kept.clone());
    }
    for (i, block) in blocks.into_iter().enumerate() {
        insert_at_index(doc, list_parent.as_deref(), list_index + 1 + i, block);
    }
    cleanup_empty(doc, ids);
    Ok(item_id_kept)
}

fn insert_blocks_after(doc: &mut Document, id: &str, nodes: Vec<Node>) {
    for node in nodes.into_iter().rev() {
        insert_after_rootish(doc, id, node);
    }
}

fn replace_node(doc: &mut Document, id: &str, next: Node) {
    if let Some(node) = find_node_mut(&mut doc.content, id) {
        *node = next;
    }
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
    !texts.is_empty() && texts.iter().all(|(_, marks)| marks.iter().any(|m| m.same_kind(mark) && m == mark || m.same_kind(mark) && matches!(mark, Mark::Bold | Mark::Italic | Mark::Underline | Mark::Strike | Mark::Code)))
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
            }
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
) -> Result<(), SessionError> {
    let start_block = textblock_id(doc, &start.id);
    let end_block = textblock_id(doc, &end.id);
    if start_block.is_some() && start_block == end_block {
        let block_id = start_block.unwrap();
        let a = block_offset_of(doc, &block_id, start);
        let b = block_offset_of(doc, &block_id, end);
        return apply_mark_in_block(doc, ids, &block_id, a.min(b), a.max(b), mark, enable);
    }
    let blocks = textblock_ids(doc);
    let mut on = false;
    for block_id in blocks {
        if Some(&block_id) == start_block.as_ref() {
            on = true;
            let a = block_offset_of(doc, &block_id, start);
            let len = find_node(&doc.content, &block_id).map(Node::caret_len).unwrap_or(0);
            apply_mark_in_block(doc, ids, &block_id, a, len, mark, enable)?;
            continue;
        }
        if Some(&block_id) == end_block.as_ref() {
            let b = block_offset_of(doc, &block_id, end);
            apply_mark_in_block(doc, ids, &block_id, 0, b, mark, enable)?;
            break;
        }
        if on {
            let len = find_node(&doc.content, &block_id).map(Node::caret_len).unwrap_or(0);
            apply_mark_in_block(doc, ids, &block_id, 0, len, mark, enable)?;
        }
    }
    Ok(())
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
) -> Result<(), SessionError> {
    if start >= end {
        return Ok(());
    }
    let block = find_node_mut(&mut doc.content, block_id)
        .ok_or_else(|| SessionError::Message("missing block".into()))?;
    let content = block
        .content_mut()
        .ok_or_else(|| SessionError::Message("no content".into()))?;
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
    Ok(())
}

fn toggle_task_at(doc: &mut Document, id: &str) {
    let mut current = id.to_string();
    loop {
        if matches!(find_node(&doc.content, &current), Some(Node::TaskItem { .. })) {
            if let Some(Node::TaskItem { checked, .. }) = find_node_mut(&mut doc.content, &current) {
                *checked = !*checked;
            }
            return;
        }
        match parent_id(&doc.content, &current) {
            Some(parent) => current = parent,
            None => return,
        }
    }
}
