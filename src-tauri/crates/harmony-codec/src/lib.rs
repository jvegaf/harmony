//! Pure binary-format code: Rekordbox PDB/ANLZ files and Traktor NML documents.
//!
//! This crate depends only on the domain types and small encoding/XML helpers;
//! it never reaches back into the application crate.

mod error;

pub use error::{CodecError, Result};

pub mod anlz;
pub mod pdb;
pub mod traktor;
