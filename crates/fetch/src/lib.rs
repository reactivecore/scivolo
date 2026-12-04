//! Resolves Maven dependencies and downloads their files, as `coursier fetch` does.

pub mod pom;
pub mod repository;
pub mod resolve;
pub mod version;
