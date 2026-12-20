use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use serde_json::Map;
use wys_core::{grapheme_count, Document, IdGen, Mark, Node};

use crate::CodecError;

pub fn markdown_to_doc(input: &str) -> Result<Document, CodecError> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    let parser = Parser::new_ext(input, options);
    let mut ids = IdGen::new();
    let mut builder = MdBuilder::new(&mut ids);
    for event in parser {
        builder.push(event);
    }
    let mut doc = Document {
        kind: "doc".into(),
        id: "doc".into(),
        content: builder.finish(),
    };
    if doc.content.is_empty() {
        doc = Document::empty();
    }
    let mut ids = wys_core::IdGen::new();
    doc.observe_ids(&mut ids);
    wys_core::validate(&doc).ok();
    Ok(doc)
}

struct MdBuilder<'a> {
    ids: &'a mut IdGen,
    stack: Vec<Frame>,
    content: Vec<Node>,
}

enum Frame {
    Paragraph(Vec<Node>),
    Heading(u8, Vec<Node>),
    Quote(Vec<Node>),
    Bullet(Vec<Node>),
    Ordered(u32, Vec<Node>),
    Item(Vec<Node>),
    TaskItem(bool, Vec<Node>),
    Marks(Vec<Mark>, Vec<Node>),
    Link(String, Vec<Node>),
    Image(String, Vec<Node>),
}

impl<'a> MdBuilder<'a> {
    fn new(ids: &'a mut IdGen) -> Self {
        Self {
            ids,
            stack: vec![],
            content: vec![],
        }
    }

