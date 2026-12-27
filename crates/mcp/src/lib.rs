//! `argos-mcp`: a Model Context Protocol server over stdio. It is a thin layer over `argos-ops`,
//! which the command line uses too. See `docs/spec/mcp.md`.

// Only its Cargo features matter, see crates/features.
use argos_features as _;

pub mod analysis_tools;
pub mod b64;
pub mod bridge;
pub mod exec;
pub mod files;
pub mod link;
pub mod prompts;
pub mod proxy;
pub mod resources;
pub mod roots;
pub mod schemas;
pub mod server;
pub mod stdio;
pub mod tools;

pub use server::Server;
