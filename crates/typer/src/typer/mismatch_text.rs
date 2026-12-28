//! The found and required types of a type mismatch as dotty's message shows them, `List[Int]`,
//! where `show_user` shows them so and no `where` clause would follow.

use super::Typer;
use super::shown_types::is_concrete_part;
use rustc_hash::FxHashMap;
use tasty::tags::OBJECT;
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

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
        self.mentions_bounded_param_but(types, &[])
    }

    /// Tells what `mentions_bounded_param` tells, not counting the type parameters `explained`.
    pub fn mentions_bounded_param_but(&mut self, types: &[TypeId], explained: &[SymbolId]) -> bool {
        let b = self.u.defn();
        for &t in types {
            for part in self.type_parts(t) {
                let Type::Sym(_, s) = *self.u.ty(part) else { continue };
                if self.u.symbol(s).kind != Kind::TypeParam || explained.contains(&s) {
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
    pub fn is_method_type_param(&mut self, part: TypeId) -> bool {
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
        term_symbol(self.u, t)
    }

    /// Shows found type `t` of widened type `widened` as `show_user` does, a reference to a value
    /// `(p : T)`, `(p : (1 : Int))` for a value of a constant type, and to a method by its result
    /// type as dotty's message does.
    pub fn shown_found(&mut self, t: TypeId, widened: TypeId) -> String {
        let shown = self.u.show_user(t);
        match (shown.strip_suffix(".type"), self.term_symbol(t)) {
            (Some(_), Some(s)) if self.u.symbol(s).kind == Kind::Def => self.u.show_user(widened),
            (Some(path), Some(s)) => {
                let info = self.u.info(s);
                let constant = matches!(self.u.ty(info), Type::Constant(..) | Type::Str(_));
                let underlying = constant.then(|| self.found_text(info)).flatten();
                format!("({path} : {})", underlying.unwrap_or_else(|| self.u.show_user(widened)))
            }
            _ => shown,
        }
    }
}

/// The non-module term singleton `t` refers to.
pub fn term_symbol(u: &mut Universe, t: TypeId) -> Option<SymbolId> {
    let s = match *u.ty(t) {
        Type::Sym(_, s) => s,
        Type::TermRef(p, n) => u.resolve(p, n, false)?,
        _ => return None,
    };
    let sym = u.symbol(s);
    (sym.kind.is_term() && !sym.flags.has(OBJECT)).then_some(s)
}