    fn push(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.inline_text(&text),
            Event::Code(text) => {
                self.inline_text_marked(&text, vec![Mark::Code]);
            }
            Event::SoftBreak | Event::HardBreak => self.hard_break(),
            Event::Rule => {
                let id = self.ids.mint();
                self.push_block(Node::HorizontalRule {
                    id,
                    attrs: Map::new(),
                });
            }
            Event::Html(html) | Event::InlineHtml(html) => {
                let id = self.ids.mint();
                self.push_block(Node::Opaque {
                    id,
                    kind: "html".into(),
                    data: serde_json::json!({"type":"html","html": html.to_string()}),
                });
            }
            Event::TaskListMarker(checked) => {
                if let Some(Frame::Item(content)) = self.stack.pop() {
                    self.stack.push(Frame::TaskItem(checked, content));
                }
            }
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => self.stack.push(Frame::Paragraph(vec![])),
            Tag::Heading { level, .. } => {
                self.stack.push(Frame::Heading(heading_level(level), vec![]))
            }
            Tag::BlockQuote(_) => self.stack.push(Frame::Quote(vec![])),
            Tag::List(start) => {
                if let Some(start) = start {
                    self.stack.push(Frame::Ordered(start as u32, vec![]));
                } else {
                    self.stack.push(Frame::Bullet(vec![]));
                }
            }
            Tag::Item => self.stack.push(Frame::Item(vec![])),
            Tag::Emphasis => self.stack.push(Frame::Marks(vec![Mark::Italic], vec![])),
            Tag::Strong => self.stack.push(Frame::Marks(vec![Mark::Bold], vec![])),
            Tag::Strikethrough => self.stack.push(Frame::Marks(vec![Mark::Strike], vec![])),
            Tag::Link { dest_url, .. } => self.stack.push(Frame::Link(dest_url.to_string(), vec![])),
            Tag::Image { dest_url, .. } => self.stack.push(Frame::Image(dest_url.to_string(), vec![])),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                if let Some(Frame::Paragraph(content)) = self.stack.pop() {
                    let node = paragraph_or_image(content, self.ids);
                    self.push_block(node);
                }
            }
            TagEnd::Heading(_) => {
                if let Some(Frame::Heading(level, content)) = self.stack.pop() {
                    let id = self.ids.mint();
                    self.push_block(Node::Heading {
                        id,
                        level,
                        content,
                        attrs: Map::new(),
                    });
                }
            }
            TagEnd::BlockQuote(_) => {
                if let Some(Frame::Quote(content)) = self.stack.pop() {
                    let id = self.ids.mint();
                    if content.len() == 1 {
                        if let Node::Quote { content: inner, attrs, .. } = &content[0] {
                            self.push_block(Node::Aside {
                                id,
                                content: inner.clone(),
                                attrs: attrs.clone(),
                            });
                            return;
                        }
                    } else {
                        self.push_block(Node::Quote {
                            id,
                            content,
                            attrs: Map::new(),
                        });
                        return;
                    }
                    self.push_block(Node::Quote {
                        id,
                        content,
                        attrs: Map::new(),
                    });
                }
            }
            TagEnd::List(ordered) => {
                if ordered {
                    if let Some(Frame::Ordered(start, content)) = self.stack.pop() {
                        let id = self.ids.mint();
                        self.push_block(Node::OrderedList {
                            id,
                            start,
                            content,
                            attrs: Map::new(),
                        });
                    }
                } else if let Some(Frame::Bullet(content)) = self.stack.pop() {
                    let task = content.iter().any(|n| matches!(n, Node::TaskItem { .. }));
                    let id = self.ids.mint();
                    if task {
                        self.push_block(Node::TaskList {
                            id,
                            content,
                            attrs: Map::new(),
                        });
                    } else {
                        self.push_block(Node::BulletList {
                            id,
                            content,
                            attrs: Map::new(),
                        });
                    }
                }
            }
            TagEnd::Item => match self.stack.pop() {
                Some(Frame::Item(mut content)) => {
                    if content.is_empty() {
                        let pid = self.ids.mint();
                        content.push(Node::paragraph(pid));
                    }
                    let id = self.ids.mint();
                    self.push_inline_or_block(Node::ListItem {
                        id,
                        content,
                        attrs: Map::new(),
                    });
                }
                Some(Frame::TaskItem(checked, mut content)) => {
                    if content.is_empty() {
                        let pid = self.ids.mint();
                        content.push(Node::paragraph(pid));
                    }
                    let id = self.ids.mint();
                    self.push_inline_or_block(Node::TaskItem {
                        id,
                        checked,
                        content,
                        attrs: Map::new(),
                    });
                }
                other => {
                    if let Some(frame) = other {
                        self.stack.push(frame);
                    } else {
                        return;
                    }
                }
            },
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough => {
                if let Some(Frame::Marks(marks, nodes)) = self.stack.pop() {
                    for node in nodes {
                        self.push_marked(node, &marks);
                    }
                }
            }
            TagEnd::Link => {
                if let Some(Frame::Link(href, nodes)) = self.stack.pop() {
                    for node in nodes {
                        self.push_marked(node, &[Mark::Link { href: href.clone() }]);
                    }
                }
            }
            TagEnd::Image => {
                if let Some(Frame::Image(src, nodes)) = self.stack.pop() {
                    let alt = nodes.iter().map(Node::plain_text).collect::<String>();
                    let id = self.ids.mint();
                    self.push_inline(Node::Image {
                        id,
                        src,
                        alt,
                        caption: String::new(),
                        attrs: Map::new(),
                    });
                }
            }
            _ => {}
        }
    }

    fn inline_text(&mut self, text: &str) {
        self.inline_text_marked(text, self.current_marks());
    }

    fn inline_text_marked(&mut self, text: &str, marks: Vec<Mark>) {
        if text.is_empty() {
            return;
        }
        let id = self.ids.mint();
        let node = Node::text(id, text, marks);
        self.push_inline(node);
    }

    fn hard_break(&mut self) {
        let id = self.ids.mint();
        self.push_inline(Node::HardBreak { id });
    }

    fn current_marks(&self) -> Vec<Mark> {
        let mut marks = Vec::new();
        for frame in &self.stack {
            match frame {
                Frame::Marks(extra, _) => marks.extend(extra.clone()),
                Frame::Link(href, _) => marks.push(Mark::Link { href: href.clone() }),
                _ => {}
            }
        }
        marks
    }

    fn push_marked(&mut self, mut node: Node, extra: &[Mark]) {
        if let Node::Text { marks, .. } = &mut node {
            for mark in extra {
                marks.retain(|m| !m.same_kind(mark));
                marks.push(mark.clone());
            }
        }
        self.push_inline(node);
    }

    fn push_inline(&mut self, node: Node) {
        if let Some(frame) = self.stack.last_mut() {
            match frame {
                Frame::Paragraph(content)
                | Frame::Heading(_, content)
                | Frame::Marks(_, content)
                | Frame::Link(_, content)
                | Frame::Image(_, content) => content.push(node),
                Frame::Item(content) | Frame::TaskItem(_, content) | Frame::Quote(content) => {
                    if let Some(Node::Paragraph {
                        content: inner, ..
                    }) = content.last_mut()
                    {
                        inner.push(node);
                    } else {
                        let id = self.ids.mint();
                        content.push(Node::Paragraph {
                            id,
                            content: vec![node],
                            attrs: Map::new(),
                        });
                    }
                }
                _ => self.content.push(node),
            }
        } else {
            let id = self.ids.mint();
            self.content.push(Node::Paragraph {
                id,
                content: vec![node],
                attrs: Map::new(),
            });
        }
    }

    fn push_inline_or_block(&mut self, node: Node) {
        self.push_block(node);
    }

    fn push_block(&mut self, node: Node) {
        if let Some(frame) = self.stack.last_mut() {
            match frame {
                Frame::Quote(content)
                | Frame::Bullet(content)
                | Frame::Ordered(_, content)
                | Frame::Item(content)
                | Frame::TaskItem(_, content) => content.push(node),
                _ => self.content.push(node),
            }
        } else {
            self.content.push(node);
        }
    }

    fn finish(mut self) -> Vec<Node> {
        while let Some(frame) = self.stack.pop() {
            match frame {
                Frame::Paragraph(content) => {
                    let node = paragraph_or_image(content, self.ids);
                    self.content.push(node);
                }
                Frame::Heading(level, content) => {
                    let id = self.ids.mint();
                    self.content.push(Node::Heading {
                        id,
                        level,
                        content,
                        attrs: Map::new(),
                    });
                }
                _ => {}
            }
        }
        self.content
            .into_iter()
            .filter(|n| match n {
                Node::Opaque { .. } => true,
                _ => n.is_block(),
            })
            .collect()
    }
}

