//! Read-only Traktor `collection.nml` import support (S3: parser + dry-run report).
//!
//! This module is deliberately hermetic: it only turns an NML document into a
//! typed model plus an [`mapper::ImportPlan`] describing what an import *would*
//! do. It performs no database access, no filesystem writes, no Tauri calls and
//! no `async` work (AGENTS.md §5.7).
#![allow(dead_code)] // S4 (the real importer) consumes this surface; S3 ships parser + report only.

// The pure NML parser, typed model and key resolution live in `harmony-codec`;
// re-export them so existing `services::traktor::{parser, model, key}` paths work.
pub use harmony_codec::traktor::{key, model, parser};

pub mod mapper;
pub mod path;

#[cfg(test)]
mod tests;
