//! Smart command parser with fuzzy matching and aliases.

pub mod autocomplete;
pub mod parser;

pub use parser::{execute_hint, Command, CommandParser, ParseResult};
