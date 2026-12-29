//! Parser producing the abstract syntax tree.

pub mod ast;
mod parser;

pub use parser::{parse, parse_macro, parse_macro_list};
