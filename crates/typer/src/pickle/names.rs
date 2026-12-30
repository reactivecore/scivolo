// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! The names pickled for symbols: module classes as `OBJECTCLASS` names, packages as qualified
//! names, default getters and unique names as derived names.

use super::TreePickler;
use names::name_kinds::{self, UNIQUE_INLINE};
use names::nme;
use syntax::names::Names;
use tasty::tags::{OBJECT, PARAMsetter, SYNTHETIC, TERMREFpkg};
use tasty::write::Name;
use tasty::{Kind, NameKind, SymbolId, Universe};

/// The name of `s`.
pub fn sym_name(u: &Universe, s: SymbolId) -> Name {
    let sym = u.symbol(s);
    match sym.name.strip_suffix('$') {
        Some(n) if sym.kind == Kind::Class && sym.flags.has(OBJECT) => Name::ObjectClass(utf8(n)),
        _ => inline_accessor_name(u, s).unwrap_or_else(|| Name::utf8(&sym.name)),
    }
}

/// Determines the name of `s` if it is an inline accessor: `inline$m`, `inline$m$iN` or, in an
/// extensible class, `p$C$$inline$m`, as dotty's `InlineAccessorName` of a simple,
/// `UniqueInlineName` or `ExpandedName` (`accessorNameOf`).
pub fn inline_accessor_name(u: &Universe, s: SymbolId) -> Option<Name> {
    accessor_name(u, s, &u.symbol(s).name)
}

/// Determines the name of `s` as `inline_accessor_name` does, its text taken as `text`.
fn accessor_name(u: &Universe, s: SymbolId, text: &str) -> Option<Name> {
    let sym = u.symbol(s);
    if sym.kind != Kind::Def || !sym.flags.has(SYNTHETIC) {
        return None;
    }
    let owner = sym.owner?;
    let expanded = format!("{}{}", u.expanded_prefix(owner), name_kinds::EXPAND_SEPARATOR);
    let (prefix, name) = match text.strip_prefix(&expanded) {
        Some(rest) => (Some(owner), rest),
        None => (None, text),
    };
    let base = name.strip_prefix(name_kinds::INLINE_PREFIX)?;
    let digits = base.trim_end_matches(|c: char| c.is_ascii_digit());
    let unique = (digits.len() < base.len() && !base[digits.len()..].starts_with('0'))
        .then(|| Some((digits.strip_suffix(UNIQUE_INLINE)?, base[digits.len()..].parse().ok()?)))
        .flatten();
    let inner = match unique {
        Some((under, num)) => {
            Name::Unique { under: accessed_name(under), sep: UNIQUE_INLINE.to_owned(), num }
        }
        None => Name::utf8(base),
    };
    let inner = match prefix {
        Some(o) => Name::Expanded(Box::new(expanded_prefix_name(u, o)), Box::new(inner)),
        None => inner,
    };
    Some(Name::InlineAccessor(Box::new(inner)))
}

/// Determines the name of the member `text` that a receiver passing accessor calls: a default
/// getter's as dotty's `DefaultGetterName`, else simple.
fn accessed_name(text: &str) -> Box<Name> {
    match NameKind::default_getter(text) {
        Some(kind @ NameKind::DefaultGetter(num)) => {
            Box::new(Name::DefaultGetter(utf8(kind.base(text).unwrap_or(text)), num))
        }
        _ => utf8(text),
    }
}

/// The name of definition `s` of a quote, `names` those of the unit: as the kind of its name gives
/// it (`kind_name`), a synthetic parameter's `x$N` made by the compiler simple (dotty's
/// `syntheticParamName`).
pub fn local_name(u: &Universe, names: &Names, s: SymbolId) -> Name {
    let sym = u.symbol(s);
    let param = sym.kind == Kind::Param || sym.flags.has(PARAMsetter);
    let synthetic = sym.tree.is_none() && param && is_synthetic_param(&sym.name);
    let derived = if synthetic { None } else { kind_name(u, names, s) };
    derived.unwrap_or_else(|| sym_name(u, s))
}

/// Determines the name a reference to `s` has: a derived one's as its definition has it.
pub fn referenced_name(u: &Universe, names: &Names, s: SymbolId) -> Name {
    if u.symbol(s).name_kind.is_derived() { local_name(u, names, s) } else { sym_name(u, s) }
}

