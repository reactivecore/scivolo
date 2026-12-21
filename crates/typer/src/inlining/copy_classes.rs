// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeTypeMap.scala
//   compiler/src/dotty/tools/dotc/core/Symbols.scala
//! Fresh copies of local classes and type aliases in copied trees: the class with its members,
//! its parents and self type mapped (dotty's `mapSymbols` for classes).

use super::copy::Hook;
use super::{Inlining, Unsupported};
use crate::tpd::TreeTypeMap;
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::FxHashMap;
use tasty::tags::{OBJECT, PARAMsetter};
use tasty::{Kind, SymbolId, Type, TypeId, Universe};

impl<'a> Inlining<'a> {
    /// The fresh symbol of `s` and, for a method, those of its type parameters, for a class,
    /// those of its members, recursively, added to `made`, their types not yet set.
    pub fn declared_fresh_with_members(
        &mut self,
        m: &mut TreeTypeMap,
        s: SymbolId,
        made: &mut Vec<(SymbolId, SymbolId)>,
    ) {
        made.push((s, self.declared_fresh(m, s)));
        if self.u.symbol(s).kind == Kind::Def {
            for p in self.u.type_params(s) {
                if !m.syms.contains_key(&p) {
                    made.push((p, self.declared_fresh(m, p)));
                }
            }
        }
        if self.u.symbol(s).kind != Kind::Class {
            return;
        }
        m.classes = true;
        for d in self.u.symbol(s).decls.clone() {
            if !m.syms.contains_key(&d) {
                self.declared_fresh_with_members(m, d, made);
            }
        }
    }

    /// Completes fresh symbol `n` of `s`: a class's parents and self type, else its type, mapped
    /// through `m`, whether it is abstract, and its annotation classes.
    pub fn complete_fresh(&mut self, m: &TreeTypeMap, s: SymbolId, n: SymbolId) {
        if self.u.symbol(s).kind == Kind::Class {
            let parents = self.u.parents(s).into_iter().map(|p| self.map_type(m, p)).collect();
            self.u.set_parents(n, parents);
            if let Some(t) = self.u.given_self_type(s) {
                let t = self.map_type(m, t);
                self.u.set_self_type(n, t);
            }
            if let Some(kind) = self.tpd.anon_mirror(s) {
                self.tpd.mark_anon_mirror(n, kind);
            }
        } else {
            let info = self.u.info(s);
            let info = self.map_type(m, info);
            self.u.set_info(n, info);
        }
        if self.u.is_deferred(s) || is_library_deferred(self.u, s) {
            self.u.set_deferred(n, true);
        }
        for c in self.u.annotations(s).to_vec() {
            self.u.annotate(n, c);
            for args in self.u.annotation_args(s, c).to_vec() {
                self.u.annotate_args(n, c, args);
            }
        }
    }

    /// Gives each fresh symbol of `made` the annotations of its original copied through `m` and
    /// `hook`.
    pub fn copy_annotations(
        &mut self,
        m: &mut TreeTypeMap,
        made: &[(SymbolId, SymbolId)],
        hook: &mut Hook<'_, 'a>,
    ) -> Result<(), Unsupported> {
        for &(s, n) in made {
            for annot in self.tpd.annotations(s).to_vec() {
                let copy = self.copy(m, annot, hook)?;
                self.tpd.annotate(n, copy);
            }
            if let Some(annots) = self.tpd.quote_annotations(s).map(<[TNodeId]>::to_vec) {
                let copies = annots.into_iter().map(|a| self.copy(m, a, hook)).collect::<Result<_, _>>()?;
                self.tpd.set_quote_annotations(n, copies);
            }
        }
        Ok(())
    }

    /// The tree to copy for template `t` of a class in a quote, if the synthetic members were
    /// added to it: the template as the typer gave it, followed by the parents the synthetic
    /// members added, except for an anonymous mirror, and again by those at the class's name
    /// (dotty's `PostTyper` adds them again to the body it keeps to inline, but for an anonymous
    /// mirror; then `parentTrees` adds those of the class's type the copy lacks).
    pub fn typer_template(&mut self, t: TNodeId) -> Option<T> {
        let kept = self.tpd.typer_template(t)?;
        let (name, anon_mirror) = (kept.name, kept.anon_mirror);
        let T::Template { constr, parents, self_, body } = kept.tree else { return None };
        let T::Template { parents: now, .. } = *self.tpd.tree(t) else { return None };
        let typer = self.tpd.items(parents).to_vec();
        let added: Vec<TNodeId> =
            self.tpd.items(now).iter().filter(|p| !typer.contains(p)).copied().collect();
        let mut all = if anon_mirror { typer } else { [typer, added.clone()].concat() };
        for p in added {
            let tpe = self.tpd.get(p).tpe;
            all.push(self.tpd.node(T::TypeTree { inferred: false }, name, tpe, None));
        }
        let parents = self.tpd.list(&all);
        Some(T::Template { constr, parents, self_, body })
    }

    /// Makes `copy` of `t` pickle as dotty's copy (`TreeTypeMap`): a module value's `new` apart
    /// from its type tree; the qualifier `C` of `C.this` of a copied class without a position.
    pub fn as_dotty_copy(&mut self, t: TNodeId, copy: TNodeId) {
        match *self.tpd.tree(copy) {
            T::This { qual } if self.tpd.sym(copy) != self.tpd.sym(t) => {
                self.tpd.mark_unpositioned_qual(qual)
            }
            T::ValDef { tpt, .. }
                if self.tpd.sym(copy).is_some_and(|s| self.u.symbol(s).flags.has(OBJECT)) =>
            {
                self.tpd.mark_unshared_module(tpt);
            }
            _ => {}
        }
    }

    /// The owner of the children of `t`, owned by `owner`, when retyped, and the class enclosing
    /// them: the definition `t` is, the class if `t` defines one.
    pub fn owners_within(&self, t: TNodeId, owner: SymbolId) -> (SymbolId, Option<SymbolId>) {
        let inner = match self.tpd.tree(t) {
            T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } | T::Template { .. } => {
                self.tpd.sym(t).unwrap_or(owner)
            }
            _ => owner,
        };
        match matches!(self.tpd.tree(t), T::TypeDef { .. }) && self.u.symbol(inner).kind == Kind::Class {
            true => (inner, Some(inner)),
            false => (inner, self.enclosing_class),
        }
    }
}

/// `t` with the members of copied classes selected through a prefix renamed to their copies.
pub fn rename_members(u: &mut Universe, syms: &FxHashMap<SymbolId, SymbolId>, t: TypeId) -> TypeId {
    u.map_type(t, &mut |u, part| match u.sym_ref(part) {
        Some((Some(p), s)) if syms.contains_key(&s) => {
            let p = rename_members(u, syms, p);
            Some(u.intern_type(Type::Sym(Some(p), syms[&s])))
        }
        _ => None,
    })
}

/// Whether `s`, a member of a class of the library, has no body: a method or value without a
/// right-hand side in its TASTy but a class parameter's accessor (dotty's `Deferred` on unpickling).
fn is_library_deferred(u: &Universe, s: SymbolId) -> bool {
    let sym = u.symbol(s);
    sym.tree.is_some()
        && matches!(sym.kind, Kind::Def | Kind::Val)
        && sym.owner.is_some_and(|o| u.symbol(o).kind == Kind::Class)
        && !sym.flags.has(PARAMsetter)
        && u.body(s).is_none()
}
