// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! The check that the classes of the paths in an inferred type have the members it selects.

use crate::typer::Typer;
use syntax::ast::Span;
use tasty::{SymbolId, Type, TypeId, Universe};

/// A selection in a type: the type itself, its prefix and its member.
struct Selection {
    tpe: TypeId,
    prefix: TypeId,
    member: SymbolId,
}

/// Adds to `out` each selection in `t`, but for the parts of static references and annotations
/// (dotty's `foreachPart` with `StopAt.Static`).
fn add_selections(u: &Universe, t: TypeId, out: &mut Vec<Selection>) {
    match *u.ty(t) {
        Type::Sym(Some(_), s) if u.is_static_symbol(s) => return,
        Type::Sym(Some(prefix), member) => out.push(Selection { tpe: t, prefix, member }),
        _ => {}
    }
    u.parts(t).for_each(|part| add_selections(u, part, out));
}

impl Typer<'_> {
    /// Reports the members that the inferred type `tpe` of `sym` selects on a path whose class
    /// lacks them, as `a.A` for `a: Nothing`, which leaves an error type (dotty's
    /// `checkMembersOK`). Paths of refined, union and intersection types are not checked.
    pub fn check_members_ok(&mut self, sym: SymbolId, tpe: TypeId) -> TypeId {
        let mut selections = Vec::new();
        add_selections(self.u, tpe, &mut selections);
        for s in selections {
            if self.u.is_value_path(s.prefix) && !self.path_has_member(s.prefix, s.member) {
                let (shown, whole) = (self.u.show_user(s.tpe), self.u.show_user(tpe));
                let span = self.syms.def_trees.get(&sym).map_or(Span::NONE, |&d| self.ast.span(d));
                self.error_at(span, format!("{shown} is not defined in inferred type {whole}"));
                return self.u.intern_type(Type::Error);
            }
        }
        tpe
    }

    /// Whether the class of path `prefix`, if its type is a plain class type, derives from the
    /// owner of `member`.
    fn path_has_member(&mut self, prefix: TypeId, member: SymbolId) -> bool {
        let widened = self.u.widen(prefix);
        let widened = self.u.dealias(widened);
        let plain = match *self.u.ty(widened) {
            Type::Applied(tycon, _) => self.u.sym_of(tycon),
            _ => self.u.sym_of(widened),
        };
        let (Some(class), Some(owner)) = (plain.filter(|&c| self.u.is_class(c)), self.u.symbol(member).owner)
        else {
            return true;
        };
        self.u.derives_from(class, owner)
    }
}
