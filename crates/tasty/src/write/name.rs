// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/NameOps.scala
use crate::names::{NameRef, Names};

/// A name to pickle, its parts held by value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Name {
    Utf8(String),
    /// A string of UTF-16 code units with an unpaired surrogate, written as UTF-8 with `?` for
    /// each unpaired surrogate, a name apart from the others of the same text.
    Utf16(Box<[u16]>),
    Qualified(Box<Name>, Box<Name>),
    Expanded(Box<Name>, Box<Name>),
    ExpandPrefix(Box<Name>, Box<Name>),
    Unique {
        under: Box<Name>,
        sep: String,
        num: u32,
    },
    DefaultGetter(Box<Name>, u32),
    SuperAccessor(Box<Name>),
    InlineAccessor(Box<Name>),
    BodyRetainer(Box<Name>),
    ObjectClass(Box<Name>),
    Signed {
        orig: Box<Name>,
        target: Box<Name>,
        result: Box<Name>,
        params: Vec<ParamSig>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ParamSig {
    TypeParams(u32),
    Term(Name),
}

impl Name {
    pub fn utf8(s: &str) -> Name {
        Name::Utf8(s.to_owned())
    }

    /// Returns the name of the string of UTF-16 code units `units` (dotty's `termName` of a
    /// Java string).
    pub fn utf16(units: &[u16]) -> Name {
        match String::from_utf16(units) {
            Ok(s) => Name::Utf8(s),
            Err(_) => Name::Utf16(units.into()),
        }
    }

    /// Name `r` of a decoded name table.
    pub fn read(names: &Names, r: NameRef) -> Option<Name> {
        use crate::names::{Name as N, ParamSig as P};
        let at = |r| Name::read(names, r).map(Box::new);
        Some(match names.get(r)? {
            N::Utf8(s) => Name::utf8(s),
            N::Qualified(a, b) => Name::Qualified(at(*a)?, at(*b)?),
            N::Expanded(a, b) => Name::Expanded(at(*a)?, at(*b)?),
            N::ExpandPrefix(a, b) => Name::ExpandPrefix(at(*a)?, at(*b)?),
            N::Unique { sep, num, under } => {
                let N::Utf8(sep) = names.get(*sep)? else { return None };
                let under = match under {
                    Some(u) => at(*u)?,
                    None => Box::new(Name::utf8("")),
                };
                Name::Unique { under, sep: sep.to_string(), num: *num }
            }
            N::DefaultGetter(u, i) => Name::DefaultGetter(at(*u)?, *i),
            N::SuperAccessor(u) => Name::SuperAccessor(at(*u)?),
            N::InlineAccessor(u) => Name::InlineAccessor(at(*u)?),
            N::BodyRetainer(u) => Name::BodyRetainer(at(*u)?),
            N::ObjectClass(u) => Name::ObjectClass(at(*u)?),
            N::Signed { orig, target, result, params } => Name::Signed {
                orig: at(*orig)?,
                target: at(target.unwrap_or(*orig))?,
                result: at(*result)?,
                params: params
                    .iter()
                    .map(|p| match p {
                        P::TypeParams(n) => Some(ParamSig::TypeParams(*n)),
                        P::Term(t) => Name::read(names, *t).map(ParamSig::Term),
                    })
                    .collect::<Option<_>>()?,
            },
        })
    }

    pub fn is_empty(&self) -> bool {
        matches!(self, Name::Utf8(s) if s.is_empty())
    }

    /// Whether a signed name with this original name needs no separate `target`.
    pub fn matches_target(&self, target: &Name) -> bool {
        self == target || self.is_empty() || target.is_empty()
    }
}
