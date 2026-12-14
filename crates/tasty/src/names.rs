// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TastyUnpickler.scala
//   tasty/src/dotty/tools/tasty/TastyFormat.scala
use crate::cursor::{Cursor, Result};
use ::names::name_kinds;
use std::fmt::Write;

/// 0-based index into the name table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NameRef(pub u32);

#[derive(Debug, Clone, Copy)]
pub enum ParamSig {
    TypeParams(u32),
    Term(NameRef),
}

#[derive(Debug, Clone)]
pub enum Name<'a> {
    Utf8(&'a str),
    Qualified(NameRef, NameRef),
    Expanded(NameRef, NameRef),
    ExpandPrefix(NameRef, NameRef),
    Unique { sep: NameRef, num: u32, under: Option<NameRef> },
    DefaultGetter(NameRef, u32),
    SuperAccessor(NameRef),
    InlineAccessor(NameRef),
    BodyRetainer(NameRef),
    ObjectClass(NameRef),
    Signed { orig: NameRef, target: Option<NameRef>, result: NameRef, params: Vec<ParamSig> },
}

pub const UTF8: u8 = 1;
pub const QUALIFIED: u8 = 2;
pub const EXPANDED: u8 = 3;
pub const EXPANDPREFIX: u8 = 4;
pub const UNIQUE: u8 = 10;
pub const DEFAULTGETTER: u8 = 11;
pub const SUPERACCESSOR: u8 = 20;
pub const INLINEACCESSOR: u8 = 21;
pub const BODYRETAINER: u8 = 22;
pub const OBJECTCLASS: u8 = 23;
pub const TARGETSIGNED: u8 = 62;
pub const SIGNED: u8 = 63;

/// What separates a target-signed name from its target in the names shown: `f@targetName(g)`.
pub const TARGET_MARK: &str = "@targetName(";

pub struct Names<'a> {
    entries: Vec<Name<'a>>,
}

impl<'a> Names<'a> {
    pub fn parse(cur: &mut Cursor<'a>, end: usize) -> Result<Self> {
        let mut entries = Vec::new();
        while cur.pos() < end {
            let name = read_name(cur, entries.len() as u32)?;
            entries.push(name);
        }
        if cur.pos() != end {
            return cur.err("name table overrun");
        }
        Ok(Names { entries })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn get(&self, r: NameRef) -> Option<&Name<'a>> {
        self.entries.get(r.0 as usize)
    }

    pub fn iter(&self) -> impl Iterator<Item = (NameRef, &Name<'a>)> {
        self.entries.iter().enumerate().map(|(i, n)| (NameRef(i as u32), n))
    }

    /// Source-level spelling, the unique name 1 of the empty name as `$1$`; signed names drop their
    /// signature.
    pub fn show(&self, r: NameRef) -> String {
        let mut s = String::new();
        self.write(&mut s, r, false);
        s
    }

    /// Like `show` but keeps signatures as `name(p1,p2)result`.
    pub fn show_signed(&self, r: NameRef) -> String {
        let mut s = String::new();
        self.write(&mut s, r, true);
        s
    }

    fn write(&self, s: &mut String, r: NameRef, sig: bool) {
        self.write_part(s, r, sig, false);
    }

