use crate::model::Node;

pub trait Plugin: Send + Sync {
    fn id(&self) -> &'static str;
    fn node_types(&self) -> &'static [&'static str];
    fn markdown(&self, node: &Node) -> Option<String>;
    fn html(&self, node: &Node) -> Option<String>;
}

pub struct TaskListPlugin;
pub struct ImagePlugin;

impl Plugin for TaskListPlugin {
    fn id(&self) -> &'static str {
        "taskList"
    }
    fn node_types(&self) -> &'static [&'static str] {
        &["taskList", "taskItem"]
    }
    fn markdown(&self, node: &Node) -> Option<String> {
        match node {
            Node::TaskList { content, .. } => {
                let mut out = String::new();
                for item in content {
                    if let Node::TaskItem { checked, content, .. } = item {
                        let mark = if *checked { "[x]" } else { "[ ]" };
                        out.push_str(&format!("- {mark} {}\n", content.iter().map(Node::plain_text).collect::<String>()));
                    }
                }
                Some(out)
            }
            _ => None,
        }
    }
    fn html(&self, node: &Node) -> Option<String> {
        match node {
            Node::TaskList { content, .. } => {
                let mut out = String::from("<ul>");
                for item in content {
                    if let Node::TaskItem { checked, content, .. } = item {
                        let mark = if *checked { "[x] " } else { "[ ] " };
                        out.push_str("<li>");
                        out.push_str(mark);
                        out.push_str(&content.iter().map(Node::plain_text).collect::<String>());
                        out.push_str("</li>");
                    }
                }
                out.push_str("</ul>");
                Some(out)
            }
            _ => None,
        }
    }
}

impl Plugin for ImagePlugin {
    fn id(&self) -> &'static str {
        "image"
    }
    fn node_types(&self) -> &'static [&'static str] {
        &["image"]
    }
    fn markdown(&self, node: &Node) -> Option<String> {
        match node {
            Node::Image { src, alt, caption, .. } => {
                let mut out = format!("![{alt}]({src})");
                if !caption.is_empty() {
                    out.push('\n');
                    out.push_str(caption);
                }
                Some(out)
            }
            _ => None,
        }
    }
    fn html(&self, node: &Node) -> Option<String> {
        match node {
            Node::Image { src, alt, .. } => Some(format!("<img src=\"{src}\" alt=\"{alt}\">")),
            _ => None,
        }
    }
}

pub fn builtin_plugins() -> Vec<Box<dyn Plugin>> {
    vec![Box::new(TaskListPlugin), Box::new(ImagePlugin)]
}
