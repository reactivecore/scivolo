use crate::throwable::Thrown;
use crate::world::LoadError;
use std::fmt;

#[derive(Debug)]
pub enum VmError {
    Load(LoadError),
    Unsupported(String),
    Uncaught(Box<Thrown>),
    /// A static initializer threw this exception object.
    Initializer(usize),
    /// Every thread waits without a deadline: the run ends without `catch` or `finally`.
    Deadlock,
    /// A macro expansion parked in an implicit search is given up: its run ends without `catch`
    /// or `finally`.
    Cancelled,
    Exit(i32),
}

impl From<LoadError> for VmError {
    fn from(e: LoadError) -> Self {
        VmError::Load(e)
    }
}

impl fmt::Display for VmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VmError::Load(e) => write!(f, "{e}"),
            VmError::Unsupported(what) => write!(f, "unsupported: {what}"),
            VmError::Uncaught(exc) => write!(f, "uncaught exception: {exc}"),
            VmError::Initializer(_) => write!(f, "exception in a static initializer"),
            VmError::Deadlock => write!(f, "deadlock: every thread waits forever"),
            VmError::Cancelled => write!(f, "a macro expansion given up in an implicit search"),
            VmError::Exit(code) => write!(f, "exit({code})"),
        }
    }
}