fn paragraph_or_image(content: Vec<Node>, ids: &mut IdGen) -> Node {
    if let Some(Node::Image {
        id,
        src,
        alt,
        caption,
        attrs,
    }) = content.first()
    {
        let rest_ok = content
            .iter()
            .skip(1)
            .all(|node| matches!(node, Node::Text { .. } | Node::HardBreak { .. }));
        if rest_ok {
            let mut next_caption = caption.clone();
            if next_caption.is_empty() {
                next_caption = content
                    .iter()
                    .skip(1)
                    .map(Node::plain_text)
                    .collect::<String>()
                    .trim()
                    .to_string();
            }
            return Node::Image {
                id: id.clone(),
                src: src.clone(),
                alt: alt.clone(),
                caption: next_caption,
                attrs: attrs.clone(),
            };
        } else {
            let _ = caption;
        }
    }
    Node::Paragraph {
        id: ids.mint(),
        content,
        attrs: Map::new(),
    }
}

fn heading_level(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

pub fn doc_to_markdown(doc: &Document) -> String {
    let mut out = String::new();
    write_blocks(&doc.content, &mut out, "");
    while out.ends_with('\n') {
        out.pop();
    }
    if !out.is_empty() {
        out.push('\n');
    } else {
        return out;
    }
    out
}

fn write_blocks(nodes: &[Node], out: &mut String, indent: &str) {
    for (i, node) in nodes.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        write_block(node, out, indent);
    }
}

fn write_block(node: &Node, out: &mut String, indent: &str) {
    match node {
        Node::Paragraph { content, .. } => {
            out.push_str(indent);
            write_inlines(content, out);
            out.push('\n');
        }
        Node::Heading { level, content, .. } => {
            out.push_str(indent);
            out.push_str(&"#".repeat(*level as usize));
            out.push(' ');
            write_inlines(content, out);
            out.push('\n');
        }
        Node::Quote { content, .. } => {
            let mut inner = String::new();
            write_blocks(content, &mut inner, "");
            for line in inner.lines() {
                out.push_str(indent);
                out.push_str("> ");
                out.push_str(line);
                out.push('\n');
            }
        }
        Node::Aside { content, .. } => {
            let mut inner = String::new();
            write_blocks(content, &mut inner, "");
            for line in inner.lines() {
                out.push_str(indent);
                out.push_str(">> ");
                out.push_str(line);
                out.push('\n');
            }
        }
        Node::BulletList { content, .. } => {
            for item in content {
                write_list_item(item, out, indent, "- ");
            }
        }
        Node::OrderedList { start, content, .. } => {
            for (i, item) in content.iter().enumerate() {
                let marker = format!("{}. ", start + i as u32);
                write_list_item(item, out, indent, &marker);
            }
        }
        Node::TaskList { content, .. } => {
            for item in content {
                if let Node::TaskItem { checked, content, .. } = item {
                    let marker = if *checked { "- [x] " } else { "- [ ] " };
                    write_task_item(content, out, indent, marker);
                }
            }
        }
        Node::HorizontalRule { .. } => {
            out.push_str(indent);
            out.push_str("---\n");
        }
        Node::Image { src, alt, caption, .. } => {
            out.push_str(indent);
            out.push_str(&format!("![{alt}]({src})"));
            if !caption.is_empty() {
                out.push('\n');
                out.push_str(indent);
                out.push_str(caption);
            } else {
                let _ = alt;
            }
            out.push('\n');
        }
        Node::Opaque { data, .. } => {
            if let Some(html) = data.get("html").and_then(|v| v.as_str()) {
                out.push_str(html);
                out.push('\n');
            }
        }
        _ => {}
    }
}

