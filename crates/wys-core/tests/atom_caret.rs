use serde::Deserialize;
use wys_core::{Command, Node, Point, Selection, Session};

const FIXTURE: &str = include_str!("../../../fixtures/sessions/atoms.json");

#[derive(Deserialize)]
struct Fixture {
    atoms: Vec<AtomDoc>,
    slots: Slots,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct AtomDoc {
    kind: String,
    doc: serde_json::Value,
}

#[derive(Deserialize)]
struct Slots {
    #[serde(rename = "prev-end")]
    prev_end: Point,
    #[serde(rename = "atom-start")]
    atom_start: Point,
    #[serde(rename = "atom-end")]
    atom_end: Point,
    #[serde(rename = "next-start")]
    next_start: Point,
    #[serde(rename = "next-end")]
    next_end: Point,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    #[serde(default)]
    view: bool,
    from: String,
    steps: Vec<Step>,
    expect: Expect,
}

#[derive(Deserialize)]
struct Step {
    #[serde(rename = "do")]
    action: String,
    text: Option<String>,
}

#[derive(Deserialize)]
struct Expect {
    blocks: Vec<String>,
    #[serde(rename = "prevText")]
    prev_text: Option<String>,
    #[serde(rename = "nextText")]
    next_text: Option<String>,
    texts: Option<Vec<String>>,
    caret: Option<CaretExpect>,
    selection: Option<SelectionExpect>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CaretExpect {
    Slot(String),
    Point(Point),
    Text { text: String, offset: usize },
}

#[derive(Deserialize)]
struct SelectionExpect {
    anchor: String,
    head: String,
}

#[test]
fn atom_caret_contract_holds_for_every_atom() {
    let fixture: Fixture = serde_json::from_str(FIXTURE).expect("atoms fixture");
    for atom in &fixture.atoms {
        for case in fixture.cases.iter().filter(|case| !case.view) {
            run_case(atom, case, &fixture.slots);
        }
    }
}

fn run_case(atom: &AtomDoc, case: &Case, slots: &Slots) {
    let mut session = Session::from_json(&atom.doc.to_string()).expect("atom doc");
    let from = slot_point(slots, &case.from);
    session
        .apply(Command::SetSelection {
            selection: Selection {
                anchor: from.clone(),
                head: from,
            },
        })
        .unwrap_or_else(|err| panic!("{} {} set caret: {err}", atom.kind, case.id));

    for step in &case.steps {
        apply_step(&mut session, step, atom, case);
    }

    let kinds = block_kinds(&session.doc.content);
    assert_eq!(
        kinds, case.expect.blocks,
        "{} {} blocks",
        atom.kind, case.id
    );
    if let Some(prev) = &case.expect.prev_text {
        assert_eq!(
            paragraph_text(&session.doc.content, "prev"),
            *prev,
            "{} {} prev text",
            atom.kind,
            case.id
        );
    }
    if let Some(next) = &case.expect.next_text {
        assert_eq!(
            paragraph_text(&session.doc.content, "next"),
            *next,
            "{} {} next text",
            atom.kind,
            case.id
        );
    }
    if let Some(texts) = &case.expect.texts {
        assert_eq!(
            paragraph_texts(&session.doc.content),
            *texts,
            "{} {} texts",
            atom.kind,
            case.id
        );
    }
    if let Some(selection) = &case.expect.selection {
        assert_eq!(
            locate(&session, &session.selection.anchor),
            slot_point(slots, &selection.anchor),
            "{} {} anchor",
            atom.kind,
            case.id
        );
        assert_eq!(
            locate(&session, &session.selection.head),
            slot_point(slots, &selection.head),
            "{} {} head",
            atom.kind,
            case.id
        );
    } else if let Some(caret) = &case.expect.caret {
        assert_eq!(
            locate(&session, &session.selection.head),
            resolve_caret(&session, slots, caret),
            "{} {} caret {:?}",
            atom.kind,
            case.id,
            session.selection.head
        );
    }
}

fn apply_step(session: &mut Session, step: &Step, atom: &AtomDoc, case: &Case) {
    let result = match step.action.as_str() {
        "type" => session.apply(Command::InsertText {
            text: step.text.clone().unwrap_or_default(),
        }),
        "enter" => session.apply(Command::Split),
        "backspace" => session.apply(Command::DeleteBackward),
        "delete" => session.apply(Command::DeleteForward),
        other => panic!("unknown step {other}"),
    };
    result.unwrap_or_else(|err| panic!("{} {} {}: {err}", atom.kind, case.id, step.action));
}

fn slot_point(slots: &Slots, name: &str) -> Point {
    match name {
        "prev-end" => slots.prev_end.clone(),
        "atom-start" => slots.atom_start.clone(),
        "atom-end" => slots.atom_end.clone(),
        "next-start" => slots.next_start.clone(),
        "next-end" => slots.next_end.clone(),
        other => panic!("unknown slot {other}"),
    }
}

fn resolve_caret(session: &Session, slots: &Slots, caret: &CaretExpect) -> Point {
    match caret {
        CaretExpect::Slot(name) => slot_point(slots, name),
        CaretExpect::Point(point) => point.clone(),
        CaretExpect::Text { text, offset } => {
            let id = session
                .doc
                .content
                .iter()
                .find(|node| node.is_textblock() && node.plain_text() == *text)
                .map(|node| node.id().to_string())
                .unwrap_or_else(|| panic!("missing paragraph {text:?}"));
            Point {
                id,
                offset: *offset,
            }
        }
    }
}

fn locate(session: &Session, point: &Point) -> Point {
    for node in &session.doc.content {
        if node.id() == point.id {
            return Point {
                id: node.id().to_string(),
                offset: point.offset,
            };
        }
        if node.is_textblock() {
            if node.content().iter().any(|child| child.id() == point.id) {
                return Point {
                    id: node.id().to_string(),
                    offset: textblock_offset(node, point),
                };
            }
        }
    }
    point.clone()
}

fn textblock_offset(block: &Node, point: &Point) -> usize {
    if block.id() == point.id {
        return point.offset;
    }
    let mut offset = 0;
    for child in block.content() {
        if child.id() == point.id {
            return offset + point.offset;
        }
        offset += child.caret_len();
    }
    offset
}

fn block_kinds(nodes: &[Node]) -> Vec<String> {
    nodes
        .iter()
        .map(|node| match node {
            Node::Paragraph { .. } => "paragraph".into(),
            Node::Image { .. } | Node::HorizontalRule { .. } | Node::Opaque { .. } => "atom".into(),
            other => other.id().to_string(),
        })
        .collect()
}

fn paragraph_text(nodes: &[Node], id: &str) -> String {
    nodes
        .iter()
        .find(|node| node.id() == id)
        .map(Node::plain_text)
        .unwrap_or_default()
}

fn paragraph_texts(nodes: &[Node]) -> Vec<String> {
    nodes
        .iter()
        .filter(|node| node.is_textblock())
        .map(Node::plain_text)
        .collect()
}
