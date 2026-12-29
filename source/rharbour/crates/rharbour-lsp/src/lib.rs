//! The rHarbour language server for editors that speak the Language Server
//! Protocol (<https://microsoft.github.io/language-server-protocol/>), such
//! as VS Code.
//!
//! The editor starts `rharbour lsp` and talks to its standard input and
//! output ([`server`]). Messages of the compiler come from the compiler
//! itself ([`check`]); names, completion and the like from outlines of the
//! sources ([`scan`]), which work also while a text has errors.

pub mod check;
pub mod complete;
pub mod features;
pub mod functions;
pub mod query;
pub mod scan;
pub mod server;
pub mod text;
pub mod workspace;