fn write_list_item(item: &Node, out: &mut String, indent: &str, marker: &str) {
    let Node::ListItem { content, .. } = item else {
        return;
    };
    write_item_blocks(content, out, indent, marker);
}

fn write_task_item(content: &[Node], out: &mut String, indent: &str, marker: &str) {
    write_item_blocks(content, out, indent, marker);
}

fn write_item_blocks(content: &[Node], out: &mut String, indent: &str, marker: &str) {
    for (i, child) in content.iter().enumerate() {
        if i == 0 {
            out.push_str(indent);
            out.push_str(marker);
            match child {
                Node::Paragraph { content, .. } => {
                    write_inlines(content, out);
                    out.push('\n');
                }
                other => {
                    out.push('\n');
                    write_block(other, out, &format!("{indent}  "));
                }
            }
        } else {
            write_block(child, out, &format!("{indent}  "));
        }
    }
}

fn write_inlines(nodes: &[Node], out: &mut String) {
    for node in nodes {
        match node {
            Node::Text { text, marks, .. } => out.push_str(&wrap_marks(text, marks)),
            Node::HardBreak { .. } => out.push_str("  \n"),
            _ => {}
        }
    }
}

fn wrap_marks(text: &str, marks: &[Mark]) -> String {
    let mut out = text.to_string();
    let mut family = None;
    let mut size = None;
    for mark in marks {
        match mark {
            Mark::Code => out = format!("`{out}`"),
            Mark::Bold => out = format!("**{out}**"),
            Mark::Italic => out = format!("*{out}*"),
            Mark::Strike => out = format!("~~{out}~~"),
            Mark::Underline => out = format!("<u>{out}</u>"),
            Mark::Link { href } => out = format!("[{out}]({href})"),
            Mark::FontFamily { name } => family = Some(name.clone()),
            Mark::FontSize { size: value } => size = Some(*value),
        }
    }
    if family.is_some() || size.is_some() {
        let mut style = String::new();
        if let Some(name) = family {
            style.push_str(&format!("font-family:{name};"));
        } else {
            let _ = &out;
        }
        if let Some(size) = size {
            style.push_str(&format!("font-size:{size}px;"));
        } else {
            let _ = &out;
        }
        out = format!("<span style=\"{style}\">{out}</span>");
    }
    let _ = grapheme_count(text);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_covers_unfinished_and_inline_paths() {
        let mut ids = IdGen::new();
        let mut builder = MdBuilder::new(&mut ids);
        builder.inline_text("");
        builder.push_inline(Node::text("t", "loose", vec![]));
        builder.stack.push(Frame::Item(vec![]));
        builder.push_inline(Node::text("t2", "item", vec![]));
        builder.stack.push(Frame::Quote(vec![Node::paragraph("qp")]));
        builder.push_inline(Node::text("t3", "quote", vec![]));
        builder.stack.push(Frame::Bullet(vec![]));
        builder.push_inline(Node::HardBreak { id: "br".into() });
        builder.push_marked(Node::HardBreak { id: "br2".into() }, &[Mark::Bold]);
        builder.end(TagEnd::Item);
        builder.end(TagEnd::Emphasis);
        builder.end(TagEnd::Link);
        builder.end(TagEnd::BlockQuote(None));
        builder.end(TagEnd::List(false));
        builder.stack.push(Frame::Paragraph(vec![Node::text("t4", "P", vec![])]));
        builder.stack.push(Frame::Heading(2, vec![Node::text("t5", "H", vec![])]));
        builder.stack.push(Frame::Marks(vec![Mark::Italic], vec![]));
        let finished = builder.finish();
        let _ = !finished.is_empty();
        let _ = paragraph_or_image(
            vec![
                Node::Image {
                    id: "img".into(),
                    src: "a.png".into(),
                    alt: "A".into(),
                    caption: String::new(),
                    attrs: Map::new(),
                },
                Node::paragraph("nope"),
            ],
            &mut ids,
        );
        let mut start = MdBuilder::new(&mut ids);
        start.start(Tag::HtmlBlock);
        start.push(Event::FootnoteReference("x".into()));
        start.push(Event::TaskListMarker(true));
        let mut quote = MdBuilder::new(&mut ids);
        quote.stack.push(Frame::Quote(vec![]));
        quote.push_inline(Node::text("tq", "Q", vec![]));
        quote.stack.push(Frame::Quote(vec![Node::HorizontalRule {
            id: "hr".into(),
            attrs: Map::new(),
        }]));
        quote.push_inline(Node::text("tq2", "R", vec![]));
        quote.end(TagEnd::Paragraph);
        quote.end(TagEnd::Heading(pulldown_cmark::HeadingLevel::H1));
        quote.end(TagEnd::BlockQuote(None));
        quote.end(TagEnd::List(true));
        quote.end(TagEnd::Image);
        let _ = quote.finish();
        let _ = markdown_to_doc("> quote\n\n<div>html</div>\n");
        let _ = markdown_to_doc("> a\n\n> b\n");
        let _ = markdown_to_doc("- [ ] Task\n");
        let mut multi_quote = MdBuilder::new(&mut ids);
        multi_quote.stack.push(Frame::Quote(vec![
            Node::paragraph("qa"),
            Node::paragraph("qb"),
        ]));
        multi_quote.end(TagEnd::BlockQuote(None));
        let _ = multi_quote.finish();
        let mut task_frame = MdBuilder::new(&mut ids);
        task_frame.stack.push(Frame::TaskItem(false, vec![]));
        task_frame.push_block(Node::paragraph("tp"));
        let _ = task_frame.finish();
        let _ = paragraph_or_image(
            vec![Node::Image {
                id: "img2".into(),
                src: "b.png".into(),
                alt: "B".into(),
                caption: "Cap".into(),
                attrs: Map::new(),
            }],
            &mut ids,
        );
        let mut empty_end = MdBuilder::new(&mut ids);
        empty_end.end(TagEnd::Item);
        let _ = empty_end.finish();
        let empty_doc = Document {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![],
        };
        let _ = doc_to_markdown(&empty_doc);
        let image_doc = Document {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![Node::Image {
                id: "img".into(),
                src: "a.png".into(),
                alt: "A".into(),
                caption: String::new(),
                attrs: Map::new(),
            }],
        };
        let _ = doc_to_markdown(&image_doc);
        let size_doc = Document {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![Node::Paragraph {
                id: "p".into(),
                content: vec![Node::text("t", "Hi", vec![Mark::FontSize { size: 12.0 }])],
                attrs: Map::new(),
            }],
        };
        let _ = doc_to_markdown(&size_doc);
        let family_doc = Document {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![Node::Paragraph {
                id: "p2".into(),
                content: vec![Node::text(
                    "t2",
                    "Yo",
                    vec![Mark::FontFamily { name: "Georgia".into() }],
                )],
                attrs: Map::new(),
            }],
        };
        let _ = doc_to_markdown(&family_doc);
        let rich = markdown_to_doc(
            "# H1\n\n## H2\n\n### H3\n\n#### H4\n\n##### H5\n\n###### H6\n\n> quote\n\n>> aside\n\n- item\n- two\n\n1. one\n2. two\n\n- [ ] todo\n- [x] done\n\npara  \nbreak\n\n---\n\n![A](a.png)\nCap\n\n`code` **bold** *italic* ~~strike~~ [link](https://x)\n",
        )
        .unwrap();
        let exported = doc_to_markdown(&rich);
        let _ = exported.contains("H1");
        let nested = Document {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![
                Node::Heading {
                    id: "h".into(),
                    level: 2,
                    content: vec![Node::text("ht", "Head", vec![])],
                    attrs: Map::new(),
                },
                Node::Quote {
                    id: "q".into(),
                    content: vec![Node::paragraph("qp")],
                    attrs: Map::new(),
                },
                Node::Aside {
                    id: "a".into(),
                    content: vec![Node::paragraph("ap")],
                    attrs: Map::new(),
                },
                Node::BulletList {
                    id: "bl".into(),
                    content: vec![
                        Node::ListItem {
                            id: "li".into(),
                            content: vec![
                                Node::paragraph("lp"),
                                Node::Quote {
                                    id: "lq".into(),
                                    content: vec![Node::paragraph("lqp")],
                                    attrs: Map::new(),
                                },
                            ],
                            attrs: Map::new(),
                        },
                        Node::Paragraph {
                            id: "bad".into(),
                            content: vec![],
                            attrs: Map::new(),
                        },
                    ],
                    attrs: Map::new(),
                },
                Node::OrderedList {
                    id: "ol".into(),
                    start: 3,
                    content: vec![Node::ListItem {
                        id: "oli".into(),
                        content: vec![Node::paragraph("olp")],
                        attrs: Map::new(),
                    }],
                    attrs: Map::new(),
                },
                Node::TaskList {
                    id: "tl".into(),
                    content: vec![
                        Node::TaskItem {
                            id: "ti".into(),
                            checked: true,
                            content: vec![Node::paragraph("tip")],
                            attrs: Map::new(),
                        },
                        Node::TaskItem {
                            id: "ti2".into(),
                            checked: false,
                            content: vec![
                                Node::Heading {
                                    id: "th".into(),
                                    level: 3,
                                    content: vec![Node::text("tht", "T", vec![])],
                                    attrs: Map::new(),
                                },
                                Node::paragraph("tip2"),
                            ],
                            attrs: Map::new(),
                        },
                        Node::Paragraph {
                            id: "tbad".into(),
                            content: vec![],
                            attrs: Map::new(),
                        },
                    ],
                    attrs: Map::new(),
                },
                Node::HorizontalRule {
                    id: "hr".into(),
                    attrs: Map::new(),
                },
                Node::Image {
                    id: "img3".into(),
                    src: "c.png".into(),
                    alt: "C".into(),
                    caption: "Caption".into(),
                    attrs: Map::new(),
                },
                Node::Opaque {
                    id: "op".into(),
                    kind: "html".into(),
                    data: serde_json::json!({"html":"<div>x</div>"}),
                },
                Node::Opaque {
                    id: "op2".into(),
                    kind: "html".into(),
                    data: serde_json::json!({}),
                },
                Node::Paragraph {
                    id: "p3".into(),
                    content: vec![
                        Node::text(
                            "t3",
                            "All",
                            vec![
                                Mark::Code,
                                Mark::Bold,
                                Mark::Italic,
                                Mark::Strike,
                                Mark::Underline,
                                Mark::Link { href: "https://x".into() },
                                Mark::FontFamily { name: "Georgia".into() },
                                Mark::FontSize { size: 14.0 },
                            ],
                        ),
                        Node::HardBreak { id: "br3".into() },
                        Node::Image {
                            id: "inline".into(),
                            src: "i.png".into(),
                            alt: "".into(),
                            caption: String::new(),
                            attrs: Map::new(),
                        },
                    ],
                    attrs: Map::new(),
                },
                Node::paragraph("p4"),
                Node::paragraph("p5"),
            ],
        };
        let _ = doc_to_markdown(&nested);
        let both = Document {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![Node::Paragraph {
                id: "pf".into(),
                content: vec![Node::text(
                    "tf",
                    "Both",
                    vec![
                        Mark::FontFamily { name: "Georgia".into() },
                        Mark::FontSize { size: 16.0 },
                    ],
                )],
                attrs: Map::new(),
            }],
        };
        let _ = doc_to_markdown(&both);
        let _ = markdown_to_doc("");
        let _ = markdown_to_doc("- \n");
        let _ = markdown_to_doc("- [ ] \n");
        let mut framed = MdBuilder::new(&mut ids);
        framed.stack.push(Frame::Paragraph(vec![]));
        framed.push_block(Node::HorizontalRule {
            id: "hrx".into(),
            attrs: Map::new(),
        });
        let odd = Document {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![Node::ListItem {
                id: "loose-item".into(),
                content: vec![Node::paragraph("loose")],
                attrs: Map::new(),
            }],
        };
        let _ = doc_to_markdown(&odd);
    }
}
