use super::cyclic_bounds::RECURSION_LIMIT;
use super::{Refusal, Typer};
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Makes the types of all trees, and of closures' and signature polymorphic instances'
    /// symbols, fully defined; `Err` with the refusals by the span of the tree or closure they lie
    /// in, of the tree typed when a local symbol escaped into the bound of a type variable.
    pub fn zonk_trees(&mut self) -> Result<(), Vec<(Span, Refusal)>> {
        let mut refused = Vec::new();
        let spans = self.closure_spans();
        for s in self.syms.closure_syms.clone() {
            let span = spans.get(&s).copied().unwrap_or(Span::NONE);
            if span.exists() {
                self.keep_captures_at(span);
            }
            let info = self.u.info(s);
            match self.fully_defined(info) {
                Ok(info) => self.u.set_info(s, info),
                Err(what) => refused.push((span, what)),
            }
        }

        for i in 0..self.tpd.len() {
            let id = TNodeId::new(i);
            let span = self.tpd.span(id);
            self.keep_captures_at(span);
            if let Err(what) = self.zonk_tree(id) {
                refused.push((span, what));
            }
        }

        match self.constraint.escaped() {
            Some(escape) if escape.cyclic => self.error_at(escape.span, RECURSION_LIMIT),
            Some(escape) => {
                refused.push((escape.span, Refusal::gap("local type escaping through a type variable")));
            }
            None => {}
        }
        if refused.is_empty() { Ok(()) } else { Err(refused) }
    }

    /// Makes the types of tree `root` and the trees under it fully defined, as `zonk_trees` does
    /// for all trees.
    pub fn zonk_subtree(&mut self, root: TNodeId) -> Result<(), Refusal> {
        let mut todo = vec![root];
        while let Some(id) = todo.pop() {
            self.zonk_tree(id)?;
            todo.extend(self.tpd.children(id));
        }
        Ok(())
    }

    /// Makes the type of tree `id` fully defined, and the info of the symbol it defines if it is a
    /// bind or a signature polymorphic instance; a bind keeps the captures of wildcards, as
    /// `case (e, n)` for a tuple whose first element is an `Endpoint[?, ?]` captured. A lifted value
    /// whose type arguments were instantiated to captures after lifting gets its type without them, a
    /// value a macro made with the type of an expression, as `t.Out`, what the member stands for.
    fn zonk_tree(&mut self, id: TNodeId) -> Result<(), Refusal> {
        if let Some(t) = self.tpd.get(id).tpe {
            self.fully_defined(t)?;
            let t = self.types().zonk_kept(t);
            self.tpd.get_mut(id).tpe = Some(t);
        }
        if let Some(s) = self.tpd.sym(id).filter(|&s| self.u.original_signature_polymorphic(s).is_some()) {
            let info = self.u.info(s);
            let info = self.fully_defined(info)?;
            self.u.set_info(s, info);
        }

        let defines = matches!(self.tpd.tree(id), T::ValDef { .. } | T::DefDef { .. } | T::Bind { .. });
        if let Some(s) = self.tpd.sym(id).filter(|_| defines)
            && !self.u.symbol(s).flags.has(tasty::tags::INLINEPROXY)
            && !(self.syms.closure_syms.contains(&s)
                && matches!(self.u.symbol(s).kind, Kind::Param | Kind::Def))
        {
            let bind = matches!(self.tpd.tree(id), T::Bind { .. });
            let mut info = self.u.info(s);
            if bind {
                info = self.fully_defined(info)?;
                self.u.set_info(s, info);
            }
            if super::deskolemize::has_skolem(self.u, info) {
                let widened = match bind {
                    true => super::deskolemize::skolems_widened(self.u, info),
                    false if self.constraint.is_lifted(s) => {
                        Some(super::deskolemize::deskolemized(self.u, info))
                    }
                    false => super::deskolemize::aliases_on_skolems_replaced(self.u, info),
                };
                match widened {
                    Some(widened) => self.u.set_info(s, widened),
                    None if bind => {}
                    None => return Err(Refusal::gap("skolem in the type of a definition")),
                }
            }
        }
        Ok(())
    }

    /// The span of the definition of each closure symbol, in a unit of several files.
    fn closure_spans(&self) -> FxHashMap<SymbolId, Span> {
        if self.files.cfgs.len() < 2 {
            return FxHashMap::default();
        }
        let closures: FxHashSet<SymbolId> = self.syms.closure_syms.iter().copied().collect();
        (0..self.tpd.len())
            .map(TNodeId::new)
            .filter(|&id| matches!(self.tpd.tree(id), T::ValDef { .. } | T::DefDef { .. }))
            .filter_map(|id| self.tpd.sym(id).map(|s| (s, self.tpd.span(id))))
            .filter(|(s, _)| closures.contains(s))
            .collect()
    }
}
