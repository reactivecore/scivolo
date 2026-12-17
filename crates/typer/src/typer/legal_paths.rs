// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/CheckRealizable.scala
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//! Paths that may not prefix a type, and SAM types a closure may not implement (dotty's
//! `checkRealizable` as `PostTyper` runs it).

use super::Typer;
use crate::tpd::{self, TNodeId, Tpd, Tree as T, Walk};
use std::ops::ControlFlow;
use tasty::tags::{FINAL, LAZY, MUTABLE, OBJECT, PRIVATE};
use tasty::{Kind, SymbolId, Type, TypeId};

/// What a path or a SAM type is checked as.
#[derive(Clone, Copy)]
enum Checked {
    Path,
    Sam,
}

impl Typer<'_> {
    /// Reports each prefix of a type selection, singleton type and SAM type of a closure in unit
    /// `root` that is not realizable: `a.T` for a lazy value `a` that is not final, `E#V` for a
    /// type parameter `E`, a closure of `SAM { type T = String }` where `SAM` bounds `T` below by
    /// `Int`, `(U & L)#M` where `U` and `L` bound `M` by `String` and `Int` (dotty's
    /// `checkRealizable`).
    pub fn check_legal_paths(&mut self, root: TNodeId) {
        let mut found: Vec<(TNodeId, Checked, TNodeId)> = Vec::new();
        let mut enter = |tpd: &mut Tpd, t: TNodeId, _| {
            match *tpd.tree(t) {
                T::Select { qualifier, .. } if tpd.is_type_tree(t) => {
                    found.push((qualifier, Checked::Path, qualifier))
                }
                T::SingletonTypeTree { reference } => found.push((reference, Checked::Path, reference)),
                T::Closure { tpt: Some(tpt), .. } => found.push((tpt, Checked::Sam, t)),
                _ => {}
            }
            Walk::Children
        };
        let mut leave = |_: &mut Tpd, _: TNodeId, _| ControlFlow::Continue(());
        let owner = self.u.root();
        tpd::traverse_up(&mut self.tpd, root, owner, &mut enter, &mut leave);
        for (tree, checked, at) in found {
            let Some(tpe) = self.tpd.get(tree).tpe else { continue };
            let (problem, what) = match checked {
                Checked::Path => (self.path_problem(tpe), "path"),
                Checked::Sam => (self.bounds_problem(tpe), "SAM type"),
            };
            if let Some(why) = problem {
                let msg = format!("{} is not a legal {what}\nsince it{why}", self.u.show_user(tpe));
                self.error_at(self.tpd.span(at), msg);
            }
        }
    }

    /// Reports stable import or export path `path` if it is not realizable, as `import a.x` of a
    /// lazy value `a` that is not final (dotty's `checkLegalImportOrExportPath` after
    /// `checkStable`).
    pub fn check_realizable_path(&mut self, path: TNodeId) {
        let Some(tpe) = self.tpd.get(path).tpe else { return };
        if let Some(why) = self.path_problem(tpe) {
            let msg = format!("{} is not a legal path\nsince it{why}", self.u.show_user(tpe));
            self.error_at(self.tpd.span(path), msg);
        }
    }

    /// Why `tpe`, the prefix of a type, is not realizable, `None` if it is or this check cannot
    /// tell; records the values on the path as used as paths (dotty's `realizability`, which
    /// flags them `StableRealizable`).
    fn path_problem(&mut self, tpe: TypeId) -> Option<String> {
        let mut t = tpe;
        loop {
            let (prefix, s) = match *self.u.ty(t) {
                Type::Sym(prefix, s) if self.u.symbol(s).kind.is_term() => (prefix, s),
                Type::TermRef(prefix, _) => (Some(prefix), self.u.resolve_ref(t)?),
                Type::This(_) | Type::Constant(..) | Type::Str(_) | Type::Skolem(..) => return None,
                _ if t == tpe => {
                    if !self.is_concrete_type(t) {
                        return Some(" is not a concrete type".to_owned());
                    }
                    return self.underlying_problem(t);
                }
                _ => return None,
            };
            let (flags, kind) = (self.u.symbol(s).flags, self.u.symbol(s).kind);
            if flags.has(LAZY) && !flags.has(OBJECT) {
                let info = self.u.info(s);
                if self.u.is_singleton(info) && self.path_problem(info).is_none() {
                    self.u.note_stable_path(s);
                    return None;
                }
                if !self.is_effectively_final(s) {
                    return Some(format!(" refers to nonfinal lazy value {}", self.u.symbol(s).name));
                }
                if !self.u.is_singleton(info) && !self.is_concrete_type(info) {
                    let shown = self.u.show_user(t);
                    return Some(format!("s underlying type {shown} is not a concrete type"));
                }
                if let Some(why) = self.underlying_problem(info) {
                    let shown = self.u.show_user(t);
                    return Some(format!("s underlying type {shown}{why}"));
                }
                self.u.note_stable_path(s);
            } else if matches!(kind, Kind::Val | Kind::Param) && !flags.has(MUTABLE) {
                self.u.note_stable_path(s);
            } else if !matches!(kind, Kind::Val | Kind::Param) && !self.u.is_module(s) {
                return None;
            }
            t = prefix?;
        }
    }

    /// Why SAM type `tpe` is not realizable: a type member it refines has a lower bound that does
    /// not conform to its upper bound where refinement and class meet (dotty's `boundsRealizability`
    /// for the refined members).
    fn bounds_problem(&mut self, tpe: TypeId) -> Option<String> {
        let mut refinements = Vec::new();
        let mut t = tpe;
        while let Type::Refined(parent, name, info) = *self.u.ty(t) {
            refinements.push((name, info));
            t = parent;
        }
        let cls = self.u.class_symbol(t)?;
        for (name, info) in refinements {
            let Some(&member) = self.u.member(cls, name).first() else { continue };
            let name = self.u.name(name).to_owned();
            if self.u.symbol(member).kind != Kind::Type {
                continue;
            }
            let declared = self.u.member_info(t, member);
            let (Some((lo_d, hi_d)), Some((lo_r, hi_r))) =
                (self.type_bounds(declared), self.type_bounds(info))
            else {
                continue;
            };
            if self.u.is_subtype(lo_d, hi_r) && self.u.is_subtype(lo_r, hi_d) {
                continue;
            }
            let lo = self.shown_join(lo_d, lo_r, "|");
            let hi = self.shown_join(hi_r, hi_d, "&");
            return Some(format!(
                " has a member {name} with possibly conflicting bounds {lo} <: ... <: {hi}"
            ));
        }
        None
    }

    /// Determines the bounds of type member info `t`, an alias's both its aliased type.
    pub fn type_bounds(&self, t: TypeId) -> Option<(TypeId, TypeId)> {
        self.u.bounds(t).or_else(|| self.u.type_alias(t).map(|a| (a, a)))
    }

    /// `a op b` shown, or only the wider of them for `|`, the narrower for `&`.
    fn shown_join(&mut self, a: TypeId, b: TypeId, op: &str) -> String {
        let union = op == "|";
        if self.u.is_subtype(a, b) {
            return self.u.show_user(if union { b } else { a });
        }
        if self.u.is_subtype(b, a) {
            return self.u.show_user(if union { a } else { b });
        }
        format!("{} {op} {}", self.u.show_user(a), self.u.show_user(b))
    }

    /// Whether type `t` is no type parameter or abstract type, nor applies one (dotty's
    /// `isConcrete`, without its look at the members of a class type).
    fn is_concrete_type(&mut self, t: TypeId) -> bool {
        let t = self.u.dealias(t);
        let tycon = self.u.applied(t).map_or(t, |(tycon, _)| tycon);
        !self.is_abstract_type(tycon)
    }

    /// Whether member `s` cannot be overridden: final, private, of a final class or object, or
    /// local (dotty's `isEffectivelyFinal`).
    fn is_effectively_final(&mut self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        if sym.flags.has(FINAL) || sym.flags.has(PRIVATE) {
            return true;
        }
        let Some(owner) = sym.owner else { return true };
        if !self.u.is_class(owner) {
            return true;
        }
        let flags = self.u.symbol(owner).flags;
        flags.has(FINAL) || flags.has(OBJECT)
    }
}
