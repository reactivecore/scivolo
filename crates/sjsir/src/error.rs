use std::fmt;

/// Describes why a name, a file or a tree is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The input does not start with the Scala.js IR magic number.
    NotScalaJsIr,
    /// The file has another IR version than the one this crate reads.
    UnsupportedVersion(String),
    /// The input ends inside a value.
    Truncated,
    /// The input or a tree is malformed; the text says where.
    Invalid(String),
    /// A string needs more than 65535 bytes in modified UTF-8.
    StringTooLong,
}

impl Error {
    /// Creates an [`Error::Invalid`] from a message.
    pub fn invalid(msg: impl Into<String>) -> Self {
        Error::Invalid(msg.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotScalaJsIr => f.write_str("not a Scala.js IR file"),
            Error::UnsupportedVersion(v) => {
                write!(f, "Scala.js IR version {v} is not supported; only {} is", crate::IR_VERSION)
            }
            Error::Truncated => f.write_str("unexpected end of Scala.js IR file"),
            Error::Invalid(msg) => write!(f, "invalid Scala.js IR: {msg}"),
            Error::StringTooLong => f.write_str("string longer than 65535 bytes in modified UTF-8"),
        }
    }
}

impl std::error::Error for Error {}
