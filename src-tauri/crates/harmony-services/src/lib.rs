//! Service layer extracted from the app crate.
//!
//! It depends only on the lower workspace crates (domain, ports, error, db) and
//! external libraries; it never depends on the `harmony` application crate.

// Historical names, kept so moved modules and their callers resolve unchanged.
pub use harmony_db as db;
pub use harmony_domain as models;
pub use harmony_error as error;

pub mod services;
