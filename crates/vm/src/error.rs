use crate::Vm;
use crate::throwable::Thrown;
use crate::world::LoadError;
use std::fmt;

#[derive(Debug)]
pub enum VmError {
    Load(LoadError),
    /// A feature the VM does not support; made by `Vm::gap`, which records it.
    Gap(Gap),
    /// A definition or address the program uses that the VM cannot link.
    Link(Link),
    /// A state a consistent runtime library, snapshot and VM never reach.
    Internal(Internal),
    /// A resource the operating system refused, e.g. a thread, a memory map or a signal handler.
    Host(String),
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

/// A feature of Scala Native programs the VM does not support.
#[derive(Debug)]
pub enum Gap {
    /// A type test or cast against a type other than a class.
    NonClassTypeTest,
    /// A boxing op into a type other than a class.
    NonClassBox,
    /// A boxing op into this class, which has no boxing helper.
    Box(String),
    /// An operand of this kind.
    Value(String),
    StructConstant,
    /// An element pointer into this type.
    Elem(String),
    /// An `extract` from this type.
    Extract(String),
    /// An op the lowering replaces before the VM runs it.
    LoweredOp,
    /// A method whose type is not a function type.
    MethodWithoutFunctionType,
    /// A link-time condition on a value of this kind.
    LinktimeValue(String),
    /// A link-time condition with this comparison.
    LinktimeComparison(String),
    /// Starting a thread in portable mode.
    Threads,
    /// A C call in portable mode.
    PortableCCall,
    /// A function pointer C cannot call passed to C.
    FunctionToC,
    /// A variadic C call with this signature.
    Variadic(String),
    /// A gap met by a blocking C call on a helper thread.
    BlockingCall(Box<Gap>),
}

/// A definition or address the program uses that the VM cannot link.
#[derive(Debug)]
pub enum Link {
    /// A native method or C function of this name with no implementation; a JVM's
    /// `UnsatisfiedLinkError`.
    Native(String),
    /// A call of a C function pointer whose function type the VM cannot call.
    CFunctionPointer(usize),
    /// A call through a raw pointer that is no function.
    RawPointer(usize),
    /// A C variable of this name the process does not have.
    ExternVariable(String),
    /// A name used as a class that names no class.
    NotAClass(String),
    NoField(String),
    NoMethod(String),
    /// A link-time property of this name that Scala Native does not define.
    Property(String),
}

/// A state a consistent runtime library, snapshot and VM never reach.
#[derive(Debug)]
pub enum Internal {
    /// An `unreachable` terminator was executed.
    Unreachable,
    /// This runtime helper, which always throws, returned.
    Returned(String),
    OverflowWhileThrowing,
    /// A snapshot that cannot be restored, for this reason.
    Snapshot(String),
    NoMainThread,
    /// A Rust panic with this message ended a thread.
    ThreadPanic(String),
    /// This field of `java.lang.Class` is not at the offset the collector reads it from.
    ClassField(String),
    LineageNotLast,
    /// The referent of this reference class does not follow the object header.
    Referent(String),
}

impl VmError {
    /// Describes the unsupported feature, link error, internal state or refused resource, without
    /// the `unsupported: ` prefix; none for another error.
    pub fn unsupported(&self) -> Option<String> {
        match self {
            VmError::Gap(g) => Some(g.to_string()),
            VmError::Link(l) => Some(l.to_string()),
            VmError::Internal(i) => Some(i.to_string()),
            VmError::Host(what) => Some(what.clone()),
            _ => None,
        }
    }
}

impl Vm {
    /// Makes the error for unsupported feature `gap` and records it for the running macro
    /// expansion.
    pub fn gap(&mut self, gap: Gap) -> VmError {
        self.note_unsupported(&gap.to_string());
        VmError::Gap(gap)
    }
}

impl From<LoadError> for VmError {
    fn from(e: LoadError) -> Self {
        VmError::Load(e)
    }
}

impl fmt::Display for VmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(what) = self.unsupported() {
            return write!(f, "unsupported: {what}");
        }
        match self {
            VmError::Load(e) => write!(f, "{e}"),
            VmError::Uncaught(exc) => write!(f, "uncaught exception: {exc}"),
            VmError::Initializer(_) => write!(f, "exception in a static initializer"),
            VmError::Deadlock => write!(f, "deadlock: every thread waits forever"),
            VmError::Cancelled => write!(f, "a macro expansion given up in an implicit search"),
            VmError::Exit(code) => write!(f, "exit({code})"),
            VmError::Gap(_) | VmError::Link(_) | VmError::Internal(_) | VmError::Host(_) => Ok(()),
        }
    }
}

