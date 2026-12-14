// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/NameKinds.scala
//! The kind of a symbol's name: simple, or how the compiler made it of another name.

use crate::name_kinds::{DEFAULT_GETTER, UNIQUE};

/// The separators of dotty's `UniqueNameKind`s, by the index `NameKind::Unique` keeps.
const UNIQUE_SEPARATORS: [&str; 34] = [
    "$",
    "evidence$",
    "contextual$",
    "canThrow$",
    "try$",
    "ev$",
    "(param)",
    "$_lazy_implicit_$",
    "$lzy",
    "$lzyINIT",
    "$OFFSET",
    "nonLocalReturnKey",
    "_$",
    "tailLabel",
    "$tailLocal",
    "$tmp",
    "ex",
    "ex$",
    "?",
    "'s",
    "$superArg$",
    "$doc",
    "$i",
    "$scrutinee",
    "$proxy",
    "$macro$",
    "x",
    "matchAlts",
    "matchResult",
    "$given",
    "ilo",
    "boundary",
    "bitmap$",
    "$extension",
];

/// The kind of a symbol's name (dotty's `NameKind`), as far as the pickler writes it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum NameKind {
    /// Written in the source or read as a simple name (dotty's `SimpleNameKind`).
    #[default]
    Simple,
    /// A `UniqueNameKind`'s name: a simple name, then the separator of index `sep` and number
    /// `num`: `fileIndex$1`, `evidence$2`, `x$proxy1`; `$1$` is `UniqueName`'s of the empty name.
    Unique { sep: u8, num: u32 },
    /// A `DefaultGetterName`: `f$default$N` of a simple name, the getter of parameter `num`
    /// (counted from 0).
    DefaultGetter(u32),
    /// Another derived kind read from TASTy: an expanded, accessor or object class name, or a
    /// derived name of a derived name; the file's name table has its structure.
    Other,
}

impl NameKind {
    /// Builds the kind of the unique name with separator `sep` and number `num`, if `sep` is the
    /// separator of one of dotty's `UniqueNameKind`s.
    pub fn unique(sep: &str, num: u32) -> Option<NameKind> {
        let sep = UNIQUE_SEPARATORS.iter().position(|&s| s == sep)?;
        Some(NameKind::Unique { sep: sep as u8, num })
    }

    /// Reads `text` as a default getter's name `f$default$N`, `N` positive without leading zeros
    /// (dotty's `DefaultGetterName.unmangle`).
    pub fn default_getter(text: &str) -> Option<NameKind> {
        let digits = text.trim_end_matches(|c: char| c.is_ascii_digit());
        let number = &text[digits.len()..];
        let num = number.parse::<u32>().ok().filter(|&n| n > 0 && !number.starts_with('0'))?;
        digits.ends_with(DEFAULT_GETTER).then_some(NameKind::DefaultGetter(num - 1))
    }

    /// Tells whether the name is of a kind other than `SimpleNameKind`.
    pub fn is_derived(self) -> bool {
        self != NameKind::Simple
    }

    /// The separator of a unique name's kind.
    pub fn separator(self) -> Option<&'static str> {
        match self {
            NameKind::Unique { sep, .. } => UNIQUE_SEPARATORS.get(sep as usize).copied(),
            _ => None,
        }
    }

    /// Determines the text of the name a unique name or default getter `text` of this kind is
    /// made of: `fileIndex` of `fileIndex$1`, `f` of `f$default$1`, empty of `$1$`.
    pub fn base(self, text: &str) -> Option<&str> {
        let suffix = match self {
            NameKind::Unique { num, .. }
                if self.separator() == Some(UNIQUE) && text == format!("${num}$") =>
            {
                return Some("");
            }
            NameKind::Unique { num, .. } => format!("{}{num}", self.separator()?),
            NameKind::DefaultGetter(num) => format!("{DEFAULT_GETTER}{}", num + 1),
            NameKind::Simple | NameKind::Other => return None,
        };
        let base = text.strip_suffix(suffix.as_str())?;
        (!base.is_empty() || self.separator() != Some(UNIQUE)).then_some(base)
    }

    /// Gives a unique name's kind number `num`; other kinds stay.
    pub fn renumbered(self, num: u32) -> NameKind {
        match self {
            NameKind::Unique { sep, .. } => NameKind::Unique { sep, num },
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::NameKind;

    #[test]
    fn kinds_split_their_texts_as_dotty_spells_them() {
        let unique = |sep, num| NameKind::unique(sep, num).unwrap();
        let cases = [
            (unique("$", 1), "fileIndex$1", Some("fileIndex")),
            (unique("$", 3), "$3$", Some("")),
            (unique("$", 3), "$3", None),
            (unique("evidence$", 2), "evidence$2", Some("")),
            (unique("$proxy", 1), "x$proxy1", Some("x")),
            (NameKind::DefaultGetter(1), "f$default$2", Some("f")),
            (unique("$", 2), "fileIndex$1", None),
            (NameKind::Simple, "x$1", None),
        ];
        for (kind, text, base) in cases {
            assert_eq!(kind.base(text), base, "{text}");
        }
        assert_eq!(NameKind::unique("$given", 1).and_then(NameKind::separator), Some("$given"));
        assert_eq!(NameKind::unique("$unknown", 1), None);
        assert_eq!(std::mem::size_of::<NameKind>(), 8);
    }
}