/// Determines the name of `s` if the kind of its name is derived: a unique name or default getter
/// of the name its text starts with, of a simple name if read from TASTy; another kind as the
/// TASTy file that defines `s` writes it, as `derived_name` gives it if `s` is a copy without one.
fn kind_name(u: &Universe, names: &Names, s: SymbolId) -> Option<Name> {
    let sym = u.symbol(s);
    match sym.name_kind {
        NameKind::Simple => None,
        NameKind::Other => u.tasty_name(s).or_else(|| derived_name(names, &sym.name)),
        NameKind::Unique { num, .. } if sym.tree.is_some() => {
            let (under, sep) = (sym.name_kind.base(&sym.name)?, sym.name_kind.separator()?);
            Some(Name::Unique { under: utf8(under), sep: sep.to_owned(), num })
        }
        NameKind::DefaultGetter(num) if let Some(accessor) = default_accessor_name(u, s, num) => {
            Some(accessor)
        }
        kind => text_kind_name(names, &sym.name, kind),
    }
}

/// Determines the name of `s` if it is the inline accessor of default getter `num`:
/// `p$C$$inline$m$default$1` as dotty's `InlineAccessorName` of the `DefaultGetterName` of `m`.
fn default_accessor_name(u: &Universe, s: SymbolId, num: u32) -> Option<Name> {
    let sym = u.symbol(s);
    let Name::InlineAccessor(inner) = accessor_name(u, s, sym.name_kind.base(&sym.name)?)? else {
        return None;
    };
    Some(Name::InlineAccessor(Box::new(Name::DefaultGetter(inner, num))))
}

/// Tells whether `name` is dotty's synthetic parameter name `x$N`, a simple name.
fn is_synthetic_param(name: &str) -> bool {
    name.strip_prefix("x$").is_some_and(|n| n.parse::<u32>().is_ok())
}

/// Name `name` as `Names::name_kind` gives its kind.
fn derived_name(names: &Names, name: &str) -> Option<Name> {
    text_kind_name(names, name, names.name_kind(name))
}

/// Name `name` of kind `kind` if a unique name or default getter: the name a unique name is made
/// of named by `derived_name` unless that is dotty's synthetic parameter `x$N`, a simple name.
fn text_kind_name(names: &Names, name: &str, kind: NameKind) -> Option<Name> {
    let base = kind.base(name)?;
    match kind {
        NameKind::DefaultGetter(num) => Some(Name::DefaultGetter(utf8(base), num)),
        NameKind::Unique { num, .. } => {
            let inner = derived_name(names, base).filter(|_| !is_synthetic_param(base));
            let under = inner.map_or_else(|| utf8(base), Box::new);
            Some(Name::Unique { under, sep: kind.separator()?.to_owned(), num })
        }
        NameKind::Simple | NameKind::Other => None,
    }
}

/// The name of a lambda's or method type's parameter `name`, a wildcard's `_$N` a unique name
/// (dotty's `WildcardParamName`).
pub fn param_name(names: &Names, name: &str) -> Name {
    match name.strip_prefix(names::name_kinds::WILDCARD_PARAM).is_some_and(|n| n.parse::<u32>().is_ok()) {
        true => derived_name(names, name).unwrap_or_else(|| Name::utf8(name)),
        false => Name::utf8(name),
    }
}

/// The full name of package `p` (dotty's `fullName`), the root package's `<empty>`.
pub fn package_name(u: &Universe, p: SymbolId) -> Name {
    let name = if p == u.root() { nme::EMPTY_PACKAGE } else { u.symbol(p).name.as_str() };
    match u.symbol(p).owner.filter(|&o| o != u.root()) {
        Some(o) => Name::Qualified(Box::new(package_name(u, o)), utf8(name)),
        None => Name::utf8(name),
    }
}

/// The qualified name of dotted path `path`.
pub fn qualified(path: &str) -> Name {
    let mut parts = path.split('.').map(Name::utf8);
    let first = parts.next().unwrap_or_else(|| Name::utf8(""));
    parts.fold(first, |q, p| Name::Qualified(Box::new(q), Box::new(p)))
}

