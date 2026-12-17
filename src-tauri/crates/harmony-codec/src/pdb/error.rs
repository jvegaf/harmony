//! PDB-specific error types
//!
//! PDB shares the crate-wide `CodecError`; the alias keeps the historical
//! `pdb::error::PdbError` path resolving for callers.

#![allow(dead_code)]

pub use crate::error::{CodecError as PdbError, Result};
