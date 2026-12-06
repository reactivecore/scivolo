// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//   compiler/src/dotty/tools/dotc/core/ImplicitNullInterop.scala
//! The nullness annotations of class-file members (dotty's `NotNullAnnots`, `NullableAnnots`).

use super::super::{SymbolId, Universe};
use classfile::Annotation;

/// What a nullness annotation of a class-file member says of its type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nullness {
    /// Never `null`: the member's type is kept.
    NotNull,
    /// May be `null`: the member's type is made `T | Null`.
    Nullable,
}

/// The internal names of the annotation classes that mark a member as never `null`.
const NOT_NULL: [&str; 23] = [
    "javax/annotation/Nonnull",
    "javax/validation/constraints/NotNull",
    "jakarta/annotation/Nonnull",
    "android/support/annotation/NonNull",
    "android/annotation/NonNull",
    "androidx/annotation/NonNull",
    "androidx/annotation/RecentlyNonNull",
    "com/android/annotations/NonNull",
    "org/eclipse/jdt/annotation/NonNull",
    "edu/umd/cs/findbugs/annotations/NonNull",
    "org/checkerframework/checker/nullness/qual/NonNull",
    "org/checkerframework/checker/nullness/compatqual/NonNullDecl",
    "org/checkerframework/checker/nullness/compatqual/NonNullType",
    "org/jetbrains/annotations/NotNull",
    "org/springframework/lang/NonNull",
    "org/springframework/lang/NonNullApi",
    "org/springframework/lang/NonNullFields",
    "lombok/NonNull",
    "reactor/util/annotation/NonNull",
    "reactor/util/annotation/NonNullApi",
    "io/reactivex/annotations/NonNull",
    "io/reactivex/rxjava3/annotations/NonNull",
    "org/jspecify/annotations/NonNull",
];

/// The internal names of the annotation classes that mark a member as possibly `null`.
const NULLABLE: [&str; 19] = [
    "javax/annotation/Nullable",
    "javax/annotation/CheckForNull",
    "jakarta/annotation/Nullable",
    "android/support/annotation/Nullable",
    "android/annotation/Nullable",
    "androidx/annotation/Nullable",
    "androidx/annotation/RecentlyNullable",
    "com/android/annotations/Nullable",
    "org/eclipse/jdt/annotation/Nullable",
    "edu/umd/cs/findbugs/annotations/Nullable",
    "org/checkerframework/checker/nullness/qual/Nullable",
    "org/checkerframework/checker/nullness/compatqual/NullableDecl",
    "org/checkerframework/checker/nullness/compatqual/NullableType",
    "org/jetbrains/annotations/Nullable",
    "org/springframework/lang/Nullable",
    "reactor/util/annotation/Nullable",
    "io/reactivex/annotations/Nullable",
    "io/reactivex/rxjava3/annotations/Nullable",
    "org/jspecify/annotations/Nullable",
];

/// Records the nullness `annotations` of member `member` give: `NotNull` before `Nullable`,
/// each only for an annotation whose class is on the classpath (dotty's `hasNotNullAnnot`,
/// `hasNullableAnnot`).
pub fn enter(u: &mut Universe, member: SymbolId, annotations: &[Annotation]) {
    let mut has = |names: &[&str]| {
        annotations.iter().any(|a| {
            let internal = a.descriptor.strip_prefix('L').and_then(|d| d.strip_suffix(';'));
            internal.is_some_and(|i| names.contains(&i) && u.java_class_info(i).is_some())
        })
    };
    let nullness = if has(&NOT_NULL) {
        Nullness::NotNull
    } else if has(&NULLABLE) {
        Nullness::Nullable
    } else {
        return;
    };
    u.loaders.classfile_nullness.insert(member, nullness);
}

impl Universe {
    /// The nullness the annotations of `member`, a member entered from a class file, give it.
    pub fn classfile_nullness(&self, member: SymbolId) -> Option<Nullness> {
        self.loaders.classfile_nullness.get(&member).copied()
    }
}
