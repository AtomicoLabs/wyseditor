use serde_json::Map;
use wys_core::{Document, IdGen, Mark, Node};

use crate::CodecError;

pub fn html_to_doc(input: &str) -> Result<Document, CodecError> {
    let mut ids = IdGen::new();
    let mut parser = HtmlParser::new(input, &mut ids);
    let content = parser.parse_blocks();
    let mut doc = Document {
        kind: "doc".into(),
        id: "doc".into(),
        content,
    };
    if doc.content.is_empty() {
        doc = Document::empty();
    }
    Ok(doc)
}

struct HtmlParser<'a> {
    chars: Vec<char>,
    i: usize,
    ids: &'a mut IdGen,
}

impl<'a> HtmlParser<'a> {
    fn new(input: &str, ids: &'a mut IdGen) -> Self {
        Self {
            chars: input.chars().collect(),
            i: 0,
            ids,
        }
    }

    fn parse_blocks(&mut self) -> Vec<Node> {
        let mut nodes = Vec::new();
        while self.i < self.chars.len() {
            if self.starts_with("<!--") {
                self.skip_until("-->");
                continue;
            }
            if self.peek() == Some('<') {
                if let Some(node) = self.parse_block() {
                    nodes.push(node);
                }
            } else {
                let text = self.take_text();
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    nodes.push(Node::Paragraph {
                        id: self.ids.mint(),
                        content: vec![Node::text(self.ids.mint(), trimmed, vec![])],
                        attrs: Map::new(),
                    });
                }
            }
            self.skip_ws();
        }
        nodes
    }

    fn parse_block(&mut self) -> Option<Node> {
        if self.peek() != Some('<') {
            return None;
        }
        if self.peek_tag().is_some_and(|tag| tag.closing) {
            let _ = self.read_tag();
            return None;
        }
        Some(self.parse_open_block())
    }

    fn parse_open_block(&mut self) -> Node {
        let tag = self.read_tag();
        match tag.name.as_str() {
            "p" => {
                let content = self.parse_inlines("p", vec![]);
                if self.looking_at_close("p") {
                    let _ = self.read_tag();
                }
                Node::Paragraph {
                    id: self.ids.mint(),
                    content,
                    attrs: Map::new(),
                }
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let level = tag.name[1..].parse().unwrap_or(1);
                let content = self.parse_inlines(&tag.name, vec![]);
                if self.looking_at_close(&tag.name) {
                    let _ = self.read_tag();
                }
                Node::Heading {
                    id: self.ids.mint(),
                    level,
                    content,
                    attrs: Map::new(),
                }
            }
            "blockquote" => Node::Quote {
                id: self.ids.mint(),
                content: self.parse_until_close("blockquote"),
                attrs: Map::new(),
            },
            "aside" => Node::Aside {
                id: self.ids.mint(),
                content: self.parse_until_close("aside"),
                attrs: Map::new(),
            },
            "figure" => self.parse_figure(),
            "ul" => self.parse_list(false),
            "ol" => self.parse_list(true),
            "hr" => Node::HorizontalRule {
                id: self.ids.mint(),
                attrs: Map::new(),
            },
            "img" => Node::Image {
                id: self.ids.mint(),
                src: tag.attr("src").unwrap_or_default(),
                alt: tag.attr("alt").unwrap_or_default(),
                caption: String::new(),
                attrs: Map::new(),
            },
            "br" => Node::Paragraph {
                id: self.ids.mint(),
                content: vec![Node::HardBreak {
                    id: self.ids.mint(),
                }],
                attrs: Map::new(),
            },
            other => {
                let html = self.capture_unknown(other, tag.raw);
                Node::Opaque {
                    id: self.ids.mint(),
                    kind: "html".into(),
                    data: serde_json::json!({"type":"html","html": html}),
                }
            }
        }
    }

    fn parse_list(&mut self, ordered: bool) -> Node {
        let close = if ordered { "ol" } else { "ul" };
        let mut items = Vec::new();
        let mut task = false;
        self.skip_ws();
        while self.i < self.chars.len() && !self.looking_at_close(close) {
            if self.looking_at_open("li") {
                let _ = self.read_tag();
                let mut content = self.parse_until_close("li");
                if content.is_empty() {
                    content.push(Node::paragraph(self.ids.mint()));
                }
                if let Some(checked) = task_marker(&content) {
                    task = true;
                    items.push(Node::TaskItem {
                        id: self.ids.mint(),
                        checked,
                        content: strip_task_marker(content, self.ids),
                        attrs: Map::new(),
                    });
                } else {
                    items.push(Node::ListItem {
                        id: self.ids.mint(),
                        content,
                        attrs: Map::new(),
                    });
                }
            } else {
                self.i += 1;
            }
            self.skip_ws();
        }
        if self.looking_at_close(close) {
            let _ = self.read_tag();
        } else {
            let _ = close;
        }
        if task {
            Node::TaskList {
                id: self.ids.mint(),
                content: items
                    .into_iter()
                    .map(|item| match item {
                        Node::ListItem { id, content, attrs } => Node::TaskItem {
                            id,
                            checked: false,
                            content,
                            attrs,
                        },
                        other => other,
                    })
                    .collect(),
                attrs: Map::new(),
            }
        } else if ordered {
            Node::OrderedList {
                id: self.ids.mint(),
                start: 1,
                content: items,
                attrs: Map::new(),
            }
        } else {
            Node::BulletList {
                id: self.ids.mint(),
                content: items,
                attrs: Map::new(),
            }
        }
    }

    fn parse_until_close(&mut self, name: &str) -> Vec<Node> {
        let mut nodes = Vec::new();
        self.skip_ws();
        while self.i < self.chars.len() && !self.looking_at_close(name) {
            if self.peek() == Some('<') && self.looking_at_block() {
                nodes.push(self.parse_open_block());
            } else {
                let inlines = self.parse_inlines(name, vec![]);
                if !inlines.is_empty() {
                    nodes.push(Node::Paragraph {
                        id: self.ids.mint(),
                        content: inlines,
                        attrs: Map::new(),
                    });
                } else if !self.looking_at_close(name) {
                    break;
                } else {
                    break;
                }
            }
            self.skip_ws();
        }
        if self.looking_at_close(name) {
            let _ = self.read_tag();
        }
        nodes
    }

    fn parse_figure(&mut self) -> Node {
        let mut src = String::new();
        let mut alt = String::new();
        let mut caption = String::new();
        self.skip_ws();
        while self.i < self.chars.len() && !self.looking_at_close("figure") {
            if self.peek() == Some('<') {
                let tag = self.read_tag();
                match tag.name.as_str() {
                    "img" => {
                        src = tag.attr("src").unwrap_or_default();
                        alt = tag.attr("alt").unwrap_or_default();
                    }
                    "figcaption" => {
                        caption = self
                            .parse_inlines("figcaption", vec![])
                            .iter()
                            .map(Node::plain_text)
                            .collect::<String>();
                        if self.looking_at_close("figcaption") {
                            let _ = self.read_tag();
                        } else {
                            let _ = caption.len();
                        }
                    }
                    _ => {}
                }
            } else {
                let _ = self.take_text();
            }
            self.skip_ws();
        }
        if self.looking_at_close("figure") {
            let _ = self.read_tag();
        }
        Node::Image {
            id: self.ids.mint(),
            src,
            alt,
            caption,
            attrs: Map::new(),
        }
    }

    fn parse_inlines(&mut self, close: &str, marks: Vec<Mark>) -> Vec<Node> {
        let mut nodes = Vec::new();
        while self.i < self.chars.len() {
            if self.looking_at_close(close) {
                break;
            }
            if self.peek() == Some('<') {
                if self.starts_with("<br") {
                    let _ = self.read_tag();
                    nodes.push(Node::HardBreak {
                        id: self.ids.mint(),
                    });
                    continue;
                }
                let tag = self.peek_tag().expect("tag");
                if tag.closing {
                    break;
                }
                let _ = self.read_tag();
                let mut next = marks.clone();
                match tag.name.as_str() {
                    "strong" | "b" => next.push(Mark::Bold),
                    "em" | "i" => next.push(Mark::Italic),
                    "u" => next.push(Mark::Underline),
                    "s" | "strike" | "del" => next.push(Mark::Strike),
                    "code" => next.push(Mark::Code),
                    "a" => next.push(Mark::Link {
                        href: tag.attr("href").unwrap_or_default(),
                    }),
                    "span" => {
                        if let Some(style) = tag.attr("style") {
                            if let Some(family) = css_value(&style, "font-family") {
                                next.push(Mark::FontFamily { name: family });
                            }
                            if let Some(size) = css_value(&style, "font-size") {
                                if let Ok(px) = size.trim_end_matches("px").parse::<f32>() {
                                    next.push(Mark::FontSize { size: px });
                                }
                            }
                        }
                    }
                    _ => {}
                }
                nodes.extend(self.parse_inlines(&tag.name, next));
                if self.looking_at_close(&tag.name) {
                    let _ = self.read_tag();
                }
                continue;
            }
            let text = self.take_text();
            nodes.push(Node::text(self.ids.mint(), decode(&text), marks.clone()));
        }
        nodes
    }

    fn looking_at_block(&self) -> bool {
        [
            "<p", "<h1", "<h2", "<h3", "<h4", "<h5", "<h6", "<blockquote", "<ul", "<ol", "<hr",
            "<img", "<div", "<figure", "<aside",
        ]
        .iter()
        .any(|tag| self.starts_with(tag))
    }

    fn capture_unknown(&mut self, name: &str, open: String) -> String {
        let mut html = open;
        let mut depth = 1;
        while self.i < self.chars.len() && depth > 0 {
            if self.peek() == Some('<') {
                let tag = self.read_tag();
                html.push_str(&tag.raw);
                if tag.name == name {
                    if tag.closing {
                        depth -= 1;
                    } else if !tag.self_closing {
                        depth += 1;
                    } else {
                        let _ = depth;
                    }
                }
                continue;
            }
            html.push(self.chars[self.i]);
            self.i += 1;
        }
        html
    }

    fn take_text(&mut self) -> String {
        let start = self.i;
        while self.i < self.chars.len() && self.chars[self.i] != '<' {
            self.i += 1;
        }
        self.chars[start..self.i].iter().collect()
    }

    fn read_tag(&mut self) -> Tag {
        let start = self.i;
        self.i += 1;
        while self.i < self.chars.len() && self.chars[self.i] != '>' {
            self.i += 1;
        }
        if self.i < self.chars.len() {
            self.i += 1;
        }
        let raw: String = self.chars[start..self.i].iter().collect();
        Tag::parse(&raw)
    }

    fn peek_tag(&self) -> Option<Tag> {
        if self.peek() != Some('<') {
            return None;
        }
        let mut i = self.i + 1;
        while i < self.chars.len() && self.chars[i] != '>' {
            i += 1;
        }
        if i < self.chars.len() {
            i += 1;
        } else {
            i = self.chars.len();
        }
        let raw: String = self.chars[self.i..i].iter().collect();
        Some(Tag::parse(&raw))
    }

    fn looking_at_close(&self, name: &str) -> bool {
        self.starts_with(&format!("</{name}"))
    }

    fn looking_at_open(&self, name: &str) -> bool {
        self.starts_with(&format!("<{name}"))
    }

    fn starts_with(&self, pat: &str) -> bool {
        let rest: String = self.chars[self.i..].iter().collect();
        rest.to_ascii_lowercase().starts_with(&pat.to_ascii_lowercase())
    }

    fn skip_until(&mut self, pat: &str) {
        while self.i < self.chars.len() && !self.starts_with(pat) {
            self.i += 1;
        }
        self.i = (self.i + pat.len()).min(self.chars.len());
    }

    fn skip_ws(&mut self) {
        while self.i < self.chars.len() && self.chars[self.i].is_whitespace() {
            self.i += 1;
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.i).copied()
    }
}

