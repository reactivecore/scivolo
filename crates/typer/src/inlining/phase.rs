// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala
//   compiler/src/dotty/tools/dotc/transform/Inlining.scala
//! dotty's `Inlining` walk: the calls that expand and the definitions of the methods they call.

use super::{Inlining, MacroRefusal, Unsupported};
use crate::tpd::{TNodeId, Tree as T, map_children};
use crate::typer::{Recorded, Refusal};
use syntax::ast::Span;
use tasty::tags::{INLINE, TRANSPARENT};
use tasty::{Kind, SymbolId, Type};

/// The refusal of a macro expansion, which `run_all` replaces by its reason.
const REFUSED_EXPANSION: Refusal = Refusal::gap("a macro expansion the frontend refuses");

impl Inlining<'_> {
    /// Expands the inline calls of unit `root` in place.
    pub fn run(&mut self, root: TNodeId) -> Result<(), Unsupported> {
        self.collect_bodies(root);
        let owner = self.u.root();
        let new_root = self.transform(root, owner)?;
        debug_assert_eq!(new_root, root);
        self.unreported_failure().map_or(Ok(()), Err)
    }

    /// Expands the inline calls of unit `root` in place; gives the refusal of each definition in
    /// its package clauses whose calls do not expand, the first refusal first, a refused macro
    /// expansion's with the macro's reason.
    pub fn run_all(&mut self, root: TNodeId) -> Vec<Recorded> {
        let outer = self.u.profile_at(tasty::Place::of("inlining"));
        let first = self.run(root).err();
        self.u.profile_at(outer);
        let mut all = std::mem::take(&mut self.refusals);
        if let Some(e) = first.filter(|e| !all.contains(e)) {
            all.insert(0, e);
        }
        let reason = |Unsupported { at, refusal }: Unsupported| {
            let refused = self.macro_refusals.iter().rfind(|r| refusal == REFUSED_EXPANSION && r.0 == at);
            refused.map_or_else(|| refusal.at(at), |r| r.1.at(at))
        };
        all.into_iter().map(reason).collect()
    }

    /// The refusal of the expansion of the splice at `span`, recording its reason `why`.
    pub fn refused_expansion(&mut self, span: Span, why: MacroRefusal) -> Unsupported {
        self.macro_refusals.push((span, why));
        Unsupported { at: span, refusal: REFUSED_EXPANSION }
    }

    /// Counts the names made from here on in the file of `t` if it is a class of the unit whose
    /// calls expand after typing.
    fn enter_file_of(&mut self, t: TNodeId) {
        if self.transparent_only || self.depth > 0 {
            return;
        }
        let span = self.tpd.span(t);
        if matches!(self.tpd.tree(t), T::TypeDef { .. }) && span.exists() && !span.is_in_other_source() {
            self.fresh.entered = self.host.file_of(span);
        }
    }

    /// Determines the owner of the children of `t`, owned by `owner`; none for an inline definition.
    fn owner_within(&self, t: TNodeId, owner: SymbolId) -> Option<SymbolId> {
        let definition = matches!(
            self.tpd.tree(t),
            T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } | T::Template { .. }
        );
        match self.tpd.sym(t).filter(|_| definition) {
            Some(s) if self.u.symbol(s).flags.has(INLINE) => None,
            Some(s) => Some(s),
            None => Some(owner),
        }
    }

    /// `t`, owned by `owner`, with the inline calls in it expanded; inline definitions stay.
    pub fn transform(&mut self, t: TNodeId, owner: SymbolId) -> Result<TNodeId, Unsupported> {
        let Some(inner) = self.owner_within(t, owner) else { return Ok(t) };
        self.enter_file_of(t);
        self.expand_macro_annotations(t)?;
        let typer_ctx = self.typer_inlined_ctx(t);
        let call = self.traced_call(t);
        let outside = self.outside_calls(t, call.is_some());
        if call.is_some() {
            self.typer_calls.push((self.tpd.span(t), typer_ctx));
        }
        let level = self.staging_level(t);
        self.staging += level;
        let (parents, constr) = match *self.tpd.tree(t) {
            T::Template { constr, parents, .. } => (self.tpd.items(parents).to_vec(), self.tpd.sym(constr)),
            _ => (Vec::new(), None),
        };
        let operands = self.operand_types(t);
        let mut failed = None;
        let package = matches!(self.tpd.tree(t), T::PackageDef { .. });
        let changed = map_children(self, t, &mut |i, c| match Some(c) == call {
            true => c,
            false => {
                let owner = constr.filter(|_| parents.contains(&c)).unwrap_or(inner);
                i.transform_child(t, c, owner, outside.contains(&c)).unwrap_or_else(|e| {
                    if package && !i.refusals.contains(&e) {
                        i.refusals.push(e);
                    }
                    failed.get_or_insert(e);
                    c
                })
            }
        });
        if call.is_some() {
            self.typer_calls.pop();
        }
        self.staging -= level;
        if let Some(e) = failed {
            return Err(e);
        }
        self.fold_retyped(t, operands);
        if changed {
            self.retype_inlined(t);
        }
        if let T::UnApply { fun, implicits, patterns } = *self.tpd.tree(t) {
            let fun = self.inlined_unapply_fun(fun, owner)?;
            self.tpd.get_mut(t).tree = T::UnApply { fun, implicits, patterns };
        }
        match self.inline_method(t)? {
            Some(def) => self.inline_call(t, def, owner),
            None => Ok(t),
        }
    }

    /// Transforms child `c` of tree `t`, owned by `owner`, outside the innermost `Inlined` tree from
    /// the typer if `outside`.
    fn transform_child(
        &mut self,
        t: TNodeId,
        c: TNodeId,
        owner: SymbolId,
        outside: bool,
    ) -> Result<TNodeId, Unsupported> {
        let left = if outside { self.typer_calls.pop() } else { None };
        let outer_left = self.left_call;
        self.left_call = outer_left.or(left.and_then(|(_, c)| c));
        let transformed = self.within_child(t, c, |i| i.transform(c, owner));
        self.typer_calls.extend(left);
        self.left_call = outer_left;
        transformed
    }

    /// The children of `t` walked outside the innermost `Inlined` tree from the typer around them
    /// (dotty's `inlineContext`): the bindings of `t` if it is such a tree, `traced`, and the
    /// expansion of code inlined from outside a call.
    fn outside_calls(&self, t: TNodeId, traced: bool) -> Vec<TNodeId> {
        match *self.tpd.tree(t) {
            T::Inlined { call: None, expansion, .. } => vec![expansion],
            T::Inlined { bindings, .. } if traced => self.tpd.items(bindings).to_vec(),
            _ => Vec::new(),
        }
    }

    /// Records the definition of each inline method with a body in `t`.
    pub fn collect_bodies(&mut self, t: TNodeId) {
        if let T::DefDef { rhs: Some(_), .. } = self.tpd.tree(t)
            && let Some(s) = self.tpd.sym(t)
            && self.u.symbol(s).flags.has(INLINE)
        {
            self.bodies.insert(s, t);
        }
        self.note_inits(t);
        for c in self.tpd.children(t) {
            self.collect_bodies(c);
        }
    }

    /// The definition of the inline method `t` calls with all its arguments, if it is one
    /// and the expansion that holds it has reported no error (dotty's `needsInlining`).
    pub fn inline_method(&mut self, t: TNodeId) -> Result<Option<TNodeId>, Unsupported> {
        let Some(tpe) = self.tpd.get(t).tpe else { return Ok(None) };
        if self.staging > 0 {
            return Ok(None);
        }
        let widened = self.u.widen(tpe);
        if self.tpd.is_type_tree(t) || matches!(self.u.ty(widened), Type::Method { .. } | Type::Poly { .. }) {
            return Ok(None);
        }
        let Some(meth) = self.method_part(t).and_then(|f| self.tpd.sym(f)) else { return Ok(None) };
        let sym = self.u.symbol(meth);
        if sym.kind != Kind::Def
            || !sym.flags.has(INLINE)
            || self.transparent_only && !self.force_inline && !sym.flags.has(TRANSPARENT)
            || self.has_inlining_errors()
        {
            return Ok(None);
        }
        if let Some(&def) = self.bodies.get(&meth) {
            return Ok(Some(def));
        }
        if self.u.is_deferred(meth) {
            return Err((self.tpd.span(t), "call of a deferred inline method").into());
        }
        let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
        let def = match self.host.inline_def(lent, meth).map_err(|what| (self.tpd.span(t), what))? {
            Some(def) => def,
            None if self.u.symbol(meth).tree.is_none() => {
                return Err((self.tpd.span(t), "call of an inline method defined elsewhere").into());
            }
            None => crate::unpickle::inline_def(self.u, self.tpd, self.names, meth)
                .map_err(|what| (self.tpd.span(t), what))?,
        };
        self.bodies.insert(meth, def);
        Ok(Some(def))
    }

    /// Whether `t` refers to an inline value local to a method.
    pub fn is_local_inline_val(&self, t: TNodeId) -> bool {
        self.tpd.sym(t).is_some_and(|s| {
            let sym = self.u.symbol(s);
            let local = sym.owner.is_some_and(|o| self.u.symbol(o).kind.is_term());
            sym.kind == Kind::Val && sym.flags.has(INLINE) && local
        })
    }

    /// Runs `f` at the staging level inside `t`: one above for a quote, one below for a splice.
    pub fn within_level<R>(&mut self, t: TNodeId, f: impl FnOnce(&mut Self) -> R) -> R {
        let level = self.staging_level(t);
        self.staging += level;
        let r = f(self);
        self.staging -= level;
        r
    }

    /// The reference `t` applies, through its applications and type applications.
    pub fn method_part(&self, t: TNodeId) -> Option<TNodeId> {
        match *self.tpd.tree(t) {
            T::Apply { fun, .. } | T::TypeApply { fun, .. } => self.method_part(fun),
            T::Ident { .. } | T::Select { .. } => Some(t),
            _ => None,
        }
    }
}
