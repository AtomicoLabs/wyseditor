mod commands;
mod grapheme;
mod ids;
mod input;
mod model;
mod normalize;
mod plugin;
mod schema;
mod session;

pub use commands::Command;
pub use grapheme::{grapheme_count, grapheme_slice, split_graphemes};
pub use ids::IdGen;
pub use model::{
    parse_document_value, parse_node_value, BlockKind, Document, Mark, Node, Point, Selection,
    SessionState,
};
pub use schema::{selection_inside, validate, SchemaError};
pub use plugin::{builtin_plugins, ImagePlugin, Plugin, TaskListPlugin};
pub use session::Session;

pub fn empty_document() -> Document {
    Document::empty()
}