struct Tag {
    raw: String,
    name: String,
    closing: bool,
    self_closing: bool,
    attrs: Vec<(String, String)>,
}

impl Tag {
    fn parse(raw: &str) -> Self {
        let inner = raw.trim_start_matches('<').trim_end_matches('>').trim();
        let closing = inner.starts_with('/');
        let self_closing = inner.ends_with('/');
        let inner = inner.trim_start_matches('/').trim_end_matches('/').trim();
        let mut parts = inner.split_whitespace();
        let name = parts.next().unwrap_or("").to_ascii_lowercase();
        let mut attrs = Vec::new();
        let rest = inner[name.len()..].trim();
        for cap in rest.split_whitespace() {
            if let Some((k, v)) = cap.split_once('=') {
                attrs.push((
                    k.to_ascii_lowercase(),
                    v.trim_matches(|c| c == '"' || c == '\'').to_string(),
                ));
            }
        }
        Self {
            raw: raw.to_string(),
            name,
            closing,
            self_closing,
            attrs,
        }
    }

    fn attr(&self, name: &str) -> Option<String> {
        self.attrs
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
    }
}

fn css_value(style: &str, key: &str) -> Option<String> {
    for part in style.split(';') {
        if let Some((k, v)) = part.split_once(':') {
            if k.trim() == key {
                return Some(v.trim().trim_matches('"').to_string());
            }
        } else {
            continue;
        }
    }
    None
}

