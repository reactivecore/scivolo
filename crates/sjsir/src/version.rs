// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Version.scala

/// Length of a SHA-1 digest, the hash version of a member.
pub const HASH_LEN: usize = 20;

/// The version of a member definition, which the linker compares to skip unchanged members.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Version {
    #[default]
    Unversioned,
    /// The SHA-1 digest the hasher computes over the member.
    Hash([u8; HASH_LEN]),
}

impl Version {
    /// Tells whether the version is a hash.
    pub fn is_hash(&self) -> bool {
        matches!(self, Version::Hash(_))
    }
}
