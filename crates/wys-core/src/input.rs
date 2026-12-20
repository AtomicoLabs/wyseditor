use crate::model::{BlockKind, Mark};

pub enum InputRule {
    Block(BlockKind, usize),
    Inline { open: &'static str, close: &'static str, mark: Mark },
    Link { start: usize, end: usize, label: String, href: String },
    Rule,
}

pub fn match_block_rule(text: &str) -> Option<(BlockKind, usize)> {
    if let Some(rest) = text.strip_prefix("###### ") {
        let _ = rest;
        return Some((BlockKind::Heading(6), 7));
    }
    if text.starts_with("##### ") {
        return Some((BlockKind::Heading(5), 6));
    }
    if text.starts_with("#### ") {
        return Some((BlockKind::Heading(4), 5));
    }
    if text.starts_with("### ") {
        return Some((BlockKind::Heading(3), 4));
    }
    if text.starts_with("## ") {
        return Some((BlockKind::Heading(2), 3));
    }
    if text.starts_with("# ") {
        return Some((BlockKind::Heading(1), 2));
    }
    if text.starts_with(">> ") {
        return Some((BlockKind::Aside, 3));
    }
    if text.starts_with("> ") {
        return Some((BlockKind::Quote, 2));
    }
    if text.starts_with("- ") || text.starts_with("* ") {
        return Some((BlockKind::BulletList, 2));
    }
    if let Some(dot) = text.find(". ") {
        if dot > 0 && text[..dot].chars().all(|c| c.is_ascii_digit()) {
            return Some((BlockKind::OrderedList, dot + 2));
        }
    }
    if text.starts_with("[ ] ") || text.starts_with("[x] ") || text.starts_with("[X] ") {
        return Some((BlockKind::TaskList, 4));
    }
    None
}

pub fn match_rule_line(text: &str) -> bool {
    matches!(text, "---" | "***" | "___")
}

pub fn match_inline_close(text: &str) -> Option<(&'static str, Mark, usize, usize)> {
    let pairs: &[(&str, Mark)] = &[
        ("**", Mark::Bold),
        ("~~", Mark::Strike),
        ("`", Mark::Code),
        ("*", Mark::Italic),
    ];
    for (delim, mark) in pairs {
        if let Some(end) = text.rfind(delim) {
            if end + delim.len() != text.len() {
                continue;
            }
            let before = &text[..end];
            if let Some(start) = before.rfind(delim) {
                if *delim == "*" {
                    let before_open = start.checked_sub(1).and_then(|i| before.as_bytes().get(i)).copied();
                    let after_close = text.as_bytes().get(end + 1).copied();
                    if before_open == Some(b'*') || after_close == Some(b'*') || before[..start].ends_with('*') {
                        continue;
                    }
                    if start > 0 && before.as_bytes()[start - 1] == b'*' {
                        continue;
                    }
                }
                let inner = &before[start + delim.len()..];
                if !inner.is_empty() && !inner.contains(*delim) {
                    return Some((*delim, mark.clone(), start, text.len()));
                }
            }
        }
    }
    None
}

pub fn match_link(text: &str) -> Option<(usize, usize, String, String)> {
    let close = text.rfind(')')?;
    if close + 1 != text.len() {
        return None;
    }
    let mid = text[..close].rfind("](")?;
    let open = text[..mid].rfind('[')?;
    let label = &text[open + 1..mid];
    let href = &text[mid + 2..close];
    if label.is_empty() || href.is_empty() {
        return None;
    }
    Some((open, text.len(), label.to_string(), href.to_string()))
}
