use std::fmt;
use std::sync::Arc;

/// Holds a Java string as UTF-16 code units, which may include lone surrogates.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct Utf16String(Arc<[u16]>);

impl Utf16String {
    /// Wraps UTF-16 code units.
    pub fn from_units(units: impl Into<Arc<[u16]>>) -> Self {
        Utf16String(units.into())
    }

    /// Returns the UTF-16 code units.
    pub fn units(&self) -> &[u16] {
        &self.0
    }

    /// Converts to a Rust string, replacing lone surrogates with U+FFFD.
    pub fn to_string_lossy(&self) -> String {
        String::from_utf16_lossy(&self.0)
    }

    /// Converts to a Rust string, or `None` if it holds a lone surrogate.
    pub fn to_string_checked(&self) -> Option<String> {
        String::from_utf16(&self.0).ok()
    }
}

impl From<&str> for Utf16String {
    fn from(s: &str) -> Self {
        Utf16String(s.encode_utf16().collect())
    }
}

impl fmt::Debug for Utf16String {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.to_string_lossy(), f)
    }
}