impl fmt::Display for Gap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Gap::NonClassTypeTest => write!(f, "type test against a non-class type"),
            Gap::NonClassBox => write!(f, "box into a non-class type"),
            Gap::Box(class) => write!(f, "box {class}"),
            Gap::Value(kind) => write!(f, "value {kind}"),
            Gap::StructConstant => write!(f, "struct constant"),
            Gap::Elem(ty) => write!(f, "elem into {ty}"),
            Gap::Extract(ty) => write!(f, "extract from {ty}"),
            Gap::LoweredOp => write!(f, "op the lowering handles"),
            Gap::MethodWithoutFunctionType => write!(f, "method without a function type"),
            Gap::LinktimeValue(kind) => write!(f, "link-time value {kind}"),
            Gap::LinktimeComparison(comp) => write!(f, "link-time comparison {comp}"),
            Gap::Threads => write!(f, "threads are not supported here"),
            Gap::PortableCCall => write!(f, "C calls in portable mode"),
            Gap::FunctionToC => {
                write!(f, "passing a function C cannot call (floating-point signature or no free slot) to C")
            }
            Gap::Variadic(sig) => write!(f, "variadic call of {sig}"),
            Gap::BlockingCall(gap) => write!(f, "blocking C call: unsupported: {gap}"),
        }
    }
}

impl fmt::Display for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Link::Native(name) => write!(f, "native {name}"),
            Link::CFunctionPointer(addr) => write!(f, "call of C function pointer {addr:#x}"),
            Link::RawPointer(addr) => write!(f, "call through raw pointer {addr:#x}"),
            Link::ExternVariable(name) => write!(f, "extern variable {name}"),
            Link::NotAClass(name) => write!(f, "{name} is not a class"),
            Link::NoField(name) => write!(f, "no field {name}"),
            Link::NoMethod(what) => write!(f, "no method {what}"),
            Link::Property(name) => write!(f, "link-time property {name}"),
        }
    }
}

impl fmt::Display for Internal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Internal::Unreachable => write!(f, "reached unreachable"),
            Internal::Returned(helper) => write!(f, "{helper} returned"),
            Internal::OverflowWhileThrowing => write!(f, "stack overflow while throwing StackOverflowError"),
            Internal::Snapshot(why) => write!(f, "snapshot: {why}"),
            Internal::NoMainThread => write!(f, "the snapshot has no main thread"),
            Internal::ThreadPanic(what) => write!(f, "panic in a thread: {what}"),
            Internal::ClassField(sig) => write!(f, "java.lang.Class::{sig} is not where Immix reads it"),
            Internal::LineageNotLast => write!(f, "java.lang.Class::lineage is not its last field"),
            Internal::Referent(class) => write!(f, "the referent of {class} does not follow the header"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsupported_errors_print_with_one_prefix() {
        let pointer = VmError::Link(Link::CFunctionPointer(0x10));
        assert_eq!(pointer.to_string(), "unsupported: call of C function pointer 0x10");
        let blocking = VmError::Gap(Gap::BlockingCall(Box::new(Gap::PortableCCall)));
        assert_eq!(
            blocking.to_string(),
            "unsupported: blocking C call: unsupported: C calls in portable mode"
        );
        assert_eq!(VmError::Deadlock.unsupported(), None);
    }
}
