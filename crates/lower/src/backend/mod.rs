//! Decisions the code generators share, taken on lowered trees before each emits its code.

pub mod catch;
pub mod concat;
pub mod equality;
pub mod forwarders;
pub mod primitives;

pub use crate::phases::literals::is_wildcard;
