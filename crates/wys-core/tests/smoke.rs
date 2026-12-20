use wys_core::{Command, Session};

#[test]
fn type_hello() {
    let mut session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "Hello".into(),
        })
        .unwrap();
    assert_eq!(session.doc.content[0].plain_text(), "Hello");
}

#[test]
fn split_and_undo() {
    let mut session = Session::empty();
    session
        .apply(Command::InsertText {
            text: "Hello".into(),
        })
        .unwrap();
    session.apply(Command::Split).unwrap();
    assert_eq!(session.doc.content.len(), 2);
    session.apply(Command::Undo).unwrap();
    assert_eq!(session.doc.content[0].plain_text(), "Hello");
    assert_eq!(session.doc.content.len(), 1);
}
