//! The types an error message shows as dotty's does, and the classes whose members a selection's
//! message names.

use super::Typer;
use tasty::tags::{OBJECT, OPAQUE};
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// The classes whose members dotty's selection finds otherwise or tries further.
const SPECIAL_SITES: [&str; 5] =
    ["scala.Dynamic", "scala.Selectable", crate::defn::TUPLE, "scala.Nothing", "scala.Null"];
/// The longest text of a type dotty's printer surely keeps on one line: its page width of 80
/// less a margin.
pub const MAX_ONE_LINE: usize = 70;

impl Typer<'_> {
    /// The class of the members of `qual_tpe` and its widened type, if a class type whose members
    /// dotty finds as the universe does and whose type arguments are concrete.
    pub fn member_site(&mut self, qual_tpe: TypeId) -> Option<(SymbolId, TypeId)> {
        let (class, site) = self.class_site(qual_tpe)?;
        for special in SPECIAL_SITES {
            if self.resolve_full_name(special, true).is_some_and(|s| self.u.derives_from(class, s)) {
                return None;
            }
        }
        Some((class, site))
    }

    /// The class of `qual_tpe` and its widened type, if a class type, not a named package
    /// object's, shown as dotty shows it and whose type arguments are concrete.
    pub fn class_site(&mut self, qual_tpe: TypeId) -> Option<(SymbolId, TypeId)> {
        let t = self.zonk(qual_tpe);
        let site = self.u.widen(t);
        let dealiased = self.u.dealias(site);
        let class = self.types().direct_class(dealiased)?;
        if self.is_named_package_object(class) {
            return None;
        }
        let parts = self.type_parts(site);
        let shown = |t: &mut Self, part| is_concrete_part(t.u, part) && t.shown_as_dotty(part);
        parts.into_iter().all(|part| shown(self, part)).then_some((class, site))
    }

    /// Whether `show_user` shows type reference `part` as dotty's error messages do: by its name
    /// alone, through objects from the root package, or a `java` or `javax` class by its full
    /// name (`java.util.Date`).
    pub fn shown_as_dotty(&mut self, part: TypeId) -> bool {
        let sym = match *self.u.ty(part) {
            Type::Sym(_, s) => s,
            Type::TypeRef(p, n) => match self.u.resolve(p, n, true) {
                Some(s) => s,
                None => return false,
            },
            _ => return true,
        };
        if !matches!(self.u.symbol(sym).kind, Kind::Class | Kind::Type) {
            return true;
        }
        self.path_shown_as_dotty(part, sym)
    }

    /// Whether `show_user` shows each singleton type `types` are made of, but `types` themselves
    /// and the prefixes of references, as dotty's messages do: a package, or an object as
    /// `shown_as_dotty` tells for a class; not a value dotty shows as `(Nil : T)`, as `Nil` of
    /// `Option[Nil.type]`.
    pub fn singletons_shown_as_dotty(&mut self, types: &[TypeId]) -> bool {
        for &t in types {
            let parts = self.type_parts(t);
            let prefixes: Vec<TypeId> = (parts.iter())
                .filter_map(|&p| match *self.u.ty(p) {
                    Type::TypeRef(q, _) | Type::TermRef(q, _) | Type::Sym(Some(q), _) => Some(q),
                    _ => None,
                })
                .collect();
            for part in parts {
                if part != t && !prefixes.contains(&part) && !self.singleton_shown_as_dotty(part) {
                    return false;
                }
            }
        }
        true
    }

    /// Whether `show_user` shows `t`, if a singleton type, as dotty's messages do, as
    /// `singletons_shown_as_dotty` tells for its parts.
    pub fn singleton_shown_as_dotty(&mut self, t: TypeId) -> bool {
        let s = match *self.u.ty(t) {
            Type::TermRef(p, n) => match self.u.resolve(p, n, false) {
                Some(s) => s,
                None => return false,
            },
            Type::Sym(_, s) => s,
            Type::This(c) => return self.singleton_shown_as_dotty(c),
            Type::TypeRef(p, n) => match self.u.resolve(p, n, true) {
                Some(s) => s,
                None => return false,
            },
            _ => return true,
        };
        let sym = self.u.symbol(s);
        match sym.kind {
            Kind::Package => true,
            Kind::Val | Kind::Class if sym.flags.has(OBJECT) => self.path_shown_as_dotty(t, s),
            kind => !kind.is_term(),
        }
    }

    /// Whether `show_user` shows `part`, a reference to class, type or object `sym`, as dotty's
    /// messages do: by its name alone, through objects from the root package, or a `java` or
    /// `javax` class by its full name.
    fn path_shown_as_dotty(&mut self, part: TypeId, sym: SymbolId) -> bool {
        let text = self.u.show_user(part);
        if !text.strip_suffix(".type").unwrap_or(&text).contains('.') {
            return true;
        }
        let mut owner = self.u.symbol(sym).owner;
        while let Some(o) = owner {
            let s = self.u.symbol(o);
            match s.kind {
                Kind::Package => {
                    return o == self.u.root() || is_jdk_full_name(&self.u.full_name(sym), &text);
                }
                Kind::Class if s.flags.has(OBJECT) => owner = s.owner,
                _ => return false,
            }
        }
        false
    }

    /// `t` as dotty's messages show it with `show_message`, if each part of it is concrete and
    /// a class or type in a package or through objects from one, and it is not a singleton.
    pub fn message_text(&mut self, t: TypeId) -> Option<String> {
        self.message_text_named(t, false)
    }

    /// Shows types `types` as dotty's `implicitNotFound` texts do: as `message_text`, also
    /// classes local to a method or value (`Unknown`, `A.this.B`, `a.B`); `None` if two of the
    /// classes or types shown are distinct and share a name, which dotty marks `Box²`.
    pub fn local_message_texts(&mut self, types: &[TypeId]) -> Option<Vec<String>> {
        let texts = types.iter().map(|&t| self.message_text_named(t, true)).collect::<Option<Vec<_>>>()?;
        let mut shown: Vec<SymbolId> = Vec::new();
        for &t in types {
            for part in self.type_parts(t) {
                let Some(s) = self.named_symbol(part) else { continue };
                let name = &self.u.symbol(s).name;
                if shown.iter().any(|&o| o != s && self.u.symbol(o).name == *name) {
                    return None;
                }
                shown.push(s);
            }
        }
        Some(texts)
    }

    /// `message_text`, with classes local to a method or value if `local`.
    fn message_text_named(&mut self, t: TypeId, local: bool) -> Option<String> {
        if matches!(self.u.ty(t), Type::This(_) | Type::TermRef(..)) || self.term_symbol(t).is_some() {
            return None;
        }
        for part in self.type_parts(t) {
            let singleton = matches!(self.u.ty(part), Type::Constant(..) | Type::Str(_));
            let combined = matches!(self.u.ty(part), Type::And(..) | Type::Or(..));
            let concrete = combined || is_concrete_part(self.u, part);
            if singleton || !concrete || !self.named_in_message(part, local) {
                return None;
            }
        }
        let text = self.u.show_message(t);
        let plain = !text.replace("?=>", "").contains(['<', '?']);
        (plain && text.len() <= MAX_ONE_LINE).then_some(text)
    }

    /// Whether type reference `part` is to a class or type owned by a package or through objects
    /// by one, or to another symbol.
    pub fn statically_named(&mut self, part: TypeId) -> bool {
        self.named_in_message(part, false)
    }

    /// `statically_named`, also true for a class or type owned by a method or value, directly or
    /// through objects, or through classes as `C.this.D`, if `local`.
    fn named_in_message(&mut self, part: TypeId, local: bool) -> bool {
        let sym = match *self.u.ty(part) {
            Type::Sym(_, s) => s,
            Type::TypeRef(p, n) => match self.u.resolve(p, n, true) {
                Some(s) => s,
                None => return false,
            },
            _ => return true,
        };
        if !matches!(self.u.symbol(sym).kind, Kind::Class | Kind::Type) {
            return true;
        }
        let prefix = match *self.u.ty(part) {
            Type::Sym(p, _) => p,
            Type::TypeRef(p, _) => Some(p),
            _ => None,
        };
        let projected = prefix.is_some_and(|p| !matches!(self.u.ty(p), Type::This(_) | Type::NoPrefix));
        let mut through_class = false;
        let mut owner = self.u.symbol(sym).owner;
        while let Some(o) = owner {
            let s = self.u.symbol(o);
            match s.kind {
                Kind::Package => return !through_class,
                Kind::Class if s.flags.has(OBJECT) => owner = s.owner,
                Kind::Class if local && !projected => (through_class, owner) = (true, s.owner),
                kind => return local && kind.is_term(),
            }
        }
        false
    }

    /// The class or type type reference `part` refers to; `None` for another part or symbol.
    fn named_symbol(&mut self, part: TypeId) -> Option<SymbolId> {
        let sym = match *self.u.ty(part) {
            Type::Sym(_, s) => s,
            Type::TypeRef(p, n) => self.u.resolve(p, n, true)?,
            _ => return None,
        };
        matches!(self.u.symbol(sym).kind, Kind::Class | Kind::Type).then_some(sym)
    }
}

