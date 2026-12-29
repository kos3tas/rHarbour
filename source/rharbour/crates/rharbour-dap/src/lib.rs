//! The rHarbour debugger for editors that speak the Debug Adapter Protocol
//! (<https://microsoft.github.io/debug-adapter-protocol/>), such as the
//! one of VS Code.
//!
//! The editor starts `rharbour dap` and talks to its standard input and
//! output ([`adapter`]). The debugged program is another process, so that it
//! can have a terminal of its own: `rharbour run … --debug-connect` compiles
//! the program with debug information, connects back to the adapter over a
//! local socket and answers the editor's requests itself ([`session`]).

pub mod adapter;
pub mod json;
pub mod protocol;
pub mod session;