    /// Writes name `r`, only its last part with the names derived from it if `last` (the suffix of
    /// dotty's `DerivedName.split`).
    fn write_part(&self, s: &mut String, r: NameRef, sig: bool, last: bool) {
        let Some(n) = self.get(r) else {
            let _ = write!(s, "<bad name {}>", r.0);
            return;
        };
        let pair = |s: &mut String, a, sep: &str, b| {
            if !last {
                self.write(s, a, sig);
                s.push_str(sep);
            }
            self.write(s, b, sig);
        };
        match n {
            Name::Utf8(t) => s.push_str(t),
            Name::Qualified(a, b) => pair(s, *a, ".", *b),
            Name::Expanded(a, b) => pair(s, *a, name_kinds::EXPAND_SEPARATOR, *b),
            Name::ExpandPrefix(a, b) => pair(s, *a, "$", *b),
            Name::Unique { sep, num, under } => {
                if let Some(u) = under {
                    self.write_part(s, *u, sig, last);
                }
                self.write(s, *sep, sig);
                let _ = write!(s, "{num}");
                if under.is_none() && matches!(self.get(*sep), Some(Name::Utf8(name_kinds::UNIQUE))) {
                    s.push('$');
                }
            }
            Name::DefaultGetter(u, i) => {
                self.write_part(s, *u, sig, last);
                let _ = write!(s, "$default${}", i + 1);
            }
            Name::SuperAccessor(u) => self.write_prefixed(s, name_kinds::SUPER_PREFIX, *u, sig, last),
            Name::InlineAccessor(u) => self.write_prefixed(s, name_kinds::INLINE_PREFIX, *u, sig, last),
            Name::BodyRetainer(u) => {
                self.write_part(s, *u, sig, last);
                s.push_str("$retainedBody");
            }
            Name::ObjectClass(u) => {
                self.write_part(s, *u, sig, last);
                s.push('$');
            }
            Name::Signed { orig, target, result, params } => {
                self.write(s, *orig, sig);
                if let Some(t) = target.filter(|t| t != orig) {
                    s.push_str(TARGET_MARK);
                    self.write(s, t, sig);
                    s.push(')');
                }
                if sig {
                    self.write_signature(s, params, *result);
                }
            }
        }
    }

    /// Writes signature `(p1,p2)result` of parameters `params` and result `result`.
    fn write_signature(&self, s: &mut String, params: &[ParamSig], result: NameRef) {
        s.push('(');
        for (i, p) in params.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            match p {
                ParamSig::TypeParams(n) => {
                    let _ = write!(s, "[{n}]");
                }
                ParamSig::Term(t) => self.write(s, *t, true),
            }
        }
        s.push(')');
        self.write(s, result, true);
    }

    /// Writes `prefix` before the last part of `u`, also under the names derived from that part:
    /// `p$C$$inline$f` for `inline$` and `p$C$$f`, `p$C$$inline$f$default$1` for `inline$` and
    /// `p$C$$f$default$1`; only from the last part on if `last` (dotty's `qualToString`).
    fn write_prefixed(&self, s: &mut String, prefix: &str, u: NameRef, sig: bool, last: bool) {
        if let Some((first, sep)) = self.qualifier(u).filter(|_| !last) {
            self.write(s, first, sig);
            s.push_str(sep);
        }
        s.push_str(prefix);
        self.write_part(s, u, sig, true);
    }

    /// Determines the qualifier of the last part of `u` and the separator after it, through the
    /// names derived from that part (the prefix of dotty's `DerivedName.split`).
    fn qualifier(&self, u: NameRef) -> Option<(NameRef, &'static str)> {
        match self.get(u)? {
            Name::Qualified(a, _) => Some((*a, ".")),
            Name::Expanded(a, _) => Some((*a, name_kinds::EXPAND_SEPARATOR)),
            Name::ExpandPrefix(a, _) => Some((*a, "$")),
            Name::Unique { under: Some(v), .. }
            | Name::DefaultGetter(v, _)
            | Name::SuperAccessor(v)
            | Name::InlineAccessor(v)
            | Name::BodyRetainer(v)
            | Name::ObjectClass(v) => self.qualifier(*v),
            _ => None,
        }
    }
}

