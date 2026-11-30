//! The found and required types of a type mismatch as dotty's message shows them, `(1 : Int)`,
//! `(x : Int)`, `List[Int]`, where `show_user` shows them so and no `where` clause would follow.

use super::Typer;
use super::shown_types::is_concrete_part;
use rustc_hash::FxHashMap;
use syntax::ast::flags as f;
use tasty::tags::OBJECT;
use tasty::{Const, Kind, SymbolId, Type, TypeId, constant};

impl Typer<'_> {
    /// Whether no two of the classes and type definitions `types` mention share a name, which
    /// dotty's message would tell apart with a `where` clause.
    pub fn distinct_names(&mut self, types: &[TypeId]) -> bool {
        let mut seen: FxHashMap<String, SymbolId> = FxHashMap::default();
        for &t in types {
            for part in self.type_parts(t) {
                let sym = match *self.u.ty(part) {
                    Type::Sym(_, s) => Some(s),
                    Type::TypeRef(p, n) => self.u.resolve(p, n, true),
                    _ => None,
                };
                let Some(s) = sym.filter(|&s| !self.u.symbol(s).kind.is_term()) else { continue };
                let name = self.u.symbol(s).name.clone();
                if *seen.entry(name).or_insert(s) != s {
                    return false;
                }
            }
        }
        true
    }

    /// Whether `types` mention a type parameter with bounds other than `>: Nothing <: Any`, which
    /// dotty's message explains in a `where` clause in the body of a method, as `U` in
    /// `def k[U <: Int](u: U): String = u`.
    pub fn mentions_bounded_param(&mut self, types: &[TypeId]) -> bool {
        let b = self.u.defn();
        for &t in types {
            for part in self.type_parts(t) {
                let Type::Sym(_, s) = *self.u.ty(part) else { continue };
                if self.u.symbol(s).kind != Kind::TypeParam {
                    continue;
                }
                let info = self.u.info(s);
                let Type::Bounds(lo, hi) = *self.u.ty(info) else { return true };
                let (lo, hi) = (self.u.dealias(lo), self.u.dealias(hi));
                if self.types().direct_class(lo) != Some(b.nothing)
                    || self.types().direct_class(hi) != Some(b.any)
                {
                    return true;
                }
            }
        }
        false
    }

    /// `t` as dotty's message shows it, if `show_user` shows it so and it is not a singleton.
    pub fn plain_text(&mut self, t: TypeId) -> Option<String> {
        self.plain_text_with(t, false)
    }

    /// `t` as `plain_text` shows it, a type parameter of a method by its name if `method_params`.
    pub fn plain_text_with(&mut self, t: TypeId, method_params: bool) -> Option<String> {
        if matches!(self.u.ty(t), Type::This(_) | Type::TermRef(..)) || self.term_symbol(t).is_some() {
            return None;
        }
        for part in self.type_parts(t) {
            if method_params && self.is_method_type_param(part) {
                continue;
            }
            let singleton = matches!(self.u.ty(part), Type::Constant(..) | Type::Str(_));
            if singleton || !is_concrete_part(self.u, part) || !self.shown_as_dotty(part) {
                return None;
            }
        }
        Some(self.u.show_user(t)).filter(|text| !text.contains(['<', '?']))
    }

    /// Whether `part` refers to a type parameter of a method.
    fn is_method_type_param(&mut self, part: TypeId) -> bool {
        let Type::Sym(_, s) = *self.u.ty(part) else { return false };
        let owner = self.u.symbol(s).owner;
        self.u.symbol(s).kind == Kind::TypeParam && owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Def)
    }

    /// `t` as dotty's message shows it, as `plain_text` does, or a reference to a class of a
    /// Scala 2 library without type parameters by its full name, which dotty prints through its
    /// package's `this` (`scala.scalajs.js.Dynamic`).
    pub fn class_or_plain_text(&mut self, t: TypeId) -> Option<String> {
        if let Some(text) = self.plain_text(t) {
            return Some(text);
        }
        let Type::Sym(_, c) = *self.u.ty(t) else { return None };
        let plain_class = self.u.symbol(c).kind == Kind::Class && self.u.type_params(c).is_empty();
        let in_package = self.u.symbol(c).owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Package);
        (plain_class && in_package && self.u.is_scala2(c)).then(|| self.u.full_name(c))
    }

    /// The non-module term singleton `t` refers to.
    pub fn term_symbol(&mut self, t: TypeId) -> Option<SymbolId> {
        let s = match *self.u.ty(t) {
            Type::Sym(_, s) => s,
            Type::TermRef(p, n) => self.u.resolve(p, n, false)?,
            _ => return None,
        };
        let sym = self.u.symbol(s);
        (sym.kind.is_term() && !sym.flags.has(OBJECT)).then_some(s)
    }

    /// Found type `t` as dotty's message shows it: a constant or a reference to a value with its
    /// type, `(1 : Int)`, `(x : Int)`, else as `plain_text` does.
    pub fn found_text(&mut self, t: TypeId) -> Option<String> {
        let widened = self.u.widen(t);
        let literal = match *self.u.ty(t) {
            Type::Str(s) => format!("\"{}\"", plain_chars(self.u.name(s))?),
            Type::Constant(tag, bits) => match constant(tag, bits)? {
                Const::Bool(b) => b.to_string(),
                Const::Char(c) => format!("'{}'", plain_chars(&c.to_string())?),
                Const::Int(n) => n.to_string(),
                Const::Long(n) => format!("{n}L"),
                Const::Float(_) => format!("{}f", self.u.show_user(t)),
                Const::Double(_) => format!("{}d", self.u.show_user(t)),
                _ => return None,
            },
            Type::This(class) => self.this_path(class)?,
            _ => match self.term_symbol(t) {
                Some(s) if self.u.symbol(s).kind == Kind::Def => return self.plain_text(widened),
                Some(s) => self.singleton_path(t, s)?,
                None => return self.plain_text(t),
            },
        };
        Some(format!("({literal} : {})", self.plain_text(widened)?))
    }

    /// Shows found type `t` of widened type `widened` as `show_user` does, a reference to a value
    /// `(p : T)` and to a method by its result type as dotty's message does.
    pub fn shown_found(&mut self, t: TypeId, widened: TypeId) -> String {
        let shown = self.u.show_user(t);
        match (shown.strip_suffix(".type"), self.term_symbol(t)) {
            (Some(_), Some(s)) if self.u.symbol(s).kind == Kind::Def => self.u.show_user(widened),
            (Some(path), Some(_)) => format!("({path} : {})", self.u.show_user(widened)),
            _ => shown,
        }
    }

    /// The path dotty shows for a reference `t` to value or parameter `s` whose type is not a
    /// singleton nor refined by a pattern: `x` if local or of a REPL line, `O.x` or `C.this.x` for
    /// a member of a top-level object or class.
    fn singleton_path(&mut self, t: TypeId, s: SymbolId) -> Option<String> {
        let info = self.u.info(s);
        let info_singleton = matches!(self.u.ty(info), Type::Constant(..) | Type::Str(_) | Type::This(_))
            || self.term_symbol(info).is_some();
        let flags = self.syms.flags.get(&s).copied().unwrap_or_default();
        let pattern_bound = flags.is(f::CASE) && !flags.is(f::ENUM);
        if info_singleton || pattern_bound || !matches!(self.u.symbol(s).kind, Kind::Val | Kind::Param) {
            return None;
        }
        let owner = self.u.symbol(s).owner?;
        let name = self.u.symbol(s).name.clone();
        let o = self.u.symbol(owner);
        let top = o.kind == Kind::Class && o.owner == Some(self.u.root());
        let path = match o.kind {
            k if k.is_term() => name,
            _ if top && o.name.starts_with(names::nme::REPL_SESSION_LINE) => name,
            _ if top && !o.name.contains('$') => format!("{}.this.{name}", o.name),
            _ if top && o.flags.has(OBJECT) => format!("{}.{name}", tasty::module_name(&o.name)?),
            _ => return None,
        };
        (self.u.show_user(t) == format!("{path}.type")).then_some(path)
    }

    /// `C.this` for the `this` of class reference `class`, a named class that is not an object and
    /// has no type parameters.
    fn this_path(&mut self, class: TypeId) -> Option<String> {
        let c = self.types().direct_class(class)?;
        let name = self.u.symbol(c).name.clone();
        if self.u.symbol(c).flags.has(OBJECT) || !self.u.type_params(c).is_empty() || name.contains('$') {
            return None;
        }
        Some(format!("{name}.this"))
    }
}

/// `s` if dotty's printer shows its characters unescaped.
fn plain_chars(s: &str) -> Option<&str> {
    s.chars().all(|c| !c.is_control() && !matches!(c, '"' | '\'' | '\\')).then_some(s)
}
