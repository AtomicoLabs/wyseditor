use proptest::prelude::*;
use wys_core::{validate, Command, Session};

proptest! {
    #[test]
    fn random_typing_keeps_schema(text in "[a-zA-Z0-9 ]{0,40}") {
        let mut session = Session::empty();
        session.apply(Command::InsertText { text }).unwrap();
        validate(&session.doc).unwrap();
        let before = session.doc.clone();
        session.apply(Command::Undo).unwrap();
        session.apply(Command::Redo).unwrap();
        prop_assert_eq!(session.doc, before);
    }

    #[test]
    fn undo_after_split_restores(text in "[a-z]{1,12}") {
        let mut session = Session::empty();
        session.apply(Command::InsertText { text: text.clone() }).unwrap();
        let before = session.state();
        session.apply(Command::Split).unwrap();
        session.apply(Command::Undo).unwrap();
        prop_assert_eq!(session.doc, before.doc);
        prop_assert_eq!(session.selection, before.selection);
    }
}
