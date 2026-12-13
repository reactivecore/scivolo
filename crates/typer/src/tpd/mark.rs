/// A mark on a tree (dotty's attachment of a `Unit` value).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    /// The `map` call a `for` ends in, returning its generator's pattern or `()` (dotty's
    /// `TrailingForMap`).
    TrailingMap,
    /// The call of a `for`'s generator followed by several value definitions, whose receiver's
    /// `map` alternatives differ in result type (dotty's `TuplingMigrationForMap`).
    TuplingMap,
    /// A pattern identifier written in back-quotes, or made of a path, a stable identifier
    /// (dotty's `Backquoted`).
    Backquoted,
    /// The `()` of a value discarded to `Unit` (dotty's `SyntheticUnit`).
    SyntheticUnit,
    /// A macro's result made in the call's source (by reflection, or an argument of the call),
    /// spanned as the splice in the macro's source: dotty's tree of the call's source at the
    /// splice's offsets.
    SplicedInCall,
    /// A tree `FirstTransform` made of a named argument (dotty's `WasNamedArg`).
    WasNamedArg,
    /// A block `DropInlined` made of an `Inlined` tree with bindings.
    InlinedBlock,
    /// A type tree whose type is pickled anew: in dotty's, a type no other tree shares.
    FreshType,
    /// An annotation tree the compiler adds, which no source writes.
    InternalAnnotation,
    /// A cast a phase makes that codegen keeps even to a supertype (dotty's `cast`).
    ExplicitCast,
    /// A cast of `null` codegen keeps: an unboxed null of a value class.
    NullCast,
    /// A tree whose type erases with value classes boxed: `new C(v)` erasure boxes with, a
    /// conditional or `try` typed against a reference (`erasedLub`).
    BoxedType,
    /// The type tree of the ascription to a value class erasure unboxes with, which erases to the
    /// unboxed value (dotty's `ErasedValueType`).
    UnboxedType,
    /// A static reference `SelectStatic` made of a selection (dotty's new `ref` or block).
    StaticSelect,
    /// A qualifier `SelectStatic` kept as a statement, after `PureStats`.
    StaticQualifier,
    /// A `while` loop without a condition (dotty's `WhileDo(EmptyTree, _)`).
    EndlessLoop,
    /// A type quote `Splicing` gave the tags of types of its quote, pickled even when one tag's
    /// type.
    SplicedTypeQuote,
    /// A qualifier made where dotty refers by an identifier whose type holds the prefix, as the
    /// object in the forwarders of a value class's methods.
    ImplicitQualifier,
    /// A cast whose operand erasure drops, which lifted functions do not capture.
    DroppedOperand,
    /// A closure `ElimByName` made of a by-name argument, typed `() ?=> T` in dotty.
    ByNameClosure,
}

impl Mark {
    /// Lists every mark.
    pub const ALL: [Mark; 20] = [
        Mark::TrailingMap,
        Mark::TuplingMap,
        Mark::Backquoted,
        Mark::SyntheticUnit,
        Mark::SplicedInCall,
        Mark::WasNamedArg,
        Mark::InlinedBlock,
        Mark::FreshType,
        Mark::InternalAnnotation,
        Mark::ExplicitCast,
        Mark::NullCast,
        Mark::BoxedType,
        Mark::UnboxedType,
        Mark::StaticSelect,
        Mark::StaticQualifier,
        Mark::EndlessLoop,
        Mark::SplicedTypeQuote,
        Mark::ImplicitQualifier,
        Mark::DroppedOperand,
        Mark::ByNameClosure,
    ];

    /// Tells whether a copy of a tree keeps the mark (dotty's `StickyKey`).
    pub fn is_sticky(self) -> bool {
        use Mark::*;
        match self {
            TrailingMap | TuplingMap | Backquoted | SyntheticUnit | SplicedInCall | WasNamedArg
            | InlinedBlock => true,
            FreshType | InternalAnnotation | ExplicitCast | NullCast | BoxedType | UnboxedType
            | StaticSelect | StaticQualifier | EndlessLoop | SplicedTypeQuote | ImplicitQualifier
            | DroppedOperand | ByNameClosure => false,
        }
    }

    /// Gives the bit that stands for the mark in a set of marks.
    pub fn bit(self) -> u32 {
        1 << self as u32
    }

    /// Determines the set of the sticky marks.
    pub fn sticky_bits() -> u32 {
        Mark::ALL.iter().filter(|m| m.is_sticky()).fold(0, |bits, m| bits | m.bit())
    }
}