/// The name of `s` and its owners up to its package as `ExpandPrefix` names, an object's
/// without its `$` and a `_$` for each term between it and its enclosing class (dotty's
/// `fullNameSeparated(ExpandPrefixName)`, as `Universe::expanded_prefix` spells it).
pub fn expanded_prefix_name(u: &Universe, s: SymbolId) -> Name {
    let sym = u.symbol(s);
    let mut name = tasty::module_name(&sym.name).unwrap_or(&sym.name).to_owned();
    let mut owner = sym.owner;
    while let Some(o) = owner.filter(|&o| u.symbol(o).kind.is_term()) {
        name.insert_str(0, names::name_kinds::TERM_FILLER);
        owner = u.symbol(o).owner;
    }
    let last = Box::new(Name::utf8(&name));
    match owner {
        Some(o) if u.symbol(o).kind == Kind::Package => match u.full_name(o).as_str() {
            "" | nme::EMPTY_PACKAGE => *last,
            package => {
                let mut parts = package.split('.').map(Name::utf8);
                let first = parts.next().expect("a package's name");
                let package = parts.fold(first, |q, p| Name::ExpandPrefix(Box::new(q), Box::new(p)));
                Name::ExpandPrefix(Box::new(package), last)
            }
        },
        Some(o) => Name::ExpandPrefix(Box::new(expanded_prefix_name(u, o)), last),
        None => *last,
    }
}

fn utf8(s: &str) -> Box<Name> {
    Box::new(Name::utf8(s))
}

