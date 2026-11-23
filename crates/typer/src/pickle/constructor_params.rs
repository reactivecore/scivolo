// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Desugar.scala
//! The parameters an implicit class's conversion method and a secondary constructor share with
//! the class's primary constructor.

use super::TreePickler;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use tasty::tags::IMPLICIT;
use tasty::{Kind, SymbolId, Type};

impl TreePickler<'_> {
    /// Shares the type trees of the parameters `clauses` of method `m` with those of its class's
    /// primary constructor, one tree in dotty's `desugar.classDef` (`joinParams(constrTparams,
    /// ...)`), typed once (`Namer.typedAheadType`): the type and value parameters of an implicit
    /// class's conversion method, the type parameters of a secondary constructor.
    pub fn share_constructor_params(&mut self, m: SymbolId, clauses: &[Vec<TNodeId>]) {
        let (primary, values) = match self.wrapped_constructor(m) {
            Some(ctor) => (ctor, true),
            None => match self.primary_of_secondary(m) {
                Some(ctor) => (ctor, false),
                None => return,
            },
        };
        let params: Vec<TNodeId> = clauses.iter().flatten().copied().collect();
        let types: Vec<TNodeId> = (params.iter())
            .filter_map(|&p| if let T::TypeDef { rhs, .. } = *self.tpd.tree(p) { Some(rhs) } else { None })
            .collect();
        let firsts = self.params_of(primary, true);
        self.share_all(firsts, types);
        if values {
            let tpts: Vec<TNodeId> = (params.iter())
                .filter_map(|&p| if let T::ValDef { tpt, .. } = *self.tpd.tree(p) { Some(tpt) } else { None })
                .collect();
            let firsts = self.params_of(primary, false);
            self.share_all(firsts, tpts);
        }
    }

    /// Shares the type arguments of the `new` in right-hand side `rhs` of method `m`, if it is an
    /// implicit class's conversion method, with those of its result type tree `tpt`: one tree in
    /// dotty's `desugar.classDef` (`classTypeRef`).
    pub fn share_wrapper_result(&mut self, m: SymbolId, tpt: TNodeId, rhs: Option<TNodeId>) {
        let (Some(mut fun), Some(_)) = (rhs, self.wrapped_constructor(m)) else { return };
        while let T::Apply { fun: f, .. } = *self.tpd.tree(fun) {
            fun = f;
        }
        let (T::TypeApply { args, .. }, T::AppliedTypeTree { args: firsts, .. }) =
            (self.tpd.tree(fun), self.tpd.tree(tpt))
        else {
            return;
        };
        let (args, firsts) = (self.tpd.items(*args).to_vec(), self.tpd.items(*firsts).to_vec());
        if args.len() == firsts.len() {
            for (first, arg) in firsts.into_iter().zip(args) {
                self.share_same_types(first, arg);
            }
        }
    }

    /// Shares each type tree of `trees` with that of the parameter of `firsts` at its place.
    fn share_all(&mut self, firsts: Vec<SymbolId>, trees: Vec<TNodeId>) {
        if firsts.len() != trees.len() {
            return;
        }
        for (first, tree) in firsts.into_iter().zip(trees) {
            if let Some(&of) = self.param_tpts.get(&first) {
                self.share_same_types(of, tree);
            }
        }
    }

    /// Shares type tree `copy` with `first`, two typings of one tree, where it has the same span
    /// and type, else its children with `first`'s: the parts that name the method's own type
    /// parameters are its own.
    fn share_same_types(&mut self, first: TNodeId, copy: TNodeId) {
        if self.tpd.span(first) != self.tpd.span(copy) {
            return;
        }
        if self.tpd.get(first).tpe == self.tpd.get(copy).tpe {
            return self.share_unhealed(first, copy);
        }
        let (a, b) = (self.tpd.children(first), self.tpd.children(copy));
        if a.len() == b.len() {
            for (f, c) in a.into_iter().zip(b) {
                self.share_same_types(f, c);
            }
        }
    }

    /// The primary constructor of the implicit class whose conversion method is `m`, if it is
    /// one: an implicit method beside an implicit class of its name, returning the class.
    pub fn wrapped_constructor(&mut self, m: SymbolId) -> Option<SymbolId> {
        let sym = self.u.symbol(m);
        if sym.kind != Kind::Def || !sym.flags.has(IMPLICIT) {
            return None;
        }
        let (owner, name) = (sym.owner?, sym.name.clone());
        let info = self.u.info(m);
        let result = self.u.result_type(info);
        let class = self.u.class_symbol(result)?;
        let c = self.u.symbol(class);
        if c.owner != Some(owner) || c.name != name || !c.flags.has(IMPLICIT) {
            return None;
        }
        self.u.decls_named(class, nme::CONSTRUCTOR).first().copied()
    }

    /// The primary constructor of the class of `m`, if `m` is a secondary constructor.
    fn primary_of_secondary(&mut self, m: SymbolId) -> Option<SymbolId> {
        let class = self.u.symbol(m).owner.filter(|_| self.u.is_constructor(m))?;
        self.u.decls_named(class, nme::CONSTRUCTOR).first().copied().filter(|&p| p != m)
    }

    /// The type parameters of method `m` if `types`, else its value parameters, pickled before,
    /// in order.
    fn params_of(&mut self, m: SymbolId, types: bool) -> Vec<SymbolId> {
        let mut t = self.u.info(m);
        let mut out = Vec::new();
        loop {
            let (binder, result, poly) = match *self.u.ty(t) {
                Type::Poly { binder, result, .. } => (binder, result, true),
                Type::Method { binder, result, .. } => (binder, result, false),
                _ => return out,
            };
            if poly == types {
                out.extend(self.method_binders.get(&binder).into_iter().flatten().copied());
            }
            t = result;
        }
    }
}
