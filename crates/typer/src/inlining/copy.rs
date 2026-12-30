// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeInfo.scala
//   compiler/src/dotty/tools/dotc/ast/TreeTypeMap.scala
//   compiler/src/dotty/tools/dotc/core/Symbols.scala
//! Copies of typed trees with their types mapped and their local definitions given fresh symbols
//! (dotty's `TreeTypeMap`).

use super::{Inlining, Unsupported};
use crate::namer::block_companions;
use crate::tpd::{TNodeId, Tree as T, TreeTypeMap, try_map_children};
use tasty::tags::CLASSconst;
use tasty::{Kind, SymbolId, Type, TypeId};

/// What replaces a tree instead of its copy, if anything (dotty's `treeMap`).
pub type Hook<'h, 'a> = dyn FnMut(&mut Inlining<'a>, &TreeTypeMap, TNodeId) -> Option<TNodeId> + 'h;

impl<'a> Inlining<'a> {
    /// `t` with the references of `m` replaced and its local definitions renamed.
    pub fn map_type(&mut self, m: &TreeTypeMap, t: TypeId) -> TypeId {
        let mapped = self.u.map_type(t, &mut |u, part| {
            if m.stop_at_static && super::prefix_seen::is_static_ref(u, part) {
                return Some(part);
            }
            if !m.this.is_empty()
                && u.sym_ref(part).is_some()
                && let Some(seen) = super::prefix_seen::class_param_seen(u, &m.this, part)
            {
                return Some(seen);
            }
            match *u.ty(part) {
                Type::Sym(None, s) => m.refs.get(&s).copied().or_else(|| m.renamed_ref(u, part)),
                Type::This(c) => {
                    let c = u.class_symbol(c);
                    m.this.iter().find(|&&(cls, _)| c == Some(cls)).map(|&(_, to)| to)
                }
                _ => None,
            }
        });
        let mapped = if mapped == t { t } else { super::prefix_seen::reselected_members(self.u, mapped) };
        match m.classes {
            true => m.renamed_members(self.u, mapped),
            false => mapped,
        }
    }

    /// Maps tree type `t` as `map_type` does, a class constant `classOf[T]` to `classOf[T']`
    /// (dotty's `TreeTypeMap` of a class `Literal`).
    fn map_tree_type(&mut self, m: &TreeTypeMap, t: TypeId) -> TypeId {
        let Type::Constant(CLASSconst, bits) = *self.u.ty(t) else { return self.map_type(m, t) };
        let class = TypeId(bits as u32);
        match self.map_type(m, class) {
            mapped if mapped == class => t,
            mapped => self.u.intern_type(Type::Constant(CLASSconst, i64::from(mapped.0))),
        }
    }

    /// A copy of `t` with its local definitions given fresh symbols.
    pub fn fresh_copy(&mut self, t: TNodeId) -> Result<TNodeId, Unsupported> {
        self.copy(&mut TreeTypeMap::default(), t, &mut |_, _, _| None)
    }

    /// A copy of `t` through `m`, each tree first offered to `hook`.
    pub fn copy(
        &mut self,
        m: &mut TreeTypeMap,
        t: TNodeId,
        hook: &mut Hook<'_, 'a>,
    ) -> Result<TNodeId, Unsupported> {
        if let Some(r) = hook(self, m, t) {
            return Ok(r);
        }
        let tree = self.typer_template(t).unwrap_or_else(|| self.tpd.tree(t).clone());
        let node = self.tpd.get(t);
        let (tpe, sym) = (node.tpe, node.sym);
        match tree {
            T::Block { stats, .. } => {
                let is_def = |t: &T| matches!(t, T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. });
                let defs = self.tpd.items(stats).iter().filter(|&&s| is_def(self.tpd.tree(s)));
                let defs: Vec<SymbolId> = defs.filter_map(|&s| self.tpd.sym(s)).collect();
                self.fresh_symbols(m, &defs, hook)?;
                let copies = defs.iter().filter_map(|&d| Some((d, *m.syms.get(&d)?)));
                block_companions::pair_copies(self.u, &copies.collect::<Vec<_>>());
            }
            T::CaseDef { pat, .. } => self.fresh_pattern_vars(m, pat, hook)?,
            T::TypeDef { .. } if sym.is_some_and(|s| self.u.symbol(s).kind == Kind::TypeParam) => {
                self.fresh_symbols(m, &[sym.expect("a type parameter")], hook)?;
            }
            T::RefinedTypeTree { refinements, .. } => {
                for s in self.tpd.items(refinements).iter().filter_map(|&r| self.tpd.sym(r)) {
                    m.syms.entry(s).or_insert(s);
                }
            }
            T::ValDef { .. } | T::DefDef { .. } | T::Bind { .. } | T::TypeDef { .. } => {
                if let Some(s) = sym {
                    self.fresh_symbols(m, &[s], hook)?;
                }
            }
            _ => {}
        }
        let tpe = tpe.map(|t| self.map_tree_type(m, t));
        let sym = sym.and_then(|s| self.copied_sym(m, s, tpe));
        let (tree, call) = match tree {
            T::Inlined { call, bindings, expansion } => {
                (T::Inlined { call: None, bindings, expansion }, call)
            }
            T::ClassLiteral { tpe } => (T::ClassLiteral { tpe: self.map_type(m, tpe) }, None),
            tree => (tree, None),
        };
        let is_class_def =
            matches!(tree, T::TypeDef { rhs, .. } if matches!(self.tpd.tree(rhs), T::Template { .. }));
        let copy = self.tpd.copy_node(t, tree, tpe, sym);
        self.copy_quote_tags(m, t, copy);
        self.host.copied_call(t, copy);
        try_map_children(self, copy, &mut |i, c| i.copy(m, c, hook))?;
        self.as_dotty_copy(t, copy);
        if let T::Inlined { call: c, .. } = &mut self.tpd.get_mut(copy).tree {
            *c = call;
        }
        if is_class_def {
            self.note_inits(copy);
        }
        self.retype_copy(t, copy);
        let operands = self.operand_types(t);
        self.fold_retyped(copy, operands);
        self.tpd.mark_if_unchanged(t, copy);
        Ok(copy)
    }

    /// Determines the symbol of the copy of a tree with symbol `s` and mapped type `tpe`: the
    /// renamed symbol, else the symbol of `tpe` where `m` replaces the type `s`, none if `tpe` is
    /// not a named type (dotty's `DenotingTree.denot` of the mapped type).
    fn copied_sym(&self, m: &TreeTypeMap, s: SymbolId, tpe: Option<TypeId>) -> Option<SymbolId> {
        if let Some(&renamed) = m.syms.get(&s) {
            return Some(renamed);
        }
        match m.refs.contains_key(&s) && !self.u.symbol(s).kind.is_term() {
            true => tpe.and_then(|t| self.u.sym_of(t)),
            false => Some(s),
        }
    }

    /// Gives fresh symbols in `m` to the variables of pattern `pat` and to the givens `Type[t]` of
    /// its quote pattern type variables `t`, recorded for the copies.
    fn fresh_pattern_vars(
        &mut self,
        m: &mut TreeTypeMap,
        pat: TNodeId,
        hook: &mut Hook<'_, 'a>,
    ) -> Result<(), Unsupported> {
        let vars = self.pattern_vars(pat);
        self.fresh_symbols(m, &vars, hook)?;
        let givens: Vec<SymbolId> = vars.iter().filter_map(|&v| self.tpd.pattern_given(v)).collect();
        self.fresh_symbols(m, &givens, hook)?;
        self.copy_pattern_givens(m, &vars);
        Ok(())
    }

    /// The symbols the binds of pattern `pat` define, outermost first (dotty's `patVars`).
    fn pattern_vars(&self, pat: TNodeId) -> Vec<SymbolId> {
        let binds =
            self.tpd.subtrees(pat).into_iter().filter(|&t| matches!(self.tpd.tree(t), T::Bind { .. }));
        binds.filter_map(|t| self.tpd.sym(t)).collect()
    }

    /// Fresh symbols of local definitions `syms` not yet in `m`, owned by what replaces their
    /// owners, all made before their types are mapped and their annotations copied through `m`
    /// and `hook` (dotty's `mapSymbols`).
    fn fresh_symbols(
        &mut self,
        m: &mut TreeTypeMap,
        syms: &[SymbolId],
        hook: &mut Hook<'_, 'a>,
    ) -> Result<(), Unsupported> {
        let mut made = Vec::new();
        for &s in syms {
            if !m.syms.contains_key(&s) {
                self.declared_fresh_with_members(m, s, &mut made);
            }
        }
        for &(s, n) in &made {
            self.complete_fresh(m, s, n);
        }
        self.copy_annotations(m, &made, hook)
    }

    /// A fresh symbol of `s` recorded in `m`, its type not yet set.
    pub fn declared_fresh(&mut self, m: &mut TreeTypeMap, s: SymbolId) -> SymbolId {
        let n = m.declared_fresh(self.u, s);
        self.host.copied_symbol(s, n);
        n
    }
}
