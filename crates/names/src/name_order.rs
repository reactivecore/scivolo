// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Names.scala
//   compiler/src/dotty/tools/dotc/core/NameTags.scala
//! dotty's `NameOrdering` over the member names the compiler spells as strings.

use crate::name_kinds::{
    DEFAULT_GETTER, EXPAND_SEPARATOR, EXT_METH, INLINE_PREFIX, SUPER_PREFIX, TRAIT_SETTER_SEPARATOR,
    UNIQUE_INLINE, WILDCARD_PARAM, is_wildcard_param,
};

/// dotty's tag of a qualified name `p.x` (`QUALIFIED`).
const QUALIFIED: u8 = 2;
/// dotty's tag of an expanded name `p$$x` (`EXPANDED`).
const EXPANDED: u8 = 3;
/// dotty's tag of a trait setter's name `T$_setter_$x` (`TRAITSETTER`).
const TRAIT_SETTER: u8 = 6;
/// dotty's tag of a unique name, here an inline accessor's `inline$m$iN` or a wildcard's `_$N`
/// (`UNIQUE`).
const UNIQUE: u8 = 10;
/// dotty's tag of a default getter's name `m$default$N` (`DEFAULTGETTER`).
const DEFAULT_GETTER_TAG: u8 = 11;
/// dotty's tag of a super accessor's name `super$x` (`SUPERACCESSOR`).
const SUPER_ACCESSOR: u8 = 20;
/// dotty's tag of an inline accessor's name `inline$x` (`INLINEACCESSOR`).
const INLINE_ACCESSOR: u8 = 21;
/// dotty's tag of a protected accessor's name `protected$x` (`PROTECTEDACCESSOR`).
const PROTECTED_ACCESSOR: u8 = 24;
/// dotty's tag of an extension method's name `m$extension` (`EXTMETH`).
const EXT_METH_TAG: u8 = 30;

/// The prefix of a protected accessor's name.
const PROTECTED_PREFIX: &str = "protected$";

/// A name as dotty orders it (`NameOrdering`): simple names first, by their characters, then
/// derived names by their kind's tag, their kind's information and the name they derive from.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NameKey<'a> {
    Simple(&'a str),
    Derived(u8, Info<'a>, Box<NameKey<'a>>),
}

/// The information a name kind adds to the name it derives from: none, a number or a suffix.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Info<'a> {
    None,
    Number(usize),
    Suffix(&'a str),
}

/// Determines the key dotty's `NameOrdering` sorts qualified name `full`, `p.q.x`, by: its last
/// part, then its prefix.
pub fn qualified_key(full: &str) -> NameKey<'_> {
    match full.rsplit_once('.') {
        Some((prefix, x)) => NameKey::Derived(QUALIFIED, Info::Suffix(x), Box::new(qualified_key(prefix))),
        None => NameKey::Simple(full),
    }
}

/// Determines the key dotty's `NameOrdering` sorts member name `name` by, reading its kinds from
/// its spelling from the outermost kind in: trait setters, expanded names, extension methods,
/// wildcard names `_$N`, default getters, unique inline accessors `inline$m$iN`, super, inline
/// and protected accessors; other names count as simple.
pub fn name_key(name: &str) -> NameKey<'_> {
    let derived = |tag, info, of| NameKey::Derived(tag, info, Box::new(name_key(of)));
    if let Some((prefix, x)) = name.split_once(TRAIT_SETTER_SEPARATOR) {
        return derived(TRAIT_SETTER, Info::Suffix(x), prefix);
    }
    if let Some(i) = name.get(1..).and_then(|rest| rest.find(EXPAND_SEPARATOR)) {
        let (prefix, x) = (&name[..=i], &name[i + 1 + EXPAND_SEPARATOR.len()..]);
        return derived(EXPANDED, Info::Suffix(x), prefix);
    }
    if let Some(m) = name.strip_suffix(EXT_METH).filter(|m| !m.is_empty()) {
        return derived(EXT_METH_TAG, Info::None, m);
    }
    if is_wildcard_param(name)
        && let Ok(n) = name[WILDCARD_PARAM.len()..].parse()
    {
        return derived(UNIQUE, Info::Number(n), "");
    }
    for (separator, tag) in [(DEFAULT_GETTER, DEFAULT_GETTER_TAG), (UNIQUE_INLINE, UNIQUE)] {
        if let Some((m, n)) = name.rsplit_once(separator)
            && let Ok(n) = n.parse()
            && !m.is_empty()
        {
            return derived(tag, Info::Number(n), m);
        }
    }
    let prefixed = [
        (SUPER_PREFIX, SUPER_ACCESSOR),
        (INLINE_PREFIX, INLINE_ACCESSOR),
        (PROTECTED_PREFIX, PROTECTED_ACCESSOR),
    ];
    let accessor = prefixed
        .into_iter()
        .find_map(|(p, tag)| Some((tag, name.strip_prefix(p).filter(|x| !x.is_empty())?)));
    match accessor {
        Some((tag, x)) => derived(tag, Info::None, x),
        None => NameKey::Simple(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_names_before_derived_ones() {
        let mut names =
            ["later$default$2", "pair", "add$default$10", "add$default$2", "argclauses", "_1$extension"];
        names.sort_by_key(|n| name_key(n));
        assert_eq!(
            names,
            ["argclauses", "pair", "add$default$2", "later$default$2", "add$default$10", "_1$extension"]
        );
    }

    #[test]
    fn expanded_names_by_suffix_then_prefix() {
        let mut names = ["B$$x", "A$$y", "A$$x", "T$_setter_$v_=", "protected$n"];
        names.sort_by_key(|n| name_key(n));
        assert_eq!(names, ["A$$x", "B$$x", "A$$y", "T$_setter_$v_=", "protected$n"]);
    }

    #[test]
    fn unique_inline_accessors_by_number_first() {
        let mut names = ["inline$value$i2", "inline$inner$i2", "inline$last$i1", "inline$inner$i1", "make"];
        names.sort_by_key(|n| name_key(n));
        assert_eq!(
            names,
            ["make", "inline$inner$i1", "inline$last$i1", "inline$inner$i2", "inline$value$i2"]
        );
    }

    #[test]
    fn wildcard_names_after_simple_ones_by_number() {
        let mut names = ["_$10", "uni", "_$2", "_$1", "addr", "_$x", "_$"];
        names.sort_by_key(|n| name_key(n));
        assert_eq!(names, ["_$", "_$x", "addr", "uni", "_$1", "_$2", "_$10"]);
    }

    #[test]
    fn qualified_names_by_last_part_first() {
        let mut names = ["java.lang.String", "scala.collection.immutable.List", "scala.Int[]", "Circle"];
        names.sort_by_key(|n| qualified_key(n));
        assert_eq!(names, ["Circle", "scala.Int[]", "scala.collection.immutable.List", "java.lang.String"]);
    }

    #[test]
    fn extension_methods_of_accessors_by_their_outermost_kind() {
        let mut names = ["inline$d$extension", "equals$extension", "inline$d"];
        names.sort_by_key(|n| name_key(n));
        assert_eq!(names, ["inline$d", "equals$extension", "inline$d$extension"]);
    }
}