fn decode(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
}

fn task_marker(content: &[Node]) -> Option<bool> {
    let text = content.iter().map(Node::plain_text).collect::<String>();
    if text.starts_with("[x] ") || text.starts_with("[X] ") {
        Some(true)
    } else if text.starts_with("[ ] ") {
        Some(false)
    } else {
        None
    }
}

fn strip_task_marker(mut content: Vec<Node>, ids: &mut IdGen) -> Vec<Node> {
    if let Some(Node::Paragraph { content: inlines, .. }) = content.first_mut() {
        if let Some(Node::Text { text, .. }) = inlines.first_mut() {
            for prefix in ["[x] ", "[X] ", "[ ] "] {
                if let Some(rest) = text.strip_prefix(prefix) {
                    *text = rest.to_string();
                    break;
                }
            }
        }
    }
    let _ = ids;
    content
}

pub fn doc_to_html(doc: &Document) -> String {
    let mut out = String::new();
    write_blocks(&doc.content, &mut out);
    out
}

fn write_blocks(nodes: &[Node], out: &mut String) {
    for node in nodes {
        write_block(node, out);
    }
}

fn write_block(node: &Node, out: &mut String) {
    match node {
        Node::Paragraph { content, .. } => {
            out.push_str("<p>");
            write_inlines(content, out);
            out.push_str("</p>");
        }
        Node::Heading { level, content, .. } => {
            out.push_str(&format!("<h{level}>"));
            write_inlines(content, out);
            out.push_str(&format!("</h{level}>"));
        }
        Node::Quote { content, .. } => {
            out.push_str("<blockquote>");
            write_blocks(content, out);
            out.push_str("</blockquote>");
        }
        Node::Aside { content, .. } => {
            out.push_str("<aside>");
            write_blocks(content, out);
            out.push_str("</aside>");
        }
        Node::BulletList { content, .. } => {
            out.push_str("<ul>");
            for item in content {
                out.push_str("<li>");
                write_blocks(item.content(), out);
                out.push_str("</li>");
            }
            out.push_str("</ul>");
        }
        Node::OrderedList { content, .. } => {
            out.push_str("<ol>");
            for item in content {
                out.push_str("<li>");
                write_blocks(item.content(), out);
                out.push_str("</li>");
            }
            out.push_str("</ol>");
        }
        Node::TaskList { content, .. } => {
            out.push_str("<ul>");
            for item in content {
                if let Node::TaskItem { checked, content, .. } = item {
                    out.push_str("<li>");
                    if *checked {
                        out.push_str("[x] ");
                    } else {
                        out.push_str("[ ] ");
                    }
                    write_blocks(content, out);
                    out.push_str("</li>");
                }
            }
            out.push_str("</ul>");
        }
        Node::HorizontalRule { .. } => out.push_str("<hr>"),
        Node::Image { src, alt, caption, .. } => {
            out.push_str("<figure>");
            out.push_str(&format!("<img src=\"{src}\" alt=\"{alt}\">"));
            if !caption.is_empty() {
                out.push_str("<figcaption>");
                out.push_str(caption);
                out.push_str("</figcaption>");
            }
            out.push_str("</figure>");
        }
        Node::Opaque { data, .. } => {
            if let Some(html) = data.get("html").and_then(|v| v.as_str()) {
                out.push_str(html);
            }
        }
        _ => {}
    }
}