impl TreePickler<'_> {
    pub fn name(&mut self, name: &Name) {
        if self.keying {
            let text = format!("{name:?}");
            self.nat(text.len() as u64);
            return self.buf.buf.write_bytes(text.as_bytes());
        }
        let r = self.pickler.names.index(name);
        self.nat(r.0 as u64);
    }

    pub fn package_name(&mut self, p: SymbolId) {
        let name = package_name(self.u, p);
        self.name(&name);
    }

    /// `TERMREFpkg` of package `p`, the root package's as `_root_`.
    pub fn package_ref(&mut self, p: SymbolId) {
        self.byte(TERMREFpkg);
        match p == self.u.root() {
            true => self.name(&Name::utf8(nme::ROOT_PKG)),
            false => self.package_name(p),
        }
    }

    /// The name of `s` in a reference: its local name if defined in the quote, else a default
    /// getter's if it is one; a type parameter of a renamed JDK class by its JDK name.
    pub fn ref_name(&self, s: SymbolId) -> Name {
        if let Some(name) = self.accessor_name(s) {
            return name;
        }
        let sym = self.u.symbol(s);
        if sym.kind == Kind::TypeParam
            && let Some(o) = sym.owner
            && let Some(jdk) = tasty::jdk_type_param(&self.u.full_name(o), &sym.name)
        {
            return Name::utf8(jdk);
        }
        match (self.is_defined_here(s), sym.name_kind) {
            (true, _) => self.def_name(s),
            (false, NameKind::DefaultGetter(_)) => local_name(self.u, self.names, s),
            (false, _) => sym_name(self.u, s),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        derived_name, expanded_prefix_name, local_name, package_name, param_name, qualified, sym_name, utf8,
    };
    use names::name_kinds;
    use syntax::names::{FreshNames, Names};
    use tasty::tags::{OBJECT, SYNTHETIC};
    use tasty::write::Name;
    use tasty::{Flags, Kind, NameKind, Symbol, SymbolId, Universe};

    fn define(u: &mut Universe, name: &str, kind: Kind, owner: SymbolId) -> SymbolId {
        define_as(u, name, Names::default().name_kind(name), kind, owner)
    }

    fn define_as(u: &mut Universe, name: &str, name_kind: NameKind, kind: Kind, owner: SymbolId) -> SymbolId {
        let flags = Flags::default();
        let (target, tree, decls) = (None, None, Vec::new());
        u.define(Symbol {
            name: name.into(),
            kind,
            owner: Some(owner),
            flags,
            target,
            is_extern: false,
            name_kind,
            decls,
            tree,
        })
    }

    #[test]
    fn symbols_of_the_same_text_keep_the_kinds_of_their_names() {
        let mut u = Universe::empty();
        let root = u.root();
        let m = define(&mut u, "m", Kind::Def, root);
        let proxy = NameKind::unique(name_kinds::INLINE_BINDER, 1).unwrap();
        let written = define_as(&mut u, "x$proxy1", NameKind::Simple, Kind::Val, m);
        let made = define_as(&mut u, "x$proxy1", proxy, Kind::Val, m);
        let can_throw = NameKind::unique(name_kinds::CAN_THROW_EVIDENCE, 1).unwrap();
        let capability = define_as(&mut u, "canThrow$1", can_throw, Kind::Val, m);
        let names = Names::default();
        assert_eq!(local_name(&u, &names, written), Name::utf8("x$proxy1"));
        assert_eq!(local_name(&u, &names, made), unique("x", "$proxy", 1));
        assert_eq!(local_name(&u, &names, capability), unique("", "canThrow$", 1));
    }

    fn unique(under: &str, sep: &str, num: u32) -> Name {
        Name::Unique { under: utf8(under), sep: sep.into(), num }
    }

    #[test]
    fn derived_names_as_dotty_s_name_kinds() {
        let dotty = [
            ("f$default$2", Some(Name::DefaultGetter(utf8("f"), 1))),
            ("x$1", Some(unique("x", "$", 1))),
            ("evidence$1", Some(unique("", "evidence$", 1))),
            ("contextual$2", Some(unique("", "contextual$", 2))),
            ("x$proxy3", Some(unique("x", "$proxy", 3))),
            ("x$given1", Some(unique("x", "$given", 1))),
            ("ev$4", Some(unique("", "ev$", 4))),
            ("_$5", Some(unique("", "_$", 5))),
            ("fileIndex$1", Some(unique("fileIndex", "$", 1))),
            ("prev$2", Some(unique("prev", "$", 2))),
            ("under_$3", Some(unique("under_", "$", 3))),
            ("myevidence$1", Some(unique("myevidence", "$", 1))),
            ("$1$", Some(unique("", "$", 1))),
            ("$_lazy_implicit_$2", Some(unique("", "$_lazy_implicit_$", 2))),
            ("x$1$2", Some(unique("x$1", "$", 2))),
            (
                "a$b$3$4",
                Some(Name::Unique { under: Box::new(unique("a$b", "$", 3)), sep: "$".into(), num: 4 }),
            ),
            ("plain", None),
            ("x$01", None),
            ("x1", None),
        ];
        let names = Names::default();
        for (name, expected) in dotty {
            assert_eq!(derived_name(&names, name), expected, "{name}");
        }
        assert_eq!(param_name(&names, "_$1"), unique("", "_$", 1));
        assert_eq!(param_name(&names, "_$x"), Name::utf8("_$x"));
        assert_eq!(param_name(&names, "x$1"), Name::utf8("x$1"));
    }

    #[test]
    fn fresh_names_keep_the_kind_they_were_made_with() {
        let (mut fresh, mut names) = (FreshNames::default(), Names::default());
        let mut made = |under, sep| {
            let name = fresh.next_unique(0, &mut names, under, sep);
            names.text(name).to_owned()
        };
        let made = [
            made("fileIndex", name_kinds::UNIQUE),
            made("", name_kinds::CAN_THROW_EVIDENCE),
            made("", name_kinds::INLINE_SCRUTINEE),
            made("x", name_kinds::INLINE_BINDER),
            made("x$1", name_kinds::UNIQUE),
        ];
        let expected = [
            unique("fileIndex", "$", 1),
            unique("", "canThrow$", 1),
            unique("", "$scrutinee", 1),
            unique("x", "$proxy", 1),
            unique("x$1", "$", 1),
        ];
        for (name, expected) in made.iter().zip(expected) {
            assert_eq!(derived_name(&names, name), Some(expected), "{name}");
        }
        assert_eq!(derived_name(&Names::default(), "canThrow$1"), Some(unique("canThrow", "$", 1)));
    }

    #[test]
    fn written_names_are_simple_and_the_names_made_of_them_derived_from_them() {
        let (mut fresh, mut names) = (FreshNames::default(), Names::default());
        for text in ["fileIndex$1", "x$proxy1", "_$1", "canThrow$1", "f$default$1", "x$1"] {
            let name = names.intern(text);
            names.written(name);
            assert_eq!(derived_name(&names, text), None, "{text}");
        }
        let made = fresh.next_unique(0, &mut names, "fileIndex$1", name_kinds::UNIQUE);
        let made = names.text(made).to_owned();
        let expected = unique("fileIndex$1", "$", 1);
        assert_eq!(derived_name(&names, &made), Some(expected));
        assert_eq!(param_name(&names, "_$1"), Name::utf8("_$1"));

        fresh.next_unique(1, &mut names, "", "_$");
        assert_eq!(param_name(&names, "_$1"), unique("", "_$", 1));
    }

    #[test]
    fn names_of_packages_objects_and_locals() {
        let mut u = Universe::empty();
        let root = u.root();
        let p = define(&mut u, "p", Kind::Package, root);
        let q = define(&mut u, "q", Kind::Package, p);
        let qualified_pq = Name::Qualified(utf8("p"), utf8("q"));
        assert_eq!(package_name(&u, q), qualified_pq);
        assert_eq!(package_name(&u, root), Name::utf8("<empty>"));
        assert_eq!(qualified("p.q"), qualified_pq);

        let c = define(&mut u, "C", Kind::Class, q);
        let o = define(&mut u, "O$", Kind::Class, q);
        u.set_flags(o, Flags::default().with(OBJECT));
        let plain = define(&mut u, "D$", Kind::Class, q);
        assert_eq!(sym_name(&u, o), Name::ObjectClass(utf8("O")));
        assert_eq!(sym_name(&u, plain), Name::utf8("D$"));

        let m = define(&mut u, "m", Kind::Def, c);
        let local = define(&mut u, "L", Kind::Class, m);
        let in_object = define(&mut u, "I", Kind::Class, o);
        let prefixed = |outer: Name, last: &str| Name::ExpandPrefix(Box::new(outer), utf8(last));
        let c_name = prefixed(Name::ExpandPrefix(utf8("p"), utf8("q")), "C");
        assert_eq!(expanded_prefix_name(&u, c), c_name);
        assert_eq!(expanded_prefix_name(&u, local), prefixed(c_name, "_$L"));
        let o_name = prefixed(Name::ExpandPrefix(utf8("p"), utf8("q")), "O");
        assert_eq!(expanded_prefix_name(&u, in_object), prefixed(o_name, "I"));

        let getter = define(&mut u, "m$default$1", Kind::Def, c);
        let synthetic = define(&mut u, "x$1", Kind::Param, m);
        let fresh = define(&mut u, "x$1", Kind::Val, m);
        let names = Names::default();
        assert_eq!(local_name(&u, &names, getter), Name::DefaultGetter(utf8("m"), 0));
        assert_eq!(local_name(&u, &names, synthetic), Name::utf8("x$1"));
        assert_eq!(local_name(&u, &names, fresh), unique("x", "$", 1));

        let synthetic_def = |u: &mut Universe, name: &str, owner: SymbolId| {
            let s = define(u, name, Kind::Def, owner);
            u.set_flags(s, Flags::default().with(SYNTHETIC));
            s
        };
        let expanded = synthetic_def(&mut u, "p$q$C$$inline$n_=", c);
        let passing = synthetic_def(&mut u, "inline$n$i2", o);
        let written = define(&mut u, "inline$n", Kind::Def, o);
        let inline = |n: Name| Name::InlineAccessor(Box::new(n));
        let c_name = prefixed(Name::ExpandPrefix(utf8("p"), utf8("q")), "C");
        let n_setter = Name::Expanded(Box::new(c_name.clone()), utf8("n_="));
        assert_eq!(sym_name(&u, expanded), inline(n_setter));
        assert_eq!(sym_name(&u, passing), inline(unique("n", "$i", 2)));
        assert_eq!(sym_name(&u, written), Name::utf8("inline$n"));

        let default = synthetic_def(&mut u, "p$q$C$$inline$step$default$1", c);
        let step = Name::Expanded(Box::new(c_name), utf8("step"));
        let expected = inline(Name::DefaultGetter(Box::new(step), 0));
        assert_eq!(local_name(&u, &names, default), expected);

        let passing_default = synthetic_def(&mut u, "inline$next$default$1$i1", o);
        let next_default = Name::DefaultGetter(utf8("next"), 0);
        let expected = Name::Unique { under: Box::new(next_default), sep: "$i".to_owned(), num: 1 };
        assert_eq!(sym_name(&u, passing_default), inline(expected));
    }
}
