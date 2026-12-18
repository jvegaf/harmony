//! ANLZ-specific error types
//!
//! ANLZ shares the crate-wide `CodecError`; the alias keeps the historical
//! `anlz::error::AnlzError` path resolving for callers.

#![allow(dead_code)]

pub use crate::error::{CodecError as AnlzError, Result};