/// The name at the cursor, whose references must be to the `next` names before it.
fn read_name<'a>(cur: &mut Cursor<'a>, next: u32) -> Result<Name<'a>> {
    let tag = cur.byte()?;
    if tag == UTF8 {
        return Ok(Name::Utf8(cur.utf8()?));
    }
    let end = cur.end()?;
    let r = |cur: &mut Cursor<'a>| match cur.nat32()? {
        n if n < next => Ok(NameRef(n)),
        n => cur.err(format!("name {n} referenced before its definition")),
    };
    let name = match tag {
        QUALIFIED => Name::Qualified(r(cur)?, r(cur)?),
        EXPANDED => Name::Expanded(r(cur)?, r(cur)?),
        EXPANDPREFIX => Name::ExpandPrefix(r(cur)?, r(cur)?),
        UNIQUE => {
            let sep = r(cur)?;
            let num = cur.nat32()?;
            let under = if cur.pos() < end { Some(r(cur)?) } else { None };
            Name::Unique { sep, num, under }
        }
        DEFAULTGETTER => Name::DefaultGetter(r(cur)?, cur.nat32()?),
        SUPERACCESSOR => Name::SuperAccessor(r(cur)?),
        INLINEACCESSOR => Name::InlineAccessor(r(cur)?),
        BODYRETAINER => Name::BodyRetainer(r(cur)?),
        OBJECTCLASS => Name::ObjectClass(r(cur)?),
        SIGNED | TARGETSIGNED => {
            let orig = r(cur)?;
            let target = if tag == TARGETSIGNED { Some(r(cur)?) } else { None };
            let result = r(cur)?;
            let mut params = Vec::new();
            while cur.pos() < end {
                let v = cur.long_int()?;
                params.push(match u32::try_from(v) {
                    Ok(n) if n < next => ParamSig::Term(NameRef(n)),
                    Ok(n) => return cur.err(format!("name {n} referenced before its definition")),
                    Err(_) => ParamSig::TypeParams(v.unsigned_abs() as u32),
                });
            }
            Name::Signed { orig, target, result, params }
        }
        _ => return cur.err(format!("unknown name tag {tag}")),
    };
    if cur.pos() != end {
        return cur.err(format!("name tag {tag} length mismatch"));
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::{Name, NameRef, Names};

    #[test]
    fn only_the_unique_name_of_the_empty_name_ends_in_a_dollar_sign() {
        let entries = vec![
            Name::Utf8("$"),
            Name::Utf8("evidence$"),
            Name::Utf8("x"),
            Name::Unique { sep: NameRef(0), num: 2, under: None },
            Name::Unique { sep: NameRef(1), num: 2, under: None },
            Name::Unique { sep: NameRef(0), num: 2, under: Some(NameRef(2)) },
        ];
        let names = Names { entries };
        assert_eq!([3, 4, 5].map(|i| names.show(NameRef(i))), ["$2$", "evidence$2", "x$2"]);
    }

    #[test]
    fn accessor_prefixes_go_before_the_last_part_under_its_derived_names() {
        let entries = vec![
            Name::Utf8("lib"),
            Name::Utf8("Base"),
            Name::ExpandPrefix(NameRef(0), NameRef(1)),
            Name::Utf8("step"),
            Name::Expanded(NameRef(2), NameRef(3)),
            Name::DefaultGetter(NameRef(4), 0),
            Name::InlineAccessor(NameRef(5)),
            Name::Utf8("$i"),
            Name::Unique { sep: NameRef(7), num: 2, under: Some(NameRef(4)) },
            Name::InlineAccessor(NameRef(8)),
            Name::SuperAccessor(NameRef(4)),
            Name::InlineAccessor(NameRef(10)),
            Name::BodyRetainer(NameRef(4)),
            Name::InlineAccessor(NameRef(12)),
            Name::ObjectClass(NameRef(4)),
            Name::InlineAccessor(NameRef(14)),
            Name::InlineAccessor(NameRef(3)),
            Name::Utf8("next"),
            Name::DefaultGetter(NameRef(17), 0),
            Name::Unique { sep: NameRef(7), num: 1, under: Some(NameRef(18)) },
            Name::InlineAccessor(NameRef(19)),
        ];
        let names = Names { entries };
        let shown = [6, 9, 11, 13, 15, 16, 20].map(|i| names.show(NameRef(i)));
        assert_eq!(
            shown,
            [
                "lib$Base$$inline$step$default$1",
                "lib$Base$$inline$step$i2",
                "lib$Base$$inline$super$step",
                "lib$Base$$inline$step$retainedBody",
                "lib$Base$$inline$step$",
                "inline$step",
                "inline$next$default$1$i1",
            ]
        );
    }
}