/// Whether `text` is `full`, the full name of a class of a `java` or `javax` package.
fn is_jdk_full_name(full: &str, text: &str) -> bool {
    text == full && (full.starts_with("java.") || full.starts_with("javax."))
}

/// Whether type `part` is a class, an alias, a package, an object, `this` or a constant, applied
/// or not.
pub fn is_concrete_part(u: &mut Universe, part: TypeId) -> bool {
    let sym = match *u.ty(part) {
        Type::Sym(_, s) => s,
        Type::TypeRef(p, n) => match u.resolve(p, n, true) {
            Some(s) => s,
            None => return false,
        },
        Type::TermRef(p, n) => match u.resolve(p, n, false) {
            Some(s) if matches!(u.symbol(s).kind, Kind::Package | Kind::Val) => s,
            _ => return false,
        },
        Type::Applied(..) | Type::Package(_) | Type::This(_) | Type::NoPrefix => return true,
        Type::Constant(..) | Type::Str(_) => return true,
        _ => return false,
    };
    match u.symbol(sym).kind {
        Kind::Class | Kind::Package => true,
        Kind::Val => u.symbol(sym).flags.has(OBJECT),
        Kind::Type => {
            let info = u.info(sym);
            !u.symbol(sym).flags.has(OPAQUE) && u.bounds(info).is_none()
        }
        _ => false,
    }
}
