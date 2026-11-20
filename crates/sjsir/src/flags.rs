// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Trees.scala
//   ir/shared/src/main/scala/org/scalajs/ir/ClassKind.scala

use crate::Error;

/// Names the kind of a class definition.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ClassKind {
    Class = 1,
    ModuleClass,
    Interface,
    AbstractJsType,
    HijackedClass,
    JsClass,
    JsModuleClass,
    NativeJsClass,
    NativeJsModuleClass,
}

impl ClassKind {
    const ALL: [ClassKind; 9] = [
        ClassKind::Class,
        ClassKind::ModuleClass,
        ClassKind::Interface,
        ClassKind::AbstractJsType,
        ClassKind::HijackedClass,
        ClassKind::JsClass,
        ClassKind::JsModuleClass,
        ClassKind::NativeJsClass,
        ClassKind::NativeJsModuleClass,
    ];

    /// Returns the kind of a serialized kind byte.
    pub fn from_byte(b: u8) -> Result<Self, Error> {
        let i = usize::from(b).checked_sub(1);
        i.and_then(|i| Self::ALL.get(i).copied())
            .ok_or_else(|| Error::invalid(format!("unknown class kind {b}")))
    }
}

/// Names the namespace of a member: static or not, private or not, constructor.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum MemberNamespace {
    Public = 0,
    PublicStatic = 1,
    Private = 2,
    PrivateStatic = 3,
    Constructor = 4,
    StaticConstructor = 5,
}

/// Mask of the namespace ordinal in [`MemberFlags`].
const NAMESPACE_MASK: i32 = 7;
/// Bit of a mutable field in [`MemberFlags`].
const MUTABLE_BIT: i32 = 1 << 3;

/// Holds the flags of a member: its namespace and whether a field is mutable.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct MemberFlags(pub i32);

impl MemberFlags {
    /// Returns the namespace, or `None` for an ordinal outside the six namespaces.
    pub fn namespace(self) -> Option<MemberNamespace> {
        use MemberNamespace::*;
        [Public, PublicStatic, Private, PrivateStatic, Constructor, StaticConstructor]
            .get((self.0 & NAMESPACE_MASK) as usize)
            .copied()
    }

    /// Tells whether the member is a mutable field.
    pub fn is_mutable(self) -> bool {
        self.0 & MUTABLE_BIT != 0
    }

    /// Returns the flags with the namespace replaced.
    pub fn with_namespace(self, namespace: MemberNamespace) -> Self {
        MemberFlags((self.0 & !NAMESPACE_MASK) | namespace as i32)
    }

    /// Returns the flags with the mutable bit set or cleared.
    pub fn with_mutable(self, mutable: bool) -> Self {
        MemberFlags(if mutable { self.0 | MUTABLE_BIT } else { self.0 & !MUTABLE_BIT })
    }
}

/// Bits of [`ApplyFlags`].
const APPLY_PRIVATE: i32 = 1;
const APPLY_CONSTRUCTOR: i32 = 1 << 1;
const APPLY_INLINE: i32 = 1 << 2;
const APPLY_NOINLINE: i32 = 1 << 3;

/// Holds the flags of a method call: private, constructor, inline, noinline.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct ApplyFlags(pub i32);

impl ApplyFlags {
    /// Tells whether the call is a private method call.
    pub fn is_private(self) -> bool {
        self.0 & APPLY_PRIVATE != 0
    }

    /// Tells whether the call is a constructor call.
    pub fn is_constructor(self) -> bool {
        self.0 & APPLY_CONSTRUCTOR != 0
    }

    /// Marks the call private, which clears the constructor flag.
    pub fn with_private(self) -> Self {
        ApplyFlags((self.0 & !APPLY_CONSTRUCTOR) | APPLY_PRIVATE)
    }

    /// Marks the call a constructor call, which clears the private flag.
    pub fn with_constructor(self) -> Self {
        ApplyFlags((self.0 & !APPLY_PRIVATE) | APPLY_CONSTRUCTOR)
    }

    /// Marks the call to be inlined.
    pub fn with_inline(self) -> Self {
        ApplyFlags(self.0 | APPLY_INLINE)
    }

    /// Marks the call not to be inlined.
    pub fn with_noinline(self) -> Self {
        ApplyFlags(self.0 | APPLY_NOINLINE)
    }
}

/// Bits of [`ClosureFlags`].
const CLOSURE_ARROW: u8 = 1;
const CLOSURE_TYPED: u8 = 1 << 1;
const CLOSURE_ASYNC: u8 = 1 << 2;

/// Holds the flags of a closure: arrow function, typed closure, async.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct ClosureFlags(pub u8);

impl ClosureFlags {
    /// The flags of a JS `function` closure.
    pub const FUNCTION: ClosureFlags = ClosureFlags(0);
    /// The flags of a JS arrow (`=>`) closure.
    pub const ARROW: ClosureFlags = ClosureFlags(CLOSURE_ARROW);
    /// The flags of a typed closure.
    pub const TYPED: ClosureFlags = ClosureFlags(CLOSURE_ARROW | CLOSURE_TYPED);

    /// Tells whether the closure is an arrow function.
    pub fn arrow(self) -> bool {
        self.0 & CLOSURE_ARROW != 0
    }

    /// Tells whether the closure is typed.
    pub fn typed(self) -> bool {
        self.0 & CLOSURE_TYPED != 0
    }

    /// Tells whether the closure is async.
    pub fn is_async(self) -> bool {
        self.0 & CLOSURE_ASYNC != 0
    }

    /// Returns the flags with the async bit set.
    pub fn with_async(self) -> Self {
        ClosureFlags(self.0 | CLOSURE_ASYNC)
    }
}

/// Bits of [`OptimizerHints`].
const HINT_INLINE: i32 = 1;
const HINT_NOINLINE: i32 = 1 << 1;

/// Holds the optimizer hints of a class or method: `@inline`, `@noinline`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct OptimizerHints(pub i32);

impl OptimizerHints {
    /// Tells whether `@inline` is set.
    pub fn inline(self) -> bool {
        self.0 & HINT_INLINE != 0
    }

    /// Tells whether `@noinline` is set.
    pub fn noinline(self) -> bool {
        self.0 & HINT_NOINLINE != 0
    }

    /// Returns the hints with `@inline` set.
    pub fn with_inline(self) -> Self {
        OptimizerHints(self.0 | HINT_INLINE)
    }

    /// Returns the hints with `@noinline` set.
    pub fn with_noinline(self) -> Self {
        OptimizerHints(self.0 | HINT_NOINLINE)
    }
}