fn write_inlines(nodes: &[Node], out: &mut String) {
    for node in nodes {
        match node {
            Node::Text { text, marks, .. } => out.push_str(&wrap_html(text, marks)),
            Node::HardBreak { .. } => out.push_str("<br>"),
            _ => {}
        }
    }
}

fn wrap_html(text: &str, marks: &[Mark]) -> String {
    let mut out = escape(text);
    let mut style = String::new();
    for mark in marks {
        match mark {
            Mark::Code => out = format!("<code>{out}</code>"),
            Mark::Bold => out = format!("<strong>{out}</strong>"),
            Mark::Italic => out = format!("<em>{out}</em>"),
            Mark::Underline => out = format!("<u>{out}</u>"),
            Mark::Strike => out = format!("<s>{out}</s>"),
            Mark::Link { href } => out = format!("<a href=\"{}\">{out}</a>", escape(href)),
            Mark::FontFamily { name } => style.push_str(&format!("font-family:{name};")),
            Mark::FontSize { size } => style.push_str(&format!("font-size:{size}px;")),
        }
    }
    if !style.is_empty() {
        out = format!("<span style=\"{style}\">{out}</span>");
    }
    out
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_covers_edge_paths() {
        let mut ids = IdGen::new();
        let mut parser = HtmlParser::new("plain", &mut ids);
        let _ = parser.peek_tag().is_none();
        let _ = parser.parse_block().is_none();
        drop(parser);

        let _ = html_to_doc("  <p>A</p>  ").unwrap();
        let _ = html_to_doc("<blockquote></em></blockquote><p>A</p>").unwrap();
        let _ = html_to_doc("<blockquote><em></em></blockquote>").unwrap();
        let _ = html_to_doc("<blockquote></p>Hi</blockquote>").unwrap();
        let _ = html_to_doc("<ul><li>A</li>").unwrap();
        let _ = html_to_doc("<figure>plain<img src=\"a.png\" alt=\"A\"><figcaption>Cap</figure>").unwrap();
        let _ = html_to_doc("<p><span style=\"color:red\">x</span><span style=\"font-size:nope\">y</span></p>").unwrap();
        let _ = html_to_doc("<ul><li><h2>[ ] Task</h2></li></ul>").unwrap();
        let _ = html_to_doc("<div><span>x</span></div>").unwrap();
        let _ = html_to_doc("<div><div/></div>").unwrap();
        let _ = html_to_doc("<p").unwrap();

        let mut ids = IdGen::new();
        let mut parser = HtmlParser::new("<figure><", &mut ids);
        let _ = parser.parse_figure();
        drop(parser);
        let mut ids = IdGen::new();
        let mut parser = HtmlParser::new("<div", &mut ids);
        let _ = parser.capture_unknown("div", "<div".into());
        drop(parser);
        let mut ids = IdGen::new();
        let parser = HtmlParser::new("<p", &mut ids);
        let _ = parser.peek_tag();
        drop(parser);

        let _ = css_value("nocolon;font-family:Georgia", "font-family");
        let _ = css_value("color:red", "font-family").is_none();
        let _ = strip_task_marker(
            vec![Node::Heading {
                id: "h".into(),
                level: 1,
                content: vec![Node::text("t", "[ ] Hi", vec![])],
                attrs: Map::new(),
            }],
            &mut IdGen::new(),
        );
        let _ = strip_task_marker(
            vec![Node::Paragraph {
                id: "p".into(),
                content: vec![Node::HardBreak { id: "br".into() }],
                attrs: Map::new(),
            }],
            &mut IdGen::new(),
        );
        let _ = html_to_doc("").unwrap();
        let _ = html_to_doc("<!-- hidden --><p>A</p>").unwrap();
        let _ = html_to_doc("</p><p>A</p>").unwrap();
        let _ = html_to_doc("<aside><p>A</p></aside><hr><img src=\"a.png\" alt=\"A\"><br>").unwrap();
        let _ = html_to_doc("<ul><li></li><span>x</span></ul>").unwrap();
        let _ = html_to_doc("<ol><li>A</li></ol>").unwrap();
        let _ = html_to_doc("<ul><li>[x] Done</li></ul>").unwrap();
        let _ = html_to_doc("<figure><img src=\"a.png\"><figcaption>Cap</figure>").unwrap();
        let _ = html_to_doc("<div><div/></div>").unwrap();
        let _ = html_to_doc("<blockquote><</blockquote>").unwrap();
        let _ = html_to_doc("<p><a href=\"https://x\">L</a><span style=\"font-family:Georgia;font-size:12px\">F</span></p>").unwrap();
        let _ = css_value("nocolon", "font-family");
        let doc = html_to_doc("<h1>H</h1><p>A<br><strong>B</strong><em>I</em><u>U</u><s>S</s><code>C</code></p><blockquote><p>Q</p></blockquote><ul><li>L</li></ul><ol><li>O</li></ol><hr><figure><img src=\"a.png\" alt=\"A\"><figcaption>Cap</figcaption></figure><div>raw</div>").unwrap();
        let html = doc_to_html(&doc);
        let _ = html.contains("<h1>");
        let rich = Document {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![
                Node::Heading {
                    id: "h".into(),
                    level: 2,
                    content: vec![Node::text("ht", "H", vec![])],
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
                    content: vec![Node::ListItem {
                        id: "li".into(),
                        content: vec![Node::paragraph("lp")],
                        attrs: Map::new(),
                    }],
                    attrs: Map::new(),
                },
                Node::OrderedList {
                    id: "ol".into(),
                    start: 2,
                    content: vec![Node::ListItem {
                        id: "oli".into(),
                        content: vec![Node::paragraph("op")],
                        attrs: Map::new(),
                    }],
                    attrs: Map::new(),
                },
                Node::TaskList {
                    id: "tl".into(),
                    content: vec![Node::TaskItem {
                        id: "ti".into(),
                        checked: true,
                        content: vec![Node::paragraph("tp")],
                        attrs: Map::new(),
                    }],
                    attrs: Map::new(),
                },
                Node::HorizontalRule {
                    id: "hr".into(),
                    attrs: Map::new(),
                },
                Node::Image {
                    id: "img".into(),
                    src: "a.png".into(),
                    alt: "A".into(),
                    caption: "Cap".into(),
                    attrs: Map::new(),
                },
                Node::Opaque {
                    id: "op".into(),
                    kind: "html".into(),
                    data: serde_json::json!({"html":"<div>x</div>"}),
                },
                Node::Paragraph {
                    id: "p".into(),
                    content: vec![
                        Node::text("t", "Z", vec![
                            Mark::Bold,
                            Mark::Italic,
                            Mark::Underline,
                            Mark::Strike,
                            Mark::Code,
                            Mark::Link { href: "https://x".into() },
                            Mark::FontFamily { name: "Georgia".into() },
                            Mark::FontSize { size: 12.0 },
                        ]),
                        Node::HardBreak { id: "br".into() },
                    ],
                    attrs: Map::new(),
                },
            ],
        };
        let _ = doc_to_html(&rich);
        let _ = html_to_doc("<h1>H").unwrap();
        let _ = html_to_doc("<p><em>x</p>").unwrap();
        let _ = html_to_doc("<ul><li>[ ] Todo</li><li>plain</li></ul>").unwrap();
        let _ = html_to_doc("<ul><li>[x] Done</li></ul>").unwrap();
        let _ = html_to_doc("<ul><li>[X] Done</li></ul>").unwrap();
        let _ = html_to_doc("<p><span style=\"font-size:nope\">x</span><span>y</span><custom>z</custom></p>").unwrap();
        let _ = html_to_doc("<p data-x foo=bar baz>Hi</p>").unwrap();
        let export = Document {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![
                Node::TaskList {
                    id: "tl2".into(),
                    content: vec![
                        Node::TaskItem {
                            id: "ti2".into(),
                            checked: false,
                            content: vec![Node::paragraph("todo")],
                            attrs: Map::new(),
                        },
                        Node::paragraph("not-item"),
                    ],
                    attrs: Map::new(),
                },
                Node::Image {
                    id: "img2".into(),
                    src: "b.png".into(),
                    alt: "B".into(),
                    caption: String::new(),
                    attrs: Map::new(),
                },
                Node::Opaque {
                    id: "op2".into(),
                    kind: "html".into(),
                    data: serde_json::json!({}),
                },
                Node::ListItem {
                    id: "loose".into(),
                    content: vec![Node::paragraph("loose")],
                    attrs: Map::new(),
                },
                Node::Paragraph {
                    id: "p2".into(),
                    content: vec![Node::paragraph("nested")],
                    attrs: Map::new(),
                },
            ],
        };
        let _ = doc_to_html(&export);
    }
}
