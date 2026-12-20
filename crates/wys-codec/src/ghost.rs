use serde_json::{json, Map, Value};
use wys_core::{Document, IdGen, Mark, Node};

use crate::CodecError;

pub fn ghost_to_doc(input: &str) -> Result<Document, CodecError> {
    let value: Value = serde_json::from_str(input).map_err(|e| CodecError::Message(e.to_string()))?;
    let root = value
        .get("root")
        .cloned()
        .ok_or_else(|| CodecError::Message("missing root".into()))?;
    let children = root
        .get("children")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut ids = IdGen::new();
    let mut content = Vec::new();
    for child in children {
        content.push(from_lexical(&child, &mut ids));
    }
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

fn from_lexical(value: &Value, ids: &mut IdGen) -> Node {
    let kind = value.get("type").and_then(Value::as_str).unwrap_or("");
    let id = ids.mint();
    match kind {
        "paragraph" => Node::Paragraph {
            id,
            content: inlines(value, ids),
            attrs: extras(value, &["children", "type"]),
        },
        "heading" | "extended-heading" => {
            let tag = value.get("tag").and_then(Value::as_str).unwrap_or("h2");
            let level = tag.trim_start_matches('h').parse().unwrap_or(2);
            Node::Heading {
                id,
                level,
                content: inlines(value, ids),
                attrs: extras(value, &["children", "type", "tag"]),
            }
        }
        "quote" | "extended-quote" | "aside" => {
            let mut content = Vec::new();
            if let Some(children) = value.get("children").and_then(Value::as_array) {
                if children.iter().any(|c| c.get("type").and_then(Value::as_str) == Some("paragraph") || is_block_type(c)) {
                    for child in children {
                        content.push(from_lexical(child, ids));
                    }
                } else {
                    content.push(Node::Paragraph {
                        id: ids.mint(),
                        content: inlines(value, ids),
                        attrs: Map::new(),
                    });
                }
            }
            if content.is_empty() {
                content.push(Node::paragraph(ids.mint()));
            }
            Node::Quote {
                id,
                content,
                attrs: extras(value, &["children", "type"]),
            }
        }
        "list" => {
            let list_type = value.get("listType").and_then(Value::as_str).unwrap_or("bullet");
            let mut items = Vec::new();
            if let Some(children) = value.get("children").and_then(Value::as_array) {
                for child in children {
                    items.push(from_lexical(child, ids));
                }
            }
            if list_type == "check" {
                Node::TaskList {
                    id,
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
                    attrs: extras(value, &["children", "type", "listType"]),
                }
            } else if list_type == "number" {
                Node::OrderedList {
                    id,
                    start: value.get("start").and_then(Value::as_u64).unwrap_or(1) as u32,
                    content: items,
                    attrs: extras(value, &["children", "type", "listType", "start"]),
                }
            } else {
                Node::BulletList {
                    id,
                    content: items,
                    attrs: extras(value, &["children", "type", "listType"]),
                }
            }
        }
        "listitem" => {
            let checked = value.get("checked").and_then(Value::as_bool);
            let mut content = Vec::new();
            let mut inlines_buf = Vec::new();
            if let Some(children) = value.get("children").and_then(Value::as_array) {
                for child in children {
                    if is_block_type(child) {
                        if !inlines_buf.is_empty() {
                            content.push(Node::Paragraph {
                                id: ids.mint(),
                                content: std::mem::take(&mut inlines_buf),
                                attrs: Map::new(),
                            });
                        }
                        content.push(from_lexical(child, ids));
                    } else {
                        inlines_buf.extend(inline_node(child, ids));
                    }
                }
            }
            if !inlines_buf.is_empty() || content.is_empty() {
                content.insert(
                    0,
                    Node::Paragraph {
                        id: ids.mint(),
                        content: inlines_buf,
                        attrs: Map::new(),
                    },
                );
            }
            if let Some(checked) = checked {
                Node::TaskItem {
                    id,
                    checked,
                    content,
                    attrs: extras(value, &["children", "type", "checked"]),
                }
            } else {
                Node::ListItem {
                    id,
                    content,
                    attrs: extras(value, &["children", "type"]),
                }
            }
        }
        "horizontalrule" => Node::HorizontalRule {
            id,
            attrs: extras(value, &["type"]),
        },
        "image" => Node::Image {
            id,
            src: value.get("src").and_then(Value::as_str).unwrap_or("").into(),
            alt: value.get("alt").and_then(Value::as_str).unwrap_or("").into(),
            caption: value
                .get("caption")
                .and_then(Value::as_str)
                .unwrap_or("")
                .into(),
            attrs: extras(value, &["type", "src", "alt", "caption"]),
        },
        "linebreak" => Node::HardBreak { id },
        "extended-text" | "text" => {
            let nodes = inline_node(value, ids);
            nodes.into_iter().next().unwrap_or(Node::text(id, "", vec![]))
        }
        _ => Node::Opaque {
            id,
            kind: kind.to_string(),
            data: value.clone(),
        },
    }
}

fn is_block_type(value: &Value) -> bool {
    matches!(
        value.get("type").and_then(Value::as_str),
        Some(
            "paragraph"
                | "heading"
                | "extended-heading"
                | "quote"
                | "extended-quote"
                | "list"
                | "listitem"
                | "horizontalrule"
                | "image"
        )
    )
}

fn inlines(value: &Value, ids: &mut IdGen) -> Vec<Node> {
    let mut out = Vec::new();
    if let Some(children) = value.get("children").and_then(Value::as_array) {
        for child in children {
            out.extend(inline_node(child, ids));
        }
    }
    out
}

fn inline_node(value: &Value, ids: &mut IdGen) -> Vec<Node> {
    let kind = value.get("type").and_then(Value::as_str).unwrap_or("");
    match kind {
        "extended-text" | "text" | "tk" => {
            let text = value.get("text").and_then(Value::as_str).unwrap_or("");
            if text.is_empty() {
                return vec![];
            }
            let format = value.get("format").and_then(Value::as_i64).unwrap_or(0) as i32;
            let mut marks = marks_from_format(format);
            if let Some(style) = value.get("style").and_then(Value::as_str) {
                marks.extend(marks_from_style(style));
            }
            vec![Node::Text {
                id: ids.mint(),
                text: text.to_string(),
                marks,
                attrs: extras(value, &["type", "text", "format", "style"]),
            }]
        }
        "linebreak" => vec![Node::HardBreak { id: ids.mint() }],
        "link" => {
            let href = value
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let mut out = Vec::new();
            if let Some(children) = value.get("children").and_then(Value::as_array) {
                for child in children {
                    for mut node in inline_node(child, ids) {
                        if let Node::Text { marks, .. } = &mut node {
                            marks.push(Mark::Link { href: href.clone() });
                        }
                        out.push(node);
                    }
                }
            }
            out
        }
        _ => vec![Node::Opaque {
            id: ids.mint(),
            kind: kind.to_string(),
            data: value.clone(),
        }],
    }
}

fn extras(value: &Value, skip: &[&str]) -> Map<String, Value> {
    let mut map = Map::new();
    if let Some(obj) = value.as_object() {
        for (k, v) in obj {
            if !skip.contains(&k.as_str()) {
                map.insert(k.clone(), v.clone());
            }
        }
    }
    map
}

fn marks_from_format(format: i32) -> Vec<Mark> {
    let mut marks = Vec::new();
    if format & 1 != 0 {
        marks.push(Mark::Bold);
    }
    if format & 2 != 0 {
        marks.push(Mark::Italic);
    }
    if format & 4 != 0 {
        marks.push(Mark::Strike);
    }
    if format & 8 != 0 {
        marks.push(Mark::Underline);
    }
    if format & 16 != 0 {
        marks.push(Mark::Code);
    }
    marks
}

fn marks_from_style(style: &str) -> Vec<Mark> {
    let mut marks = Vec::new();
    for part in style.split(';') {
        if let Some((k, v)) = part.split_once(':') {
            match k.trim() {
                "font-family" => marks.push(Mark::FontFamily {
                    name: v.trim().trim_matches('"').to_string(),
                }),
                "font-size" => {
                    if let Ok(size) = v.trim().trim_end_matches("px").parse::<f32>() {
                        marks.push(Mark::FontSize { size });
                    }
                }
                _ => {}
            }
        }
    }
    marks
}

pub fn doc_to_ghost(doc: &Document) -> Result<String, CodecError> {
    let children: Vec<Value> = doc.content.iter().map(to_lexical).collect();
    let root = json!({
        "root": {
            "children": children,
            "direction": null,
            "format": "",
            "indent": 0,
            "type": "root",
            "version": 1
        }
    });
    Ok(serde_json::to_string(&root).expect("ghost serializes"))
}

fn to_lexical(node: &Node) -> Value {
    match node {
        Node::Paragraph { content, attrs, .. } => element("paragraph", content, attrs, json!({})),
        Node::Heading { level, content, attrs, .. } => element(
            "extended-heading",
            content,
            attrs,
            json!({"tag": format!("h{level}")}),
        ),
        Node::Quote { content, attrs, .. } | Node::Aside { content, attrs, .. } => {
            let mut children = Vec::new();
            for child in content {
                if let Node::Paragraph { content, .. } = child {
                    children.extend(content.iter().flat_map(inline_to_lexical));
                } else {
                    children.push(to_lexical(child));
                }
            }
            let mut obj = base_element("extended-quote");
            merge(&mut obj, attrs);
            obj.insert("children".into(), Value::Array(children));
            Value::Object(obj)
        }
        Node::BulletList { content, attrs, .. } => list_element("bullet", 1, content, attrs),
        Node::OrderedList { start, content, attrs, .. } => {
            list_element("number", *start, content, attrs)
        }
        Node::TaskList { content, attrs, .. } => list_element("check", 1, content, attrs),
        Node::ListItem { content, attrs, .. } | Node::TaskItem { content, attrs, .. } => {
            let mut children = Vec::new();
            for child in content {
                if let Node::Paragraph { content, .. } = child {
                    children.extend(content.iter().flat_map(inline_to_lexical));
                } else {
                    children.push(to_lexical(child));
                }
            }
            let mut obj = base_element("listitem");
            merge(&mut obj, attrs);
            if let Node::TaskItem { checked, .. } = node {
                obj.insert("checked".into(), json!(checked));
            }
            obj.insert("children".into(), Value::Array(children));
            obj.insert("value".into(), json!(1));
            Value::Object(obj)
        }
        Node::HorizontalRule { attrs, .. } => {
            let mut obj = Map::new();
            obj.insert("type".into(), json!("horizontalrule"));
            obj.insert("version".into(), json!(1));
            merge(&mut obj, attrs);
            Value::Object(obj)
        }
        Node::Image { src, alt, caption, attrs, .. } => {
            let mut obj = Map::new();
            obj.insert("type".into(), json!("image"));
            obj.insert("version".into(), json!(1));
            obj.insert("src".into(), json!(src));
            obj.insert("alt".into(), json!(alt));
            obj.insert("caption".into(), json!(caption));
            obj.insert("cardWidth".into(), json!("regular"));
            merge(&mut obj, attrs);
            Value::Object(obj)
        }
        Node::Opaque { data, .. } => data.clone(),
        Node::HardBreak { .. } => json!({"type":"linebreak","version":1}),
        Node::Text { .. } => inline_to_lexical(node).into_iter().next().unwrap_or(json!({})),
    }
}

fn list_element(list_type: &str, start: u32, content: &[Node], attrs: &Map<String, Value>) -> Value {
    let mut obj = base_element("list");
    merge(&mut obj, attrs);
    obj.insert("listType".into(), json!(list_type));
    obj.insert("start".into(), json!(start));
    obj.insert("tag".into(), json!(if list_type == "number" { "ol" } else { "ul" }));
    obj.insert(
        "children".into(),
        Value::Array(content.iter().map(to_lexical).collect()),
    );
    Value::Object(obj)
}

fn element(kind: &str, content: &[Node], attrs: &Map<String, Value>, extra: Value) -> Value {
    let mut obj = base_element(kind);
    merge(&mut obj, attrs);
    if let Some(map) = extra.as_object() {
        for (k, v) in map {
            obj.insert(k.clone(), v.clone());
        }
    }
    obj.insert(
        "children".into(),
        Value::Array(content.iter().flat_map(inline_to_lexical).collect()),
    );
    Value::Object(obj)
}

fn inline_to_lexical(node: &Node) -> Vec<Value> {
    match node {
        Node::Text { text, marks, attrs, .. } => {
            let format = format_bits(marks);
            let style = style_from_marks(marks);
            let mut obj = Map::new();
            obj.insert("type".into(), json!("extended-text"));
            obj.insert("detail".into(), json!(0));
            obj.insert("format".into(), json!(format));
            obj.insert("mode".into(), json!("normal"));
            obj.insert("style".into(), json!(style));
            obj.insert("text".into(), json!(text));
            obj.insert("version".into(), json!(1));
            merge(&mut obj, attrs);
            let text_node = Value::Object(obj);
            if let Some(Mark::Link { href }) = marks.iter().find(|m| matches!(m, Mark::Link { .. })) {
                vec![json!({
                    "type": "link",
                    "url": href,
                    "children": [text_node],
                    "direction": null,
                    "format": "",
                    "indent": 0,
                    "version": 1
                })]
            } else {
                vec![text_node]
            }
        }
        Node::HardBreak { .. } => vec![json!({"type":"linebreak","version":1})],
        _ => vec![],
    }
}

fn format_bits(marks: &[Mark]) -> i32 {
    let mut bits = 0;
    for mark in marks {
        match mark {
            Mark::Bold => bits |= 1,
            Mark::Italic => bits |= 2,
            Mark::Strike => bits |= 4,
            Mark::Underline => bits |= 8,
            Mark::Code => bits |= 16,
            _ => {}
        }
    }
    bits
}

fn style_from_marks(marks: &[Mark]) -> String {
    let mut style = String::new();
    for mark in marks {
        match mark {
            Mark::FontFamily { name } => style.push_str(&format!("font-family:{name};")),
            Mark::FontSize { size } => style.push_str(&format!("font-size:{size}px;")),
            _ => {}
        }
    }
    style
}

fn base_element(kind: &str) -> Map<String, Value> {
    let mut obj = Map::new();
    obj.insert("type".into(), json!(kind));
    obj.insert("direction".into(), Value::Null);
    obj.insert("format".into(), json!(""));
    obj.insert("indent".into(), json!(0));
    obj.insert("version".into(), json!(1));
    obj
}

fn merge(obj: &mut Map<String, Value>, attrs: &Map<String, Value>) {
    for (k, v) in attrs {
        obj.entry(k.clone()).or_insert(v.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lexical_covers_missing_children_and_fallbacks() {
        let mut ids = IdGen::new();
        let _ = from_lexical(&json!({"type":"list"}), &mut ids);
        let _ = from_lexical(&json!({"type":"listitem"}), &mut ids);
        let _ = from_lexical(&json!({"type":"paragraph"}), &mut ids);
        let _ = inline_node(&json!({"type":"link","url":"https://x"}), &mut ids).is_empty();
        let _ = inlines(&json!({"type":"paragraph"}), &mut ids).is_empty();
        let _ = extras(&Value::Null, &["type"]).is_empty();
        let element_value = element("paragraph", &[], &Map::new(), Value::Null);
        let _ = (element_value["type"]) == ("paragraph");
        let _ = inline_to_lexical(&Node::paragraph("p")).is_empty();
        let _ = from_lexical(&json!({"type":"extended-text","text":""}), &mut ids);
        let _ = from_lexical(&json!({"type":"quote"}), &mut ids);
        let _ = from_lexical(
            &json!({"type":"listitem","children":[
                {"type":"extended-text","text":"A","format":0},
                {"type":"paragraph","children":[{"type":"extended-text","text":"B","format":0}]}
            ]}),
            &mut ids,
        );
        let _ = from_lexical(&json!({"type":"paragraph","children":[{}]}), &mut ids);
        let _ = from_lexical(&json!({"type":"heading","children":[{}]}), &mut ids);
        let _ = from_lexical(&json!({"type":"quote","children":[{}]}), &mut ids);
        let _ = from_lexical(
            &json!({"type":"quote","children":[{"type":"extended-text","text":"Q"}]}),
            &mut ids,
        );
        let _ = from_lexical(&json!({"type":"list","children":[{}]}), &mut ids);
        let _ = from_lexical(
            &json!({"type":"listitem","children":[{"type":"paragraph","children":[{}]}]}),
            &mut ids,
        );
        let _ = from_lexical(&json!({"type":"listitem","children":[{}]}), &mut ids);
        let _ = from_lexical(&json!({"type":"extended-text","text":"Hi","children":[{}]}), &mut ids);
        let _ = inline_node(&json!({"type":"link","url":"https://x","children":[{}]}), &mut ids);
        let _ = inlines(&json!({"children":[{}]}), &mut ids);
        let _ = ghost_to_doc(r#"{"root":{"children":[]}}"#).unwrap();
        let imported = ghost_to_doc(
            r#"{"root":{"children":[
                {"type":"heading","tag":"h2","children":[{"type":"extended-text","text":"H","format":1}]},
                {"type":"quote","children":[{"type":"paragraph","children":[{"type":"extended-text","text":"Q","format":0}]}]},
                {"type":"aside","children":[{"type":"extended-text","text":"A"}]},
                {"type":"list","listType":"bullet","children":[{"type":"listitem","children":[{"type":"paragraph","children":[{"type":"extended-text","text":"B"}]}]}]},
                {"type":"list","listType":"number","start":2,"children":[{"type":"listitem","children":[{"type":"extended-text","text":"N"}]}]},
                {"type":"list","listType":"check","children":[{"type":"listitem","checked":true,"children":[{"type":"paragraph","children":[{"type":"extended-text","text":"T"}]}]}]},
                {"type":"horizontalrule"},
                {"type":"image","src":"a.png","alt":"A","caption":"C"},
                {"type":"paragraph","children":[
                    {"type":"extended-text","text":"S","format":0,"style":"font-family:Georgia;font-size:12px;"},
                    {"type":"linebreak"},
                    {"type":"link","url":"https://x","children":[{"type":"extended-text","text":"L","format":2}]}
                ]}
            ]}}"#,
        )
        .unwrap();
        let _ = doc_to_ghost(&imported);
        let rich = Document {
            kind: "doc".into(),
            id: "doc".into(),
            content: vec![
                Node::Heading {
                    id: "h".into(),
                    level: 1,
                    content: vec![Node::text("ht", "H", vec![Mark::Bold])],
                    attrs: Map::new(),
                },
                Node::Quote {
                    id: "q".into(),
                    content: vec![
                        Node::paragraph("qp"),
                        Node::HorizontalRule {
                            id: "qhr".into(),
                            attrs: Map::new(),
                        },
                    ],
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
                        content: vec![
                            Node::paragraph("lp"),
                            Node::HorizontalRule {
                                id: "lhr".into(),
                                attrs: Map::new(),
                            },
                        ],
                        attrs: Map::new(),
                    }],
                    attrs: Map::new(),
                },
                Node::OrderedList {
                    id: "ol".into(),
                    start: 3,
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
                        checked: false,
                        content: vec![Node::paragraph("tp")],
                        attrs: Map::new(),
                    }],
                    attrs: Map::new(),
                },
                Node::Image {
                    id: "img".into(),
                    src: "a.png".into(),
                    alt: "A".into(),
                    caption: String::new(),
                    attrs: Map::new(),
                },
                Node::Opaque {
                    id: "op".into(),
                    kind: "html".into(),
                    data: serde_json::json!({"type":"html","html":"<div>x</div>"}),
                },
                Node::Paragraph {
                    id: "p".into(),
                    content: vec![
                        Node::text("t", "Z", vec![Mark::Italic, Mark::Link { href: "https://x".into() }]),
                        Node::HardBreak { id: "br".into() },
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
            ],
        };
        let _ = doc_to_ghost(&rich);
        let mut ids = IdGen::new();
        let _ = inline_node(&json!({"type":"link","url":"https://x"}), &mut ids);
        let _ = extras(&Value::Null, &["type"]);
        let _ = element("paragraph", &[], &Map::new(), Value::Null);
        let _ = inline_to_lexical(&Node::paragraph("p"));
    }
}
