//! Pure Traktor `collection.nml` parsing and key resolution.
//!
//! Turning the typed document into an import plan is application work and
//! stays in `services::traktor::mapper`.

pub mod key;
pub mod model;
pub mod parser;

pub use crate::error::Result;
